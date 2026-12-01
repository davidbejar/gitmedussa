//! History loader: one streamed `git log` over all branches, remote branches, tags and HEAD.
//!
//! # The invocation, and why
//!
//! ```text
//! git --no-pager -C <repo> -c i18n.logOutputEncoding=UTF-8 log
//!     --ignore-missing --branches --remotes --tags HEAD
//!     --topo-order | --date-order
//!     -z --no-color --no-show-signature --date=raw
//!     --decorate=full --decorate-refs=refs/heads/ --decorate-refs=refs/remotes/
//!     --decorate-refs=refs/tags/ --decorate-refs=HEAD
//!     --format=%H%x00%P%x00%an%x00%ae%x00%ad%x00%s%x00%D
//! ```
//! with `GIT_FLUSH=0` and `GIT_OPTIONAL_LOCKS=0`.
//!
//! * **One process, one ordered walk.** `--topo-order` (or `--date-order`) guarantees children
//!   before parents, which the lane layout needs. With a commit-graph file Git streams such a
//!   walk from the first commit; without one it must walk everything before printing anything.
//! * **Refs ride along in the same stream** (`%D`). Asking for full names (`--decorate=full`)
//!   makes branch, remote and tag names unambiguous, and naming the decorated namespaces
//!   explicitly overrides any `log.excludeDecoration` in the user's configuration. Annotated tags
//!   decorate the commit they point at.
//! * **Walked refs:** `--branches --remotes --tags HEAD`, not `--all`, so notes, stash and other
//!   private refs (`refs/notes/*`, `refs/stash`, `refs/prefetch/*`) do not add commits that would
//!   have no chip. `--ignore-missing` keeps an unborn `HEAD` from failing the walk.
//! * **Author and subject are read in the same walk.** The research measured about 8 µs per
//!   commit for these fields, about 0.8 s per 100,000 commits. A product would fetch them lazily
//!   for visible rows; the probes load a prepared snapshot instead, so the cost stays out of the
//!   UI comparison and the loader keeps to one process.
//! * **NUL-delimited fields** (`%x00` between fields and `-z` between records) cannot collide with
//!   subject or name bytes: Git's `%s` never contains NUL. Every record is exactly seven
//!   NUL-terminated fields; the first must be a hex id, so a desynchronised stream is an error.
//! * **Text is decoded lossily**: author name, email and subject bytes that are not UTF-8 become
//!   U+FFFD. `i18n.logOutputEncoding=UTF-8` asks Git to re-encode messages that declare another
//!   encoding.
//! * **Buffering:** Git flushes after every record when stdout is a pipe. `GIT_FLUSH=0` lets it
//!   fill its stdio buffer instead, and the loader reads through a 64 KiB buffer. The first record
//!   then arrives after Git's first buffer (a few kilobytes) rather than after the walk.
//! * **Date:** `--date=raw` gives `%ad` as `<seconds> <+hhmm>`, epoch and offset in one field.

use std::ffi::OsString;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::history::{CommitRecord, ObjectId, RefKind, RefName};
use crate::snapshot::{Snapshot, SnapshotBuilder};

/// Walk order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WalkOrder {
    /// `--topo-order`: children before parents, lines of history kept together.
    #[default]
    Topo,
    /// `--date-order`: children before parents, otherwise by commit date.
    Date,
}

/// Options for [`Walk::start`].
#[derive(Clone, Debug)]
pub struct WalkOptions {
    /// Walk order.
    pub order: WalkOrder,
    /// The Git program. Defaults to `git`, found on `PATH` (`git.exe` on Windows).
    pub git: PathBuf,
    /// Extra `-c name=value` settings passed to Git (for example `core.commitGraph=false`).
    pub config: Vec<String>,
    /// Extra environment variables for the Git process.
    pub extra_env: Vec<(OsString, OsString)>,
}

impl Default for WalkOptions {
    fn default() -> Self {
        WalkOptions {
            order: WalkOrder::Topo,
            git: PathBuf::from("git"),
            config: Vec::new(),
            extra_env: Vec::new(),
        }
    }
}

/// Why loading failed.
#[derive(Debug)]
pub enum LoadError {
    /// Git could not be started (missing from `PATH`?).
    Spawn(std::io::Error),
    /// Reading Git's output failed.
    Io(std::io::Error),
    /// Git exited unsuccessfully; `stderr` is its message.
    Git { status: String, stderr: String },
    /// Git's output did not have the expected shape.
    Protocol(String),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Spawn(e) => write!(f, "cannot start git: {e}"),
            LoadError::Io(e) => write!(f, "cannot read git output: {e}"),
            LoadError::Git { status, stderr } => {
                write!(f, "git failed ({status}): {}", stderr.trim())
            }
            LoadError::Protocol(m) => write!(f, "unexpected git output: {m}"),
        }
    }
}

impl std::error::Error for LoadError {}

