//! The settings file's text format: written and read by this module alone.
//!
//! # The format
//!
//! Plain UTF-8 text, one item per line, in a stable order. Lines end with `\n` (a `\r\n` is read
//! too). The first line is the header, `gitmedussa-settings 1`, where `1` is the format version.
//! After it:
//!
//! - an empty line, or a line that starts with `#`, is a comment and is skipped;
//! - `key = value` sets something (the key and the value are trimmed of spaces; a path or name in
//!   a value is escaped, see the `escape` module: `%XX` and `%uXXXX`, so that any file name fits
//!   on one line);
//! - `[folds <path>]` starts a section for one repository; its lines are fold choices, `open =
//!   <what>` or `closed = <what>`, up to the next section header.
//!
//! The keys, in the order they are written:
//!
//! | Key | Value |
//! | --- | --- |
//! | `tab` | a repository folder; repeated, in tab order |
//! | `active` | the index (from 0) of the active tab |
//! | `recent` | a repository folder; repeated, most recent first |
//! | `diff.mode` | `unified`, `split` or `inline` |
//! | `diff.word`, `diff.ignore_whitespace`, `diff.whole_file` | `on` or `off` |
//! | `details.layout` | `path` or `tree` |
//! | `uncommitted.layout`, `stash.layout` | `tree`; written only when it is `tree` |
//! | `columns.<name>` (labels, graph, author, date, sha, meta, narrow) | a width in pixels, or absent |
//! | `panel.left`, `panel.right` | a width in pixels; absent for "the default" |
//! | `layout.history_list`, `layout.blame_gutter` | a width in pixels; absent for "the default" |
//! | `panel.details_collapsed` | `on` or `off`: the right panel is collapsed |
//! | `layout.left_collapsed` | `on`; written only when the left panel is collapsed |
//! | `window.size` | `<width>x<height>` of the window's content in unscaled points; absent for "the default" |
//!
//! The sizes of the dividers and the collapsed panels are one set for the whole application (every
//! tab), in logical pixels. Version 0.5.1 added the `layout.*` keys and no format version: a
//! reader that does not know them skips them (see below), so the file is still read by 0.5.0.
//!
//! A fold choice names what it is about: `section local|remote|stashes|tags`, `remote <name>`,
//! `folder <path>` (a branch folder of the Local section) or `remote-folder <remote> <path>`.
//! Only choices that differ from the panel's default are kept.
//!
//! ```text
//! gitmedussa-settings 1
//! # Written by gitMedussa. Edit it only while gitMedussa is closed.
//! tab = ~/code/example
//! tab = ~/code/other
//! active = 1
//! recent = ~/code/old
//! diff.mode = split
//! diff.word = off
//! diff.ignore_whitespace = on
//! diff.whole_file = off
//! details.layout = tree
//! columns.labels = 200
//! panel.left = 260
//! panel.details_collapsed = on
//!
//! [folds ~/code/other]
//! closed = folder feature/ui
//! open = section tags
//! ```
//!
//! # Reading is tolerant
//!
//! Reading never fails and never panics. A file with no recognised header, or that is bigger than
//! [`MAX_FILE_BYTES`], gives the defaults. Otherwise every line is read on its own: a line that
//! cannot be understood is skipped, an unknown key or section (and the lines of an unknown
//! section) is skipped, a value out of range (a width that is not a number or not in
//! `(0, MAX_WIDTH]`, a word that is not one of the choices) is read as "not set", and a line that
//! is not valid UTF-8 is skipped. A newer format version is read as far as it is understood.
//! What is skipped is **dropped**, not kept: the next save writes only what this version knows.
//! If the same key appears twice the last one counts (for `tab` and `recent`, every line counts,
//! and a repeated repository is read once).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::escape::{Place, escape_os, escape_str, unescape_os, unescape_str};
use super::model::{
    DiffModeSetting, FileLayoutSetting, LayoutKey, MAX_FOLDS_PER_REPO, MAX_WIDTH, RepoFolds,
    Settings, canonical_folds,
};
use super::tabs::{MAX_RECENTS, MAX_SAVED_TABS, TabSet, lexical_id};
use crate::panel::{FoldKey, Section};

/// How many `[folds ...]` sections are read; far more than tabs and recents together.
const MAX_REPO_SECTIONS: usize = MAX_SAVED_TABS + MAX_RECENTS;

/// The format version this program writes and fully understands.
pub const FORMAT_VERSION: u32 = 1;

/// The first word of the first line.
pub const HEADER_WORD: &str = "gitmedussa-settings";

/// The biggest file that is read; a bigger one is ignored. A real file is well under 10 KB.
pub const MAX_FILE_BYTES: usize = 1 << 20;

/// What reading a settings file gave.
#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    /// What was understood; the defaults for whatever was not.
    pub settings: Settings,
    /// The version in the header; `None` if the file is empty, too big or has no header (then
    /// `settings` is all defaults).
    pub version: Option<u32>,
    /// Lines that were damaged: no `=`, a broken escape, a value that is not understood.
    pub malformed_lines: usize,
    /// Lines with a key or section this version does not know.
    pub unknown_lines: usize,
}

impl Settings {
    /// Reads the text of a settings file; see the module documentation.
    pub fn parse(bytes: &[u8]) -> Parsed {
        let mut reader = Reader::default();
        let version = reader.read(bytes);
        match version {
            Some(_) => reader.finish(version),
            None => Parsed {
                settings: Settings::new(),
                version: None,
                malformed_lines: 0,
                unknown_lines: 0,
            },
        }
    }

