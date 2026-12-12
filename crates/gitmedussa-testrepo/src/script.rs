//! A scripted history: the commits, parents, files and paths a test asks for, exactly.
//!
//! The synthetic dataset gives a history of a realistic shape; tests of file history need the
//! opposite, a few commits that rename, edit, delete and merge named files. A [`Script`] lists
//! them; [`Script::build`] writes them through `git fast-import`, so no work tree is checked out
//! and a path can be any bytes (`-x`, a line feed, `*`, `:(top)x`, bytes that are not UTF-8)
//! whatever the file system allows. The result is the same on every system: the same script
//! gives the same commit ids.
//!
//! Commit `i` is by the first invented person, `BASE_TIME + 60 * i` seconds. Without `parents` a
//! commit follows the one added before it (the first one is a root commit); `parents(&[])` is an
//! explicit root. Every commit is on `main` unless it names a branch; `HEAD` names `main`.

use std::io::Write;
use std::path::Path;
use std::process::Stdio;

use crate::data::PEOPLE;
use crate::Error;

/// The author time of commit 0, in seconds: 2025-01-01 00:00:00 UTC.
pub const BASE_TIME: i64 = 1_735_689_600;

/// One change of one path.
#[derive(Clone, Debug)]
enum Op {
    Write { path: Vec<u8>, text: String },
    Delete { path: Vec<u8> },
    Rename { from: Vec<u8>, to: Vec<u8> },
    Copy { from: Vec<u8>, to: Vec<u8> },
}

/// One commit of a [`Script`].
#[derive(Clone, Debug)]
pub struct ScriptCommit {
    message: String,
    branch: String,
    parents: Option<Vec<usize>>,
    time: Option<i64>,
    ops: Vec<Op>,
}

impl ScriptCommit {
    /// A commit with this message that changes nothing yet.
    pub fn new(message: &str) -> ScriptCommit {
        ScriptCommit {
            message: message.to_owned(),
            branch: "main".to_owned(),
            parents: None,
            time: None,
            ops: Vec::new(),
        }
    }

    /// Puts the commit on this branch (a short name) instead of `main`.
    pub fn branch(mut self, branch: &str) -> ScriptCommit {
        self.branch = branch.to_owned();
        self
    }

    /// The parents, as indexes of earlier commits of the script; the first also gives the tree
    /// this commit changes. Empty: a root commit.
    pub fn parents(mut self, parents: &[usize]) -> ScriptCommit {
        self.parents = Some(parents.to_vec());
        self
    }

    /// The author and committer time in seconds, instead of `BASE_TIME` plus a minute a commit.
    pub fn at(mut self, time: i64) -> ScriptCommit {
        self.time = Some(time);
        self
    }

    /// Writes `text` to `path` (a new file, or new contents).
    pub fn write(mut self, path: impl AsRef<[u8]>, text: &str) -> ScriptCommit {
        self.ops.push(Op::Write {
            path: path.as_ref().to_vec(),
            text: text.to_owned(),
        });
        self
    }

    /// Deletes `path`.
    pub fn delete(mut self, path: impl AsRef<[u8]>) -> ScriptCommit {
        self.ops.push(Op::Delete {
            path: path.as_ref().to_vec(),
        });
        self
    }

    /// Moves `from` to `to`, contents as they are. Write `to` afterwards to edit it as well.
    pub fn rename(mut self, from: impl AsRef<[u8]>, to: impl AsRef<[u8]>) -> ScriptCommit {
        self.ops.push(Op::Rename {
            from: from.as_ref().to_vec(),
            to: to.as_ref().to_vec(),
        });
        self
    }

    /// Copies `from` to `to`, keeping `from`.
    pub fn copy(mut self, from: impl AsRef<[u8]>, to: impl AsRef<[u8]>) -> ScriptCommit {
        self.ops.push(Op::Copy {
            from: from.as_ref().to_vec(),
            to: to.as_ref().to_vec(),
        });
        self
    }
}

/// A list of commits to write.
#[derive(Clone, Debug, Default)]
pub struct Script {
    commits: Vec<ScriptCommit>,
}

/// What [`Script::build`] made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Built {
    /// The object id of each commit, in the order they were added.
    pub ids: Vec<String>,
}

impl Script {
    /// An empty script.
    pub fn new() -> Script {
        Script::default()
    }

    /// Adds a commit and returns its index, for `parents` of later ones.
    pub fn add(&mut self, commit: ScriptCommit) -> usize {
        self.commits.push(commit);
        self.commits.len() - 1
    }