/// A running `git log`, read as an iterator of [`CommitRecord`]s in walk order.
///
/// Records are parsed as Git produces them, so the first one is available long before the walk
/// ends. Dropping a `Walk` early kills and reaps the Git process.
pub struct Walk {
    child: Option<Child>,
    stdout: Option<BufReader<ChildStdout>>,
    stderr: Option<JoinHandle<Vec<u8>>>,
    fields: [Vec<u8>; 7],
    done: bool,
}

impl Walk {
    /// Starts `git log` in `repo`.
    pub fn start(repo: &Path, options: &WalkOptions) -> Result<Walk, LoadError> {
        let mut cmd = Command::new(&options.git);
        cmd.arg("--no-pager").arg("-C").arg(repo);
        cmd.args(["-c", "i18n.logOutputEncoding=UTF-8"]);
        for c in &options.config {
            cmd.arg("-c").arg(c);
        }
        cmd.args(log_args(options.order));
        cmd.env("GIT_FLUSH", "0")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_TERMINAL_PROMPT", "0");
        cmd.envs(
            options
                .extra_env
                .iter()
                .map(|(k, v)| (k.as_os_str(), v.as_os_str())),
        );
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(LoadError::Spawn)?;
        let stdout = child
            .stdout
            .take()
            .map(|o| BufReader::with_capacity(64 * 1024, o));
        let stderr = child.stderr.take().map(|mut e| {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = e.read_to_end(&mut buf);
                buf
            })
        });
        Ok(Walk {
            child: Some(child),
            stdout,
            stderr,
            fields: Default::default(),
            done: false,
        })
    }

    /// Reads the next seven fields. `Ok(false)` at a clean end of stream.
    fn read_fields(&mut self) -> Result<bool, LoadError> {
        let reader = self.stdout.as_mut().expect("stdout taken");
        for (i, field) in self.fields.iter_mut().enumerate() {
            field.clear();
            let n = std::io::BufRead::read_until(reader, 0, field).map_err(LoadError::Io)?;
            if n == 0 {
                return if i == 0 {
                    Ok(false)
                } else {
                    Err(LoadError::Protocol("record cut short".into()))
                };
            }
            if field.last() == Some(&0) {
                field.pop();
            } else {
                return Err(LoadError::Protocol("record cut short".into()));
            }
        }
        Ok(true)
    }

    fn parse(&self) -> Result<CommitRecord, LoadError> {
        let f = &self.fields;
        let id = ObjectId::from_hex(&f[0]).ok_or_else(|| {
            LoadError::Protocol(format!("expected a commit id, got {:?}", lossy(&f[0])))
        })?;
        let mut parents = Vec::new();
        for p in f[1].split(|&b| b == b' ').filter(|p| !p.is_empty()) {
            parents.push(
                ObjectId::from_hex(p).ok_or_else(|| LoadError::Protocol("bad parent id".into()))?,
            );
        }
        let (author_time, author_tz_minutes) = parse_raw_date(&f[4])
            .ok_or_else(|| LoadError::Protocol(format!("bad date {:?}", lossy(&f[4]))))?;
        Ok(CommitRecord {
            id,
            parents,
            author_name: lossy(&f[2]),
            author_email: lossy(&f[3]),
            author_time,
            author_tz_minutes,
            subject: lossy(&f[5]),
            refs: parse_decorations(&lossy(&f[6])),
        })
    }

    /// Waits for Git and turns a failed exit into an error.
    fn finish_child(&mut self) -> Result<(), LoadError> {
        self.stdout = None;
        let status = match self.child.take() {
            Some(mut c) => c.wait().map_err(LoadError::Io)?,
            None => return Ok(()),
        };
        let stderr = self
            .stderr
            .take()
            .and_then(|h| h.join().ok())
            .unwrap_or_default();
        if status.success() {
            Ok(())
        } else {
            Err(LoadError::Git {
                status: status.to_string(),
                stderr: lossy(&stderr),
            })
        }
    }
}

impl Iterator for Walk {
    type Item = Result<CommitRecord, LoadError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        match self.read_fields() {
            Ok(true) => {
                let r = self.parse();
                if r.is_err() {
                    self.done = true;
                }
                Some(r)
            }
            Ok(false) => {
                self.done = true;
                self.finish_child().err().map(Err)
            }
            Err(e) => {
                self.done = true;
                // Prefer Git's own message when it failed.
                Some(Err(self.finish_child().err().unwrap_or(e)))
            }
        }
    }
}

impl Drop for Walk {
    fn drop(&mut self) {
        self.stdout = None;
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        if let Some(h) = self.stderr.take() {
            let _ = h.join();
        }
    }
}