    /// The text of the settings file for these settings, in the stable order of the module
    /// documentation.
    pub fn to_text(&self) -> String {
        let mut out = String::with_capacity(1024);
        let _ = writeln!(out, "{HEADER_WORD} {FORMAT_VERSION}");
        out.push_str("# Written by gitMedussa. Edit it only while gitMedussa is closed.\n");
        for tab in self.tabs.tabs() {
            line_path(&mut out, "tab", tab);
        }
        if let Some(active) = self.tabs.active() {
            let _ = writeln!(out, "active = {active}");
        }
        for recent in self.tabs.recents() {
            line_path(&mut out, "recent", recent);
        }
        let view = &self.view;
        let _ = writeln!(out, "diff.mode = {}", diff_mode_word(view.diff.mode));
        line_flag(&mut out, "diff.word", view.diff.word_diff);
        line_flag(
            &mut out,
            "diff.ignore_whitespace",
            view.diff.ignore_whitespace,
        );
        line_flag(&mut out, "diff.whole_file", view.diff.whole_file);
        let layout = match view.file_layout {
            FileLayoutSetting::Path => "path",
            FileLayoutSetting::Tree => "tree",
        };
        let _ = writeln!(out, "details.layout = {layout}");
        // The other two are written only when they are not the default, so a file that never
        // changed them reads the same on an older version.
        for (key, layout) in [
            ("uncommitted.layout", view.uncommitted_layout),
            ("stash.layout", view.stash_layout),
        ] {
            if layout == FileLayoutSetting::Tree {
                let _ = writeln!(out, "{key} = tree");
            }
        }
        let columns = &view.columns;
        for (key, width) in [
            ("columns.labels", columns.labels),
            ("columns.graph", columns.graph),
            ("columns.author", columns.author),
            ("columns.date", columns.date),
            ("columns.sha", columns.sha),
            ("columns.meta", columns.meta),
            ("columns.narrow", columns.narrow),
        ] {
            if let Some(width) = width {
                let _ = writeln!(out, "{key} = {width}");
            }
        }
        for key in LayoutKey::ALL {
            if let Some(width) = view.layout.size(key) {
                let _ = writeln!(out, "{} = {width}", key.key());
            }
        }
        line_flag(
            &mut out,
            "panel.details_collapsed",
            view.layout.right_collapsed,
        );
        if view.layout.left_collapsed {
            out.push_str("layout.left_collapsed = on\n");
        }
        if let Some((width, height)) = view.layout.window_size() {
            let _ = writeln!(out, "window.size = {width}x{height}");
        }
        let kept: Vec<PathBuf> = self
            .tabs
            .tabs()
            .iter()
            .chain(self.tabs.recents())
            .map(|path| lexical_id(path))
            .collect();
        // The fold sections are what can make a file big: stop before the file is bigger than
        // the reader accepts, whatever the folds are.
        let room = MAX_FILE_BYTES / 2;
        'repos: for repo in self.fold_repos() {
            if !kept.contains(&lexical_id(&repo.repo)) {
                continue;
            }
            if out.len() >= room {
                break;
            }
            out.push_str("\n[folds ");
            escape_os(repo.repo.as_os_str(), Place::EndOfLine, &mut out);
            out.push_str("]\n");
            for (key, open) in &repo.folds {
                if out.len() >= room {
                    break 'repos;
                }
                let word = if *open { "open" } else { "closed" };
                let _ = writeln!(out, "{word} = {}", fold_text(key));
            }
        }
        out
    }
}

fn diff_mode_word(mode: DiffModeSetting) -> &'static str {
    match mode {
        DiffModeSetting::Unified => "unified",
        DiffModeSetting::Split => "split",
        DiffModeSetting::Inline => "inline",
    }
}

fn line_flag(out: &mut String, key: &str, on: bool) {
    let _ = writeln!(out, "{key} = {}", if on { "on" } else { "off" });
}

fn line_path(out: &mut String, key: &str, path: &Path) {
    let _ = write!(out, "{key} = ");
    escape_os(path.as_os_str(), Place::EndOfLine, out);
    out.push('\n');
}

fn section_word(section: Section) -> &'static str {
    match section {
        Section::Local => "local",
        Section::Remote => "remote",
        Section::Stashes => "stashes",
        Section::Tags => "tags",
    }
}

/// What a fold line says it is about.
pub(super) fn fold_text(key: &FoldKey) -> String {
    let mut out = String::new();
    match key {
        FoldKey::Section(section) => {
            let _ = write!(out, "section {}", section_word(*section));
        }
        FoldKey::Remote(name) => {
            out.push_str("remote ");
            escape_str(name, Place::Token, &mut out);
        }
        FoldKey::Folder { remote: None, path } => {
            out.push_str("folder ");
            escape_str(path, Place::Token, &mut out);
        }
        FoldKey::Folder {
            remote: Some(remote),
            path,
        } => {
            out.push_str("remote-folder ");
            escape_str(remote, Place::Token, &mut out);
            out.push(' ');
            escape_str(path, Place::Token, &mut out);
        }
    }
    out
}

/// What a value or key is trimmed of: spaces and tabs only, never other Unicode white space,
/// which a path may begin or end with.
const SPACE: [char; 2] = [' ', '\t'];

/// What the reader is in the middle of.
enum Part {
    /// Before the first section header.
    Top,
    /// The lines of this entry of `repos`.
    Folds(usize),
    /// A section this version does not know or cannot read: its lines are skipped.
    Skip,
}

/// The state of one pass over the text.
struct Reader {
    tabs: Vec<PathBuf>,
    active: Option<usize>,
    recents: Vec<PathBuf>,
    settings: Settings,
    repos: Vec<RepoFolds>,
    /// The place in `repos` of each identity (a map, so that a file of thousands of different
    /// headers is read in time proportionate to its size).
    repo_ids: std::collections::HashMap<PathBuf, usize>,
    part: Part,
    malformed: usize,
    unknown: usize,
}

impl Default for Reader {
    fn default() -> Self {
        Reader {
            tabs: Vec::new(),
            active: None,
            recents: Vec::new(),
            settings: Settings::new(),
            repos: Vec::new(),
            repo_ids: std::collections::HashMap::new(),
            part: Part::Top,
            malformed: 0,
            unknown: 0,
        }
    }
}