    /// Writes the repository into `dir` (made if missing, refused if it holds anything), with
    /// the `git` program at `git`.
    pub fn build(&self, git: &Path, dir: &Path) -> Result<Built, Error> {
        if dir.exists() {
            if !dir.is_dir() || std::fs::read_dir(dir)?.next().is_some() {
                return Err(Error::NotEmpty(dir.to_path_buf()));
            }
        } else {
            std::fs::create_dir_all(dir)?;
        }
        for (i, commit) in self.commits.iter().enumerate() {
            if let Some(parents) = &commit.parents {
                if parents.iter().any(|&p| p >= i) {
                    return Err(Error::BadOptions(format!(
                        "commit {i} names a parent that is not before it"
                    )));
                }
            }
        }
        let tool = crate::Git { dir, program: git };
        tool.run(&[
            "init",
            "-q",
            "--initial-branch=main",
            "--object-format=sha1",
            "--template=",
        ])?;
        let marks = ".git/gitmedussa-script-marks";
        let export = format!("--export-marks={marks}");
        let mut importer = tool
            .command()
            // Windows refuses names such as `*` or `say "hi"` unless told not to (protectNTFS);
            // the history here is written without a checkout, so no file of that name is made.
            .args(["-c", "core.protectNTFS=false"])
            .args(["fast-import", "--quiet", "--done", export.as_str()])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut pipe = std::io::BufWriter::with_capacity(
            1 << 20,
            importer.stdin.take().expect("stdin was piped"),
        );
        let written = self.write_stream(&mut pipe).and_then(|()| pipe.flush());
        drop(pipe);
        let finished = importer.wait_with_output()?;
        if !finished.status.success() {
            return Err(crate::Git::failure(&["fast-import"], &finished.stderr));
        }
        written?;
        let text = std::fs::read_to_string(dir.join(marks))?;
        std::fs::remove_file(dir.join(marks))?;
        let mut ids = vec![String::new(); self.commits.len()];
        for line in text.lines() {
            let Some((mark, id)) = line.strip_prefix(':').and_then(|l| l.split_once(' ')) else {
                continue;
            };
            let index: usize = mark.parse().map_err(|_| {
                Error::BadOptions(format!(
                    "fast-import wrote a mark line that is not one: {line}"
                ))
            })?;
            if let Some(slot) = index.checked_sub(1).and_then(|i| ids.get_mut(i)) {
                *slot = id.to_owned();
            }
        }
        if ids.iter().any(String::is_empty) {
            return Err(Error::BadOptions(
                "fast-import did not mark every commit".into(),
            ));
        }
        Ok(Built { ids })
    }

    fn write_stream(&self, sink: &mut impl Write) -> std::io::Result<()> {
        let who = &PEOPLE[0];
        let zone = format!("{:+03}{:02}", who.offset / 60, who.offset.abs() % 60);
        for (i, commit) in self.commits.iter().enumerate() {
            let time = commit.time.unwrap_or(BASE_TIME + 60 * i as i64);
            let parents: Vec<usize> = match &commit.parents {
                Some(parents) => parents.clone(),
                None if i == 0 => Vec::new(),
                None => vec![i - 1],
            };
            let branch = format!("refs/heads/{}", commit.branch);
            if parents.is_empty() {
                // Without `from`, a commit continues the branch it names.
                write!(sink, "reset {branch}\n\n")?;
            }
            let message = format!("{}\n", commit.message);
            write!(
                sink,
                "commit {branch}\nmark :{}\nauthor {} <{}> {time} {zone}\ncommitter {} <{}> {time} {zone}\ndata {}\n{message}",
                i + 1,
                who.name,
                who.email,
                who.name,
                who.email,
                message.len(),
            )?;
            for (n, parent) in parents.iter().enumerate() {
                let keyword = if n == 0 { "from" } else { "merge" };
                writeln!(sink, "{keyword} :{}", parent + 1)?;
            }
            for op in &commit.ops {
                match op {
                    Op::Write { path, text } => {
                        sink.write_all(b"M 100644 inline ")?;
                        sink.write_all(&quote(path))?;
                        write!(sink, "\ndata {}\n{text}\n", text.len())?;
                    }
                    Op::Delete { path } => {
                        sink.write_all(b"D ")?;
                        sink.write_all(&quote(path))?;
                        sink.write_all(b"\n")?;
                    }
                    Op::Rename { from, to } | Op::Copy { from, to } => {
                        sink.write_all(if matches!(op, Op::Rename { .. }) {
                            b"R "
                        } else {
                            b"C "
                        })?;
                        sink.write_all(&quote(from))?;
                        sink.write_all(b" ")?;
                        sink.write_all(&quote(to))?;
                        sink.write_all(b"\n")?;
                    }
                }
            }
            sink.write_all(b"\n")?;
        }
        sink.write_all(b"done\n")
    }
}

/// A path as fast-import reads it: in double quotes, with `"` and `\` escaped, the line feed as
/// `\n` and every other byte that is not printable ASCII as three octal digits.
fn quote(path: &[u8]) -> Vec<u8> {
    let mut out = vec![b'"'];
    for &b in path {
        match b {
            b'"' | b'\\' => out.extend_from_slice(&[b'\\', b]),
            b'\n' => out.extend_from_slice(b"\\n"),
            0x20..=0x7e => out.push(b),
            _ => out.extend_from_slice(format!("\\{b:03o}").as_bytes()),
        }
    }
    out.push(b'"');
    out
}

#[cfg(test)]
mod tests {
    use super::quote;

    #[test]
    fn a_path_is_quoted_so_that_fast_import_reads_the_same_bytes() {
        assert_eq!(quote(b"a b"), b"\"a b\"");
        assert_eq!(quote(b"-x"), b"\"-x\"");
        assert_eq!(quote(b"a\nb"), b"\"a\\nb\"");
        assert_eq!(quote(b"q\"\\"), b"\"q\\\"\\\\\"");
        assert_eq!(quote(b"\xff\x01"), b"\"\\377\\001\"");
    }
}