/// The `git log` arguments (after `log`), see the module documentation.
pub fn log_args(order: WalkOrder) -> Vec<&'static str> {
    vec![
        "log",
        "--ignore-missing",
        "--branches",
        "--remotes",
        "--tags",
        "HEAD",
        match order {
            WalkOrder::Topo => "--topo-order",
            WalkOrder::Date => "--date-order",
        },
        "-z",
        "--no-color",
        "--no-show-signature",
        "--date=raw",
        "--decorate=full",
        "--decorate-refs=refs/heads/",
        "--decorate-refs=refs/remotes/",
        "--decorate-refs=refs/tags/",
        "--decorate-refs=HEAD",
        "--format=%H%x00%P%x00%an%x00%ae%x00%ad%x00%s%x00%D",
    ]
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Parses `--date=raw` output: `<seconds> <+|-hhmm>`.
fn parse_raw_date(raw: &[u8]) -> Option<(i64, i16)> {
    let s = std::str::from_utf8(raw).ok()?;
    let (secs, tz) = s.trim().split_once(' ')?;
    let secs: i64 = secs.parse().ok()?;
    let (sign, digits) = match tz.as_bytes().first()? {
        b'+' => (1, &tz[1..]),
        b'-' => (-1, &tz[1..]),
        _ => (1, tz),
    };
    if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let hh: i16 = digits[..2].parse().ok()?;
    let mm: i16 = digits[2..].parse().ok()?;
    Some((secs, sign * (hh * 60 + mm)))
}

/// Parses `%D` with `--decorate=full`: `HEAD -> refs/heads/main, tag: refs/tags/v1, refs/remotes/origin/main`.
/// Items are separated by `", "` (ref names cannot contain spaces, but may contain commas).
pub fn parse_decorations(d: &str) -> Vec<RefName> {
    let mut out = Vec::new();
    for item in d.split(", ").filter(|s| !s.is_empty()) {
        if item == "HEAD" {
            out.push(RefName::new(RefKind::DetachedHead, "HEAD"));
        } else if let Some(target) = item.strip_prefix("HEAD -> ") {
            if let Some(name) = target.strip_prefix("refs/heads/") {
                out.push(RefName {
                    kind: RefKind::LocalBranch,
                    name: name.to_string(),
                    is_head: true,
                });
            }
        } else if let Some(name) = item.strip_prefix("tag: refs/tags/") {
            out.push(RefName::new(RefKind::Tag, name));
        } else if let Some(name) = item.strip_prefix("refs/heads/") {
            out.push(RefName::new(RefKind::LocalBranch, name));
        } else if let Some(name) = item.strip_prefix("refs/remotes/") {
            // `origin/HEAD` is a symbolic pointer to another remote branch: not a chip.
            if !name.ends_with("/HEAD") {
                out.push(RefName::new(RefKind::RemoteBranch, name));
            }
        } else if let Some(name) = item.strip_prefix("refs/tags/") {
            out.push(RefName::new(RefKind::Tag, name));
        }
    }
    out
}

/// Timings of [`load_snapshot`].
#[derive(Clone, Copy, Debug, Default)]
pub struct LoadStats {
    /// Commits read.
    pub commits: u32,
    /// From starting Git to the first parsed record.
    pub first_record: Option<Duration>,
    /// From starting Git to the last record and Git's exit.
    pub walk: Duration,
    /// Building the snapshot after the walk: parent resolution, chips and lane layout.
    pub build: Duration,
    /// The lane layout alone (part of `build`).
    pub layout: Duration,
}

/// Walks `repo` and builds a snapshot with a layout checkpoint every `interval` rows.
pub fn load_snapshot(
    repo: &Path,
    options: &WalkOptions,
    interval: u32,
) -> Result<(Snapshot, LoadStats), LoadError> {
    let t0 = Instant::now();
    let mut stats = LoadStats::default();
    let mut builder = SnapshotBuilder::new();
    for record in Walk::start(repo, options)? {
        let record = record?;
        if stats.first_record.is_none() {
            stats.first_record = Some(t0.elapsed());
        }
        builder.push(record);
    }
    stats.walk = t0.elapsed();
    stats.commits = builder.len() as u32;
    let t1 = Instant::now();
    let (snap, layout) = builder.finish_timed(interval);
    stats.build = t1.elapsed();
    stats.layout = layout;
    Ok((snap, stats))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decorations_are_parsed() {
        let d = "HEAD -> refs/heads/main, tag: refs/tags/v1, refs/remotes/origin/main, refs/remotes/origin/HEAD, refs/heads/a,b";
        assert_eq!(
            parse_decorations(d),
            vec![
                RefName {
                    kind: RefKind::LocalBranch,
                    name: "main".into(),
                    is_head: true
                },
                RefName::new(RefKind::Tag, "v1"),
                RefName::new(RefKind::RemoteBranch, "origin/main"),
                RefName::new(RefKind::LocalBranch, "a,b"),
            ]
        );
        assert_eq!(
            parse_decorations("HEAD"),
            vec![RefName::new(RefKind::DetachedHead, "HEAD")]
        );
        assert!(parse_decorations("").is_empty());
    }

    #[test]
    fn raw_dates_are_parsed() {
        assert_eq!(
            parse_raw_date(b"1700000000 +0100"),
            Some((1_700_000_000, 60))
        );
        assert_eq!(parse_raw_date(b"-5 -0530"), Some((-5, -330)));
        assert_eq!(parse_raw_date(b"12 +01"), None);
        assert_eq!(parse_raw_date(b"x +0100"), None);
    }
}