impl Reader {
    /// Reads all lines; the version of the header, or `None` if there is no usable header.
    fn read(&mut self, bytes: &[u8]) -> Option<u32> {
        if bytes.len() > MAX_FILE_BYTES {
            return None;
        }
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
        let mut lines = bytes.split(|byte| *byte == b'\n');
        let header = std::str::from_utf8(lines.next()?)
            .ok()?
            .trim_end_matches('\r');
        let version = header
            .strip_prefix(HEADER_WORD)?
            .strip_prefix(' ')?
            .trim()
            .parse::<u32>()
            .ok()?;
        for raw in lines {
            let Ok(line) = std::str::from_utf8(raw) else {
                self.malformed += 1;
                continue;
            };
            let line = line.trim_matches([' ', '\t', '\r']);
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') {
                self.section(line);
            } else if matches!(self.part, Part::Skip) {
                self.unknown += 1;
            } else if let Some((key, value)) = line.split_once('=') {
                let (key, value) = (key.trim_end_matches(SPACE), value.trim_start_matches(SPACE));
                if key.is_empty() {
                    self.malformed += 1;
                    continue;
                }
                match self.part {
                    Part::Top => self.top(key, value),
                    Part::Folds(at) => self.fold(at, key, value),
                    Part::Skip => {}
                }
            } else {
                self.malformed += 1;
            }
        }
        Some(version)
    }

    fn finish(mut self, version: Option<u32>) -> Parsed {
        let tabs = std::mem::take(&mut self.tabs);
        let recents = std::mem::take(&mut self.recents);
        self.settings.tabs = TabSet::from_parts(tabs, self.active, recents, lexical_id);
        for repo in &mut self.repos {
            canonical_folds(&mut repo.folds);
        }
        self.settings.set_fold_repos(self.repos);
        self.settings.prune_folds(lexical_id);
        Parsed {
            settings: self.settings,
            version,
            malformed_lines: self.malformed,
            unknown_lines: self.unknown,
        }
    }

    /// A `[...]` line.
    fn section(&mut self, line: &str) {
        let Some(inner) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) else {
            self.malformed += 1;
            self.part = Part::Skip;
            return;
        };
        let Some(path) = inner.strip_prefix("folds ") else {
            self.unknown += 1;
            self.part = Part::Skip;
            return;
        };
        let path = unescape_os(path.trim_matches(SPACE)).filter(|path| !path.is_empty());
        let Some(path) = path.map(PathBuf::from) else {
            self.malformed += 1;
            self.part = Part::Skip;
            return;
        };
        let id = lexical_id(&path);
        if let Some(at) = self.repo_ids.get(&id) {
            self.part = Part::Folds(*at);
        } else if self.repos.len() < MAX_REPO_SECTIONS {
            self.repo_ids.insert(id, self.repos.len());
            self.repos.push(RepoFolds {
                repo: path,
                folds: Vec::new(),
            });
            self.part = Part::Folds(self.repos.len() - 1);
        } else {
            self.part = Part::Skip;
        }
    }

    /// A `key = value` line before any section.
    fn top(&mut self, key: &str, value: &str) {
        let view = &mut self.settings.view;
        let ok = match key {
            "tab" => path(value).map(|p| {
                if self.tabs.len() < 2 * MAX_SAVED_TABS {
                    self.tabs.push(p);
                }
            }),
            "recent" => path(value).map(|p| {
                if self.recents.len() < 2 * MAX_SAVED_TABS {
                    self.recents.push(p);
                }
            }),
            "active" => value.parse::<usize>().ok().map(|n| self.active = Some(n)),
            "diff.mode" => match value {
                "unified" => Some(DiffModeSetting::Unified),
                "split" => Some(DiffModeSetting::Split),
                "inline" => Some(DiffModeSetting::Inline),
                _ => None,
            }
            .map(|mode| view.diff.mode = mode),
            "diff.word" => flag(value).map(|on| view.diff.word_diff = on),
            "diff.ignore_whitespace" => flag(value).map(|on| view.diff.ignore_whitespace = on),
            "diff.whole_file" => flag(value).map(|on| view.diff.whole_file = on),
            "details.layout" => layout_word(value).map(|layout| view.file_layout = layout),
            "uncommitted.layout" => layout_word(value).map(|l| view.uncommitted_layout = l),
            "stash.layout" => layout_word(value).map(|l| view.stash_layout = l),
            "columns.labels" => width(value).map(|w| view.columns.labels = Some(w)),
            "columns.graph" => width(value).map(|w| view.columns.graph = Some(w)),
            "columns.author" => width(value).map(|w| view.columns.author = Some(w)),
            "columns.date" => width(value).map(|w| view.columns.date = Some(w)),
            "columns.sha" => width(value).map(|w| view.columns.sha = Some(w)),
            "columns.meta" => width(value).map(|w| view.columns.meta = Some(w)),
            "columns.narrow" => width(value).map(|w| view.columns.narrow = Some(w)),
            "panel.details_collapsed" => flag(value).map(|on| view.layout.right_collapsed = on),
            "layout.left_collapsed" => flag(value).map(|on| view.layout.left_collapsed = on),
            "window.size" => {
                let size = value.split_once('x').and_then(|(width, height)| {
                    Some((width.parse::<f32>().ok()?, height.parse::<f32>().ok()?))
                });
                view.layout.set_window_size(size);
                // The setter keeps only a usable size.
                view.layout.window_size().map(|_| ())
            }
            other => match LayoutKey::ALL.into_iter().find(|key| key.key() == other) {
                Some(key) => width(value).map(|w| view.layout.set_size(key, Some(w))),
                None => {
                    self.unknown += 1;
                    return;
                }
            },
        };
        if ok.is_none() {
            self.malformed += 1;
        }
    }

    /// An `open = ...` or `closed = ...` line in a `[folds ...]` section.
    fn fold(&mut self, at: usize, key: &str, value: &str) {
        let open = match key {
            "open" => true,
            "closed" => false,
            _ => {
                self.unknown += 1;
                return;
            }
        };
        let Some(fold_key) = fold_key(value) else {
            self.malformed += 1;
            return;
        };
        // Repeats are sorted out at the end, so that a long file of them costs nothing here.
        let folds = &mut self.repos[at].folds;
        if folds.len() < MAX_FOLDS_PER_REPO {
            folds.push((fold_key, open));
        }
    }
}

fn path(value: &str) -> Option<PathBuf> {
    unescape_os(value)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

fn layout_word(value: &str) -> Option<FileLayoutSetting> {
    match value {
        "path" => Some(FileLayoutSetting::Path),
        "tree" => Some(FileLayoutSetting::Tree),
        _ => None,
    }
}

fn flag(value: &str) -> Option<bool> {
    match value {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

fn width(value: &str) -> Option<f32> {
    let width = value.parse::<f32>().ok()?;
    (width.is_finite() && width > 0. && width <= MAX_WIDTH).then_some(width)
}

/// The thing a fold line is about.
fn fold_key(value: &str) -> Option<FoldKey> {
    let mut words = value.split(' ');
    let kind = words.next()?;
    let mut word = || words.next().filter(|w| !w.is_empty());
    let key = match kind {
        "section" => FoldKey::Section(match word()? {
            "local" => Section::Local,
            "remote" => Section::Remote,
            "stashes" => Section::Stashes,
            "tags" => Section::Tags,
            _ => return None,
        }),
        "remote" => FoldKey::Remote(name(word()?)?),
        "folder" => FoldKey::Folder {
            remote: None,
            path: name(word()?)?,
        },
        "remote-folder" => {
            let remote = name(word()?)?;
            FoldKey::Folder {
                remote: Some(remote),
                path: name(word()?)?,
            }
        }
        _ => return None,
    };
    // Nothing may follow.
    words.next().is_none().then_some(key)
}

fn name(token: &str) -> Option<String> {
    unescape_str(token).filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::super::model::*;
    use super::super::tabs::{MAX_RECENTS, MAX_SAVED_TABS, TabSet, lexical_id};
    use super::*;
    use crate::panel::{FoldKey, Section};
    use std::path::{Path, PathBuf};

    fn p(name: &str) -> PathBuf {
        PathBuf::from(format!("~/code/{name}"))
    }

    fn parse(text: &str) -> Parsed {
        Settings::parse(text.as_bytes())
    }

    fn id(path: &Path) -> PathBuf {
        lexical_id(path)
    }

    fn sample() -> Settings {
        let mut s = Settings::new();
        s.tabs = TabSet::from_parts(vec![p("example"), p("other")], Some(1), vec![p("old")], id);
        s.view = ViewSettings {
            diff: DiffSettings {
                mode: DiffModeSetting::Split,
                word_diff: false,
                ignore_whitespace: true,
                whole_file: false,
            },
            file_layout: FileLayoutSetting::Tree,
            columns: ColumnWidths {
                labels: Some(200.),
                graph: Some(300.5),
                narrow: Some(180.),
                ..ColumnWidths::default()
            },
            ..ViewSettings::default()
        };
        s.view.layout.set_size(LayoutKey::LeftPanel, Some(260.));
        s.view.layout.right_collapsed = true;
        s.set_folds(
            &p("other"),
            vec![
                (FoldKey::Section(Section::Tags), true),
                (
                    FoldKey::Folder {
                        remote: None,
                        path: "feature/ui".into(),
                    },
                    false,
                ),
            ],
            id,
        );
        s
    }

    const SAMPLE_TEXT: &str = "\
gitmedussa-settings 1
# Written by gitMedussa. Edit it only while gitMedussa is closed.
tab = ~/code/example
tab = ~/code/other
active = 1
recent = ~/code/old
diff.mode = split
diff.word = off
diff.ignore_whitespace = on
diff.whole_file = off
details.layout = tree
columns.labels = 200
columns.graph = 300.5
columns.narrow = 180
panel.left = 260
panel.details_collapsed = on

[folds ~/code/other]
closed = folder feature/ui
open = section tags
";

    fn layout_sample() -> Settings {
        let mut s = Settings::new();
        let layout = &mut s.view.layout;
        layout.set_size(LayoutKey::LeftPanel, Some(260.));
        layout.set_size(LayoutKey::RightPanel, Some(410.5));
        layout.set_size(LayoutKey::HistoryList, Some(300.));
        layout.set_size(LayoutKey::BlameGutter, Some(170.));
        layout.left_collapsed = true;
        layout.right_collapsed = true;
        s
    }

    const LAYOUT_TEXT: &str = "\
panel.left = 260
panel.right = 410.5
layout.history_list = 300
layout.blame_gutter = 170
panel.details_collapsed = on
layout.left_collapsed = on
";

    #[test]
    fn the_layout_is_written_as_one_line_per_divider_and_per_collapsed_panel() {
        let text = layout_sample().to_text();
        assert!(text.contains(LAYOUT_TEXT), "{text}");
        let parsed = parse(&text);
        assert_eq!(parsed.settings, layout_sample());
        assert_eq!((parsed.malformed_lines, parsed.unknown_lines), (0, 0));
        assert_eq!(parsed.settings.to_text(), text);
    }

    #[test]
    fn the_keys_of_the_dividers_are_the_documented_ones() {
        let keys: Vec<_> = LayoutKey::ALL.iter().map(|key| key.key()).collect();
        assert_eq!(
            keys,
            [
                "panel.left",
                "panel.right",
                "layout.history_list",
                "layout.blame_gutter"
            ]
        );
    }

    #[test]
    fn defaults_write_no_layout_line_and_a_collapsed_left_panel_writes_one() {
        let text = Settings::new().to_text();
        assert!(!text.contains("layout."), "{text}");
        assert!(text.contains("\npanel.details_collapsed = off\n"), "{text}");
        let mut s = Settings::new();
        s.view.layout.left_collapsed = true;
        let text = s.to_text();
        assert!(text.contains("\nlayout.left_collapsed = on\n"), "{text}");
        assert!(text.contains("\npanel.details_collapsed = off\n"), "{text}");
        assert_eq!(parse(&text).settings, s);
    }

    #[test]
    fn a_file_of_version_0_5_0_reads_its_panel_widths_into_the_layout_and_keeps_its_keys() {
        let parsed = parse(
            "gitmedussa-settings 1\npanel.left = 300\npanel.right = 450\npanel.details_collapsed = off\n",
        );
        assert_eq!((parsed.malformed_lines, parsed.unknown_lines), (0, 0));
        let layout = parsed.settings.view.layout;
        assert_eq!(layout.size(LayoutKey::LeftPanel), Some(300.));
        assert_eq!(layout.size(LayoutKey::RightPanel), Some(450.));
        assert!(!layout.right_collapsed && !layout.left_collapsed);
        for key in &LayoutKey::ALL[2..] {
            assert_eq!(layout.size(*key), None, "{key:?}");
        }
        // Written back with the same keys, so version 0.5.0 still reads them.
        let text = parsed.settings.to_text();
        assert!(
            text.contains("panel.left = 300\npanel.right = 450\n"),
            "{text}"
        );
        assert!(!text.contains("layout."), "{text}");
    }

    #[test]
    fn a_layout_size_that_is_not_usable_falls_back_to_the_default_for_that_divider_only() {
        let parsed = parse(
            "gitmedussa-settings 1\n\
             panel.left = NaN\n\
             panel.right = -5\n\
             layout.history_list = inf\n\
             layout.blame_gutter = 0\n\
             layout.left_collapsed = maybe\n",
        );
        let layout = parsed.settings.view.layout;
        for key in LayoutKey::ALL {
            assert_eq!(layout.size(key), None, "{key:?}");
        }
        assert!(!layout.left_collapsed);
        assert_eq!(parsed.malformed_lines, 5);
        // One bad line does not take a good one with it.
        let parsed = parse("gitmedussa-settings 1\npanel.left = NaN\nlayout.blame_gutter = 170\n");
        assert_eq!(
            parsed.settings.view.layout.size(LayoutKey::BlameGutter),
            Some(170.)
        );
        assert_eq!(parsed.malformed_lines, 1);
    }

    #[test]
    fn the_graph_columns_have_one_key_each_and_no_layout_key() {
        // A saved size has exactly one key: the graph's widths stay `columns.*`, as in 0.5.0.
        // A `layout.graph_*` line is nothing this version writes: it is an unknown line.
        let parsed = parse(
            "gitmedussa-settings 1\ncolumns.date = 120\nlayout.graph_labels = 200\n\
             layout.graph_lanes = 120\nlayout.graph_date = 140\n",
        );
        assert_eq!((parsed.malformed_lines, parsed.unknown_lines), (0, 3));
        assert_eq!(parsed.settings.view.columns.date, Some(120.));
        assert_eq!(parsed.settings.view.layout, LayoutSettings::default());
        let text = parsed.settings.to_text();
        assert!(text.contains("columns.date = 120\n"), "{text}");
        assert!(!text.contains("layout."), "{text}");
    }

    #[test]
    fn the_last_layout_line_of_a_key_counts_and_an_unknown_one_is_skipped() {
        let parsed = parse(
            "gitmedussa-settings 1\nlayout.history_list = 200\nlayout.history_list = 250\nlayout.sideways = 9\n",
        );
        assert_eq!(
            parsed.settings.view.layout.size(LayoutKey::HistoryList),
            Some(250.)
        );
        assert_eq!((parsed.malformed_lines, parsed.unknown_lines), (0, 1));
    }

    #[test]
    fn a_size_set_by_the_program_that_is_not_usable_is_kept_as_the_default() {
        let mut layout = LayoutSettings::default();
        for bad in [f32::NAN, f32::INFINITY, -1., 0., MAX_WIDTH + 1.] {
            layout.set_size(LayoutKey::LeftPanel, Some(bad));
            assert_eq!(layout.size(LayoutKey::LeftPanel), None, "{bad}");
        }
        layout.set_size(LayoutKey::LeftPanel, Some(MAX_WIDTH));
        assert_eq!(layout.size(LayoutKey::LeftPanel), Some(MAX_WIDTH));
        layout.set_size(LayoutKey::LeftPanel, None);
        assert_eq!(layout, LayoutSettings::default());
    }

    #[test]
    fn the_other_two_file_layouts_are_written_only_when_they_are_tree() {
        let mut s = Settings::new();
        assert!(!s.to_text().contains("uncommitted.layout"));
        assert!(!s.to_text().contains("stash.layout"));
        s.view.uncommitted_layout = FileLayoutSetting::Tree;
        s.view.stash_layout = FileLayoutSetting::Tree;
        let text = s.to_text();
        assert!(text.contains("\nuncommitted.layout = tree\n"), "{text}");
        assert!(text.contains("\nstash.layout = tree\n"), "{text}");
        let again = Settings::parse(text.as_bytes());
        assert_eq!(again.settings.view, s.view);
        assert_eq!((again.malformed_lines, again.unknown_lines), (0, 0));
    }

    #[test]
    fn a_bad_word_for_the_other_layouts_is_read_as_the_default() {
        let parsed = Settings::parse(
            b"gitmedussa-settings 1\nuncommitted.layout = grid\nstash.layout = tree\n",
        );
        assert_eq!(parsed.malformed_lines, 1);
        let view = parsed.settings.view;
        assert_eq!(view.uncommitted_layout, FileLayoutSetting::Path);
        assert_eq!(view.stash_layout, FileLayoutSetting::Tree);
    }

    #[test]
    fn a_file_written_before_the_other_layouts_existed_reads_with_them_at_path() {
        let parsed = Settings::parse(SAMPLE_TEXT.as_bytes());
        assert_eq!((parsed.malformed_lines, parsed.unknown_lines), (0, 0));
        assert_eq!(
            parsed.settings.view.uncommitted_layout,
            FileLayoutSetting::Path
        );
        assert_eq!(parsed.settings.view.stash_layout, FileLayoutSetting::Path);
    }

    #[test]
    fn the_text_is_the_documented_format() {
        assert_eq!(sample().to_text(), SAMPLE_TEXT);
    }

    #[test]
    fn the_documented_example_reads_back_to_the_same_settings() {
        let parsed = parse(SAMPLE_TEXT);
        assert_eq!(parsed.settings, sample());
        assert_eq!(parsed.version, Some(1));
        assert_eq!((parsed.malformed_lines, parsed.unknown_lines), (0, 0));
    }

    #[test]
    fn the_defaults_write_a_file_that_reads_back_as_the_defaults() {
        let text = Settings::new().to_text();
        assert!(text.starts_with("gitmedussa-settings 1\n"));
        assert_eq!(parse(&text).settings, Settings::new());
    }

    #[test]
    fn writing_what_was_read_gives_the_same_text() {
        let text = sample().to_text();
        assert_eq!(parse(&text).settings.to_text(), text);
    }

    #[test]
    fn the_order_of_the_text_does_not_depend_on_how_the_folds_were_added() {
        let keys = [
            (FoldKey::Section(Section::Tags), true),
            (FoldKey::Remote("origin".into()), false),
            (
                FoldKey::Folder {
                    remote: Some("origin".into()),
                    path: "release".into(),
                },
                true,
            ),
            (FoldKey::Section(Section::Remote), true),
        ];
        let mut a = Settings::new();
        a.tabs.open(p("a"), id);
        let mut b = a.clone();
        a.set_folds(&p("a"), keys.to_vec(), id);
        let mut reversed = keys.to_vec();
        reversed.reverse();
        b.set_folds(&p("a"), reversed, id);
        assert_eq!(a.to_text(), b.to_text());
        let text = a.to_text();
        assert!(
            text.contains("open = remote-folder origin release\n"),
            "{text}"
        );
        assert!(text.contains("closed = remote origin\n"), "{text}");
    }

    #[test]
    fn every_fold_key_round_trips() {
        let mut s = Settings::new();
        s.tabs.open(p("a"), id);
        let mut folds = vec![];
        for section in Section::ALL {
            folds.push((FoldKey::Section(section), true));
        }
        for name in ["origin", "my remote", "100%", "sp\u{e9}cial", "a=b", "[x]"] {
            folds.push((FoldKey::Remote(name.into()), false));
            folds.push((
                FoldKey::Folder {
                    remote: Some(name.into()),
                    path: format!("{name}/sub dir/x"),
                },
                true,
            ));
            folds.push((
                FoldKey::Folder {
                    remote: None,
                    path: format!("{name}/local dir"),
                },
                false,
            ));
        }
        s.set_folds(&p("a"), folds.clone(), id);
        let back = parse(&s.to_text()).settings;
        let mut got: Vec<_> = back.folds_for(&p("a"), id).to_vec();
        let mut want = folds;
        let key = |f: &(FoldKey, bool)| format!("{f:?}");
        got.sort_by_key(key);
        want.sort_by_key(key);
        assert_eq!(got, want);
    }

    fn hostile_paths() -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = [
            "/a path/with spaces",
            " leading and trailing ",
            "/eq=uals/#hash/[brackets]/]x[",
            "/100%/%41/%u0041/%",
            "/caf\u{e9}/\u{65e5}\u{672c}/\u{1f600}",
            "/new\nline/car\rriage/tab\tstop",
            "/tab = fake\nactive = 0\ntab = /injected",
            "/\u{85}/\u{2028}/\u{2029}",
            "/[folds /injected]",
            "/ends in ideographic space\u{3000}",
            "\u{a0}starts with a no-break space",
            "/x\u{a0}",
            "/\u{2003}em\u{2003}",
            "# not a comment",
            "[not a section]",
            "gitmedussa-settings 9",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            v.push(PathBuf::from(std::ffi::OsString::from_vec(
                b"/bad/\xff\xfe/\x80".to_vec(),
            )));
        }
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStringExt;
            v.push(PathBuf::from(std::ffi::OsString::from_wide(&[
                0x43, 0x3a, 0x5c, 0xd800, 0x5c, 0xdc00,
            ])));
        }
        v
    }

    #[test]
    fn hostile_paths_round_trip_as_tabs_recents_and_fold_repositories() {
        let all = hostile_paths();
        let (tabs, recents) = all.split_at(all.len() - 4);
        let mut s = Settings::new();
        s.tabs = TabSet::from_parts(tabs.to_vec(), Some(2), recents.to_vec(), id);
        assert_eq!(
            s.tabs.tabs().len(),
            tabs.len(),
            "no tab lost to the identity"
        );
        for path in all.iter() {
            s.set_folds(path, vec![(FoldKey::Section(Section::Tags), true)], id);
        }
        let text = s.to_text();
        assert_eq!(text.lines().count(), text.matches('\n').count(), "{text:?}");
        let back = Settings::parse(text.as_bytes());
        assert_eq!(
            (back.malformed_lines, back.unknown_lines),
            (0, 0),
            "{text:?}"
        );
        assert_eq!(back.settings.tabs, s.tabs);
        assert_eq!(back.settings.fold_repos(), s.fold_repos());
        assert_eq!(back.settings, s);
    }

    #[test]
    fn a_path_cannot_inject_a_line() {
        let mut s = Settings::new();
        s.tabs.open(PathBuf::from("/x\nactive = 5\ntab = /y"), id);
        let back = parse(&s.to_text()).settings;
        assert_eq!(back.tabs.tabs().len(), 1);
        assert_eq!(back.tabs.active(), Some(0));
    }

    #[test]
    fn an_unknown_key_and_an_unknown_section_are_skipped() {
        let parsed = parse(
            "gitmedussa-settings 1\n\
             future.key = 1\n\
             tab = ~/code/a\n\
             [future-section x]\n\
             open = section tags\n\
             tab = ~/code/skipped\n\
             [folds ~/code/a]\n\
             closed = section local\n",
        );
        assert_eq!(parsed.settings.tabs.tabs(), [p("a")]);
        assert_eq!(parsed.unknown_lines, 4);
        assert_eq!(
            parsed.settings.folds_for(&p("a"), id),
            [(FoldKey::Section(Section::Local), false)]
        );
    }

    #[test]
    fn a_malformed_line_is_skipped_and_the_rest_is_kept() {
        let parsed = parse(
            "gitmedussa-settings 1\n\
             tab = ~/code/a\n\
             this line has no equals sign\n\
             tab = ~/code/bad%zz\n\
             tab =\n\
             tab = ~/code/nul%00\n\
             = no key\n\
             tab = ~/code/b\n\
             diff.mode = split\n",
        );
        assert_eq!(parsed.settings.tabs.tabs(), [p("a"), p("b")]);
        assert_eq!(parsed.settings.view.diff.mode, DiffModeSetting::Split);
        assert_eq!(parsed.malformed_lines, 5);
    }

    #[test]
    fn a_value_out_of_range_falls_back_to_its_default() {
        let parsed = parse(
            "gitmedussa-settings 1\n\
             diff.mode = diagonal\n\
             diff.word = maybe\n\
             diff.ignore_whitespace = 1\n\
             details.layout = grid\n\
             columns.labels = -5\n\
             columns.graph = 0\n\
             columns.author = NaN\n\
             columns.date = inf\n\
             columns.sha = 1e9\n\
             columns.meta = wide\n\
             panel.left = 99999\n\
             panel.right = 4096\n\
             panel.details_collapsed = nope\n\
             tab = ~/code/a\n\
             active = 7\n",
        );
        let view = parsed.settings.view;
        assert_eq!(view.diff, DiffSettings::default());
        assert_eq!(view.file_layout, FileLayoutSetting::Path);
        assert_eq!(view.columns, ColumnWidths::default());
        assert_eq!(view.layout.size(LayoutKey::LeftPanel), None);
        assert_eq!(view.layout.size(LayoutKey::RightPanel), Some(4096.));
        assert!(!view.layout.right_collapsed);
        assert_eq!(parsed.settings.tabs.active(), Some(0));
        assert_eq!(parsed.malformed_lines, 12);
    }

    #[test]
    fn a_missing_active_key_or_a_garbage_one_uses_the_first_tab() {
        for extra in [
            "",
            "active = x\n",
            "active = -1\n",
            "active = 99999999999999999999\n",
        ] {
            let parsed = parse(&format!(
                "gitmedussa-settings 1\ntab = ~/code/a\ntab = ~/code/b\n{extra}"
            ));
            assert_eq!(parsed.settings.tabs.active(), Some(0), "{extra:?}");
        }
        let parsed = parse("gitmedussa-settings 1\nactive = 3\n");
        assert_eq!(parsed.settings.tabs.active(), None);
    }

    #[test]
    fn the_last_value_of_a_key_counts() {
        let parsed = parse("gitmedussa-settings 1\ndiff.mode = split\ndiff.mode = inline\n");
        assert_eq!(parsed.settings.view.diff.mode, DiffModeSetting::Inline);
    }

    #[test]
    fn a_newer_version_is_read_as_far_as_it_is_understood() {
        let parsed = parse(
            "gitmedussa-settings 7\ntab = ~/code/a\ndiff.mode = inline\nnew.thing = 1\n[new x]\n",
        );
        assert_eq!(parsed.version, Some(7));
        assert_eq!(parsed.settings.tabs.tabs(), [p("a")]);
        assert_eq!(parsed.settings.view.diff.mode, DiffModeSetting::Inline);
        assert_eq!(parsed.unknown_lines, 2);
    }

    #[test]
    fn a_file_without_a_recognised_header_gives_the_defaults() {
        for text in [
            "",
            "\n\n",
            "tab = ~/code/a\n",
            "gitmedussa-settings\n",
            "gitmedussa-settings x\n",
            "gitmedussa-settings -1\n",
            "other-program 1\ntab = ~/code/a\n",
            "# comment first\ngitmedussa-settings 1\ntab = ~/code/a\n",
            "{\"json\": true}",
        ] {
            let parsed = parse(text);
            assert_eq!(parsed.settings, Settings::new(), "{text:?}");
            assert_eq!(parsed.version, None, "{text:?}");
        }
    }

    #[test]
    fn crlf_line_ends_and_a_byte_order_mark_are_read() {
        let text = format!("\u{feff}{}", SAMPLE_TEXT.replace('\n', "\r\n"));
        assert_eq!(parse(&text).settings, sample());
    }

    #[test]
    fn a_line_that_is_not_utf8_is_skipped_and_the_others_are_read() {
        let mut bytes = b"gitmedussa-settings 1\ntab = ~/code/a\ntab = ~/code/\xff\xfe\n".to_vec();
        bytes.extend_from_slice(b"tab = ~/code/b\n\xc3\n");
        let parsed = Settings::parse(&bytes);
        assert_eq!(parsed.settings.tabs.tabs(), [p("a"), p("b")]);
        assert_eq!(parsed.malformed_lines, 2);
    }

    #[test]
    fn a_truncated_file_gives_what_was_whole() {
        let full = sample().to_text();
        for cut in 0..full.len() {
            if !full.is_char_boundary(cut) {
                continue;
            }
            let parsed = parse(&full[..cut]);
            // Never more than the whole file says, and always a usable value.
            let again = parsed.settings.to_text();
            assert_eq!(parse(&again).settings, parsed.settings, "cut at {cut}");
        }
        let cut = full.find("diff.mode = ").unwrap() + "diff.mode = sp".len();
        let parsed = parse(&full[..cut]);
        assert_eq!(parsed.settings.tabs.tabs().len(), 2);
        assert_eq!(parsed.settings.view.diff, DiffSettings::default());
    }

    #[test]
    fn a_file_over_the_size_cap_gives_the_defaults() {
        let mut bytes = b"gitmedussa-settings 1\ntab = ~/code/a\n".to_vec();
        bytes.resize(MAX_FILE_BYTES + 1, b'#');
        let parsed = Settings::parse(&bytes);
        assert_eq!(parsed.settings, Settings::new());
        assert_eq!(parsed.version, None);
        bytes.truncate(MAX_FILE_BYTES);
        assert_eq!(Settings::parse(&bytes).settings.tabs.tabs().len(), 1);
    }

    #[test]
    fn garbage_never_panics_and_always_gives_usable_settings() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let valid = sample().to_text().into_bytes();
        for round in 0..3000 {
            let mut bytes = if round % 3 == 0 {
                (0..(next() % 400)).map(|_| next() as u8).collect()
            } else {
                valid.clone()
            };
            if round % 3 != 0 {
                for _ in 0..(1 + next() % 8) {
                    if bytes.is_empty() {
                        break;
                    }
                    let at = (next() as usize) % bytes.len();
                    match next() % 4 {
                        0 => bytes[at] = next() as u8,
                        1 => {
                            bytes.remove(at);
                        }
                        2 => bytes.insert(at, b"%=[]\n#\r "[(next() % 8) as usize]),
                        _ => bytes.truncate(at),
                    }
                }
            }
            let parsed = Settings::parse(&bytes);
            let text = parsed.settings.to_text();
            let again = parse(&text);
            assert_eq!(again.settings, parsed.settings, "round {round}");
            assert!(parsed.settings.tabs.tabs().len() <= MAX_SAVED_TABS);
            assert!(parsed.settings.tabs.recents().len() <= MAX_RECENTS);
        }
    }

    #[test]
    fn too_many_tabs_and_recents_are_cut() {
        let mut text = String::from("gitmedussa-settings 1\n");
        for n in 0..400 {
            text.push_str(&format!("tab = ~/code/t{n}\nrecent = ~/code/r{n}\n"));
        }
        let s = parse(&text).settings;
        assert_eq!(s.tabs.tabs().len(), MAX_SAVED_TABS);
        assert_eq!(s.tabs.recents().len(), MAX_RECENTS);
    }

    #[test]
    fn duplicates_and_recents_that_are_tabs_are_cleaned() {
        let s = parse(
            "gitmedussa-settings 1\ntab = ~/code/a\ntab = ~/code/a/\ntab = ~/code/b\n\
             recent = ~/code/b\nrecent = ~/code/c\nrecent = ~/code/c\n",
        )
        .settings;
        assert_eq!(s.tabs.tabs(), [p("a"), p("b")]);
        assert_eq!(s.tabs.recents(), [p("c")]);
    }

    #[test]
    fn folds_of_repositories_that_are_neither_tabs_nor_recents_are_dropped() {
        let s = parse(
            "gitmedussa-settings 1\ntab = ~/code/a\n\
             [folds ~/code/a]\nopen = section tags\n\
             [folds ~/code/gone]\nopen = section tags\n",
        )
        .settings;
        assert_eq!(s.fold_repos().len(), 1);
        assert_eq!(s.fold_repos()[0].repo, p("a"));
    }

    #[test]
    fn a_damaged_fold_line_is_skipped() {
        let parsed = parse(
            "gitmedussa-settings 1\ntab = ~/code/a\n[folds ~/code/a]\n\
             open = section tags\n\
             open = section nothing\n\
             open = remote\n\
             open = remote a b\n\
             open = folder\n\
             open = remote-folder only\n\
             open = unknown kind\n\
             maybe = section local\n\
             closed = remote o%zz\n\
             closed = folder x/y\n",
        );
        assert_eq!(parsed.settings.folds_for(&p("a"), id).len(), 2);
        assert_eq!(parsed.malformed_lines, 7);
        assert_eq!(parsed.unknown_lines, 1);
    }

    #[test]
    fn a_bad_section_header_skips_its_lines() {
        let parsed = parse(
            "gitmedussa-settings 1\ntab = ~/code/a\n[folds ~/code/a\nopen = section tags\n\
             [folds]\nopen = section tags\n[folds %zz]\nopen = section tags\n",
        );
        assert!(parsed.settings.fold_repos().is_empty());
    }

    #[test]
    fn the_folds_of_one_repository_are_cut() {
        let mut text = String::from("gitmedussa-settings 1\ntab = ~/code/a\n[folds ~/code/a]\n");
        for n in 0..(MAX_FOLDS_PER_REPO + 50) {
            text.push_str(&format!("closed = folder f{n}\n"));
        }
        let s = parse(&text).settings;
        assert_eq!(s.folds_for(&p("a"), id).len(), MAX_FOLDS_PER_REPO);
    }

    #[test]
    fn a_repository_section_written_twice_is_merged() {
        let s = parse(
            "gitmedussa-settings 1\ntab = ~/code/a\n[folds ~/code/a]\nopen = section tags\n\
             [folds ~/code/a]\nclosed = section local\n",
        )
        .settings;
        assert_eq!(s.folds_for(&p("a"), id).len(), 2);
    }

    #[test]
    fn a_file_the_program_wrote_is_never_over_the_size_cap_it_reads() {
        let mut s = Settings::new();
        let long = "x".repeat(60);
        for n in 0..MAX_SAVED_TABS {
            s.tabs.open(p(&format!("tab{n}")), id);
        }
        for n in 0..MAX_RECENTS {
            s.tabs.open(p(&format!("recent{n}")), id);
            s.tabs.close(MAX_SAVED_TABS, id);
        }
        let repos: Vec<PathBuf> = s
            .tabs
            .tabs()
            .iter()
            .chain(s.tabs.recents())
            .cloned()
            .collect();
        for repo in repos {
            let folds = (0..MAX_FOLDS_PER_REPO)
                .map(|f| {
                    (
                        FoldKey::Folder {
                            remote: Some(long.clone()),
                            path: format!("{long}/{f}/{long}"),
                        },
                        false,
                    )
                })
                .collect();
            s.set_folds(&repo, folds, id);
        }
        let text = s.to_text();
        assert!(text.len() <= MAX_FILE_BYTES, "{} bytes", text.len());
        let back = Settings::parse(text.as_bytes());
        assert_eq!(back.version, Some(1));
        assert_eq!(
            back.settings.tabs, s.tabs,
            "the tabs survive whatever the folds do"
        );
    }

    #[test]
    fn the_worst_files_within_the_size_cap_are_read_quickly() {
        let header = "gitmedussa-settings 1\n";
        let fill = |line: &dyn Fn(usize) -> String| {
            let mut text = String::from(header);
            let mut n = 0;
            while text.len() < MAX_FILE_BYTES - 100 {
                text.push_str(&line(n));
                n += 1;
            }
            text
        };
        let files = [
            ("distinct sections", fill(&|n| format!("[folds /r{n}]\n"))),
            (
                "one section, many folds",
                format!("{header}tab = /a\n[folds /a]\n{}", {
                    let mut lines = String::new();
                    let mut n = 0;
                    while lines.len() < MAX_FILE_BYTES - 200 {
                        lines.push_str(&format!("closed = folder f{}\n", n % 5000));
                        n += 1;
                    }
                    lines
                }),
            ),
            (
                "many tabs",
                fill(&|n| format!("tab = /t{n}\nrecent = /r{n}\n")),
            ),
            ("many unknown lines", fill(&|n| format!("k{n} = v\n"))),
        ];
        for (what, text) in files {
            let start = std::time::Instant::now();
            let parsed = Settings::parse(text.as_bytes());
            let took = start.elapsed();
            eprintln!(
                "worst case, {what}: {} bytes in {took:?} (this build)",
                text.len()
            );
            assert!(
                took < std::time::Duration::from_millis(1000),
                "{what}: {took:?}"
            );
            assert!(parsed.settings.tabs.tabs().len() <= MAX_SAVED_TABS);
        }
    }

    #[test]
    fn reading_a_realistic_file_is_fast() {
        // The settings are read on the way to the first frame: see the report of package 6.
        let mut s = Settings::new();
        for n in 0..10 {
            s.tabs.open(p(&format!("tab{n}")), id);
        }
        for n in 0..10 {
            s.tabs.open(p(&format!("recent{n}")), id);
            s.tabs.close(10, id);
        }
        for n in 0..10 {
            let folds = (0..30)
                .map(|f| {
                    (
                        FoldKey::Folder {
                            remote: None,
                            path: format!("feature/group{f}"),
                        },
                        false,
                    )
                })
                .collect();
            s.set_folds(&p(&format!("tab{n}")), folds, id);
        }
        let text = s.to_text();
        let start = std::time::Instant::now();
        let runs = 200;
        for _ in 0..runs {
            std::hint::black_box(Settings::parse(text.as_bytes()));
        }
        let each = start.elapsed() / runs;
        eprintln!("parse of {} bytes: {each:?} (this build)", text.len());
        assert!(each < std::time::Duration::from_millis(100), "{each:?}");
    }

    /// A small fixed-seed generator, so a failure repeats.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: usize) -> usize {
            (self.next() % n.max(1) as u64) as usize
        }
    }

    /// Reads `bytes`; whatever was understood must write and read back to the same settings.
    fn assert_reads_and_resaves(bytes: &[u8]) {
        let parsed = Settings::parse(bytes);
        let again = Settings::parse(parsed.settings.to_text().as_bytes());
        if parsed.version.is_some() {
            assert_eq!(again.version, Some(FORMAT_VERSION));
            assert_eq!(again.settings, parsed.settings);
            assert_eq!(again.malformed_lines, 0);
        }
    }

    fn valid_file() -> String {
        let mut s = Settings::new();
        for name in [
            "a b",
            " lead",
            "trail ",
            "100%41",
            "caf\u{e9}",
            "x\u{85}y",
            "\u{2028}",
        ] {
            s.tabs.open(p(name), id);
        }
        s.tabs.close(0, id);
        s.tabs.set_active(2);
        s.view.columns.author = Some(123.5);
        s.view.layout.set_size(LayoutKey::LeftPanel, Some(260.));
        s.view.layout.right_collapsed = true;
        s.view.diff.mode = DiffModeSetting::Split;
        s.set_folds(
            &p("100%41"),
            vec![
                (FoldKey::Section(Section::Tags), true),
                (
                    FoldKey::Folder {
                        remote: Some("or igin".into()),
                        path: "a/%b".into(),
                    },
                    false,
                ),
            ],
            id,
        );
        s.to_text()
    }

    #[test]
    fn fixed_seed_fuzz_never_panics_and_what_is_read_writes_back() {
        let full = valid_file().into_bytes();
        // Cut at every byte offset (also inside a multi-byte character).
        for cut in 0..=full.len() {
            assert_reads_and_resaves(&full[..cut]);
        }
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        for round in 0..3000 {
            let mut bytes = full.clone();
            for _ in 0..=rng.below(6) {
                let at = rng.below(bytes.len() + 1);
                match rng.below(4) {
                    0 if at < bytes.len() => bytes[at] = rng.next() as u8,
                    1 if at < bytes.len() => {
                        bytes.remove(at);
                    }
                    2 => bytes.insert(at, b"%u=[]\n\r #\xff\xc3"[rng.below(11)]),
                    _ => bytes.insert(at, rng.next() as u8),
                }
            }
            let _ = round;
            assert_reads_and_resaves(&bytes);
        }
        // Random bytes after a good header, and with no header at all.
        for _ in 0..500 {
            let mut bytes = b"gitmedussa-settings 1\n".to_vec();
            for _ in 0..rng.below(300) {
                bytes.push(rng.next() as u8);
            }
            assert_reads_and_resaves(&bytes);
            assert_reads_and_resaves(&bytes[22..]);
        }
    }

    #[test]
    fn escape_edge_cases_never_panic() {
        for value in [
            "%",
            "%u",
            "%u1",
            "%u12",
            "%u123",
            "%uD800",
            "%uDC00",
            "%uZZZZ",
            "%4",
            "%4G",
            "%00",
            "%u0000",
            "a%",
            "%%",
            "%u+123",
            "%\u{e9}1",
            "%u\u{e9}12",
        ] {
            let _ = path(value);
            let _ = name(value);
            let _ = fold_key(&format!("folder {value}"));
            let text = format!(
                "gitmedussa-settings 1\ntab = {value}\n[folds {value}]\nopen = remote {value}\n"
            );
            assert_reads_and_resaves(text.as_bytes());
        }
    }

    #[cfg(unix)]
    #[test]
    fn every_byte_value_in_a_unix_path_round_trips() {
        use std::os::unix::ffi::OsStringExt;
        for byte in 1u8..=255 {
            for bytes in [
                vec![b'/', byte],
                vec![byte, b'/', b'x'],
                vec![b'/', byte, byte],
            ] {
                let mut s = Settings::new();
                s.tabs.open(
                    PathBuf::from(std::ffi::OsString::from_vec(bytes.clone())),
                    id,
                );
                let back = Settings::parse(s.to_text().as_bytes());
                assert_eq!(back.settings.tabs, s.tabs, "byte {byte:#x}");
            }
        }
    }
}
