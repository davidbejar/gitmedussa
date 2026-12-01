//! Large unified-diff fixture and a tiny parser to a plain line model, for the probes' diff views.

use crate::rng::Rng;

/// What a diff line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiffLineKind {
    /// A line before the first hunk of a file: `diff --git`, `index`, `---`, `+++`, mode lines,
    /// `Binary files ... differ`.
    FileHeader,
    /// `@@ -a,b +c,d @@ context`.
    HunkHeader,
    /// Unchanged line inside a hunk (has both line numbers).
    Context,
    /// Added line (new line number only).
    Added,
    /// Removed line (old line number only).
    Removed,
    /// `\ No newline at end of file`.
    NoNewline,
}

/// One line of a parsed diff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffLine {
    /// Kind of line.
    pub kind: DiffLineKind,
    /// Line number in the old file (context and removed lines).
    pub old_line: Option<u32>,
    /// Line number in the new file (context and added lines).
    pub new_line: Option<u32>,
    /// Byte range of the whole line in [`Diff::text`], without the line ending.
    pub start: u32,
    /// End of the byte range (exclusive).
    pub end: u32,
}

/// One file in a parsed diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffFile {
    /// Path (the new path; the old one for a deleted file).
    pub path: String,
    /// Index of the file's first line (its `diff --git` line) in [`Diff::lines`].
    pub first_line: u32,
}

/// A parse error, with the 1-based line number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffError {
    /// 1-based line number.
    pub line: u32,
    /// What was wrong.
    pub message: String,
}

impl std::fmt::Display for DiffError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "diff line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for DiffError {}

/// A parsed unified diff: the text plus one [`DiffLine`] per line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diff {
    text: String,
    lines: Vec<DiffLine>,
    files: Vec<DiffFile>,
}

impl Diff {
    /// Parses a unified diff as produced by `git diff`. Hunks are delimited by the counts in
    /// their `@@` headers, so a removed line whose text starts with `--` is never mistaken for a
    /// file header. `\r\n` line endings are accepted.
    pub fn parse(text: String) -> Result<Diff, DiffError> {
        let mut lines = Vec::new();
        let mut files: Vec<DiffFile> = Vec::new();
        let (mut old, mut new, mut rem_old, mut rem_new) = (0u32, 0u32, 0u32, 0u32);
        let mut pos = 0usize;
        let mut lineno = 0u32;
        let err = |line: u32, message: &str| DiffError {
            line,
            message: message.to_string(),
        };
        while pos < text.len() {
            let (line_end, next) = match text[pos..].find('\n') {
                Some(i) => (pos + i, pos + i + 1),
                None => (text.len(), text.len()),
            };
            let end = if line_end > pos && text.as_bytes()[line_end - 1] == b'\r' {
                line_end - 1
            } else {
                line_end
            };
            let line = &text[pos..end];
            lineno += 1;
            let (start, stop) = (pos as u32, end as u32);
            macro_rules! push {
                ($kind:expr, $old:expr, $new:expr) => {
                    lines.push(DiffLine {
                        kind: $kind,
                        old_line: $old,
                        new_line: $new,
                        start,
                        end: stop,
                    })
                };
            }
            if rem_old > 0 || rem_new > 0 {
                match line.as_bytes().first() {
                    Some(b' ') | None => {
                        if rem_old == 0 || rem_new == 0 {
                            return Err(err(lineno, "context line beyond the hunk's counts"));
                        }
                        push!(DiffLineKind::Context, Some(old), Some(new));
                        old += 1;
                        new += 1;
                        rem_old -= 1;
                        rem_new -= 1;
                    }
                    Some(b'-') => {
                        if rem_old == 0 {
                            return Err(err(lineno, "removed line beyond the hunk's old count"));
                        }
                        push!(DiffLineKind::Removed, Some(old), None);
                        old += 1;
                        rem_old -= 1;
                    }
                    Some(b'+') => {
                        if rem_new == 0 {
                            return Err(err(lineno, "added line beyond the hunk's new count"));
                        }
                        push!(DiffLineKind::Added, None, Some(new));
                        new += 1;
                        rem_new -= 1;
                    }
                    Some(b'\\') => push!(DiffLineKind::NoNewline, None, None),
                    _ => return Err(err(lineno, "unexpected line inside a hunk")),
                }
            } else if line.starts_with("@@") {
                let (a, b, c, d) =
                    parse_hunk_header(line).ok_or_else(|| err(lineno, "malformed hunk header"))?;
                push!(DiffLineKind::HunkHeader, None, None);
                (old, rem_old, new, rem_new) = (a, b, c, d);
            } else if line.starts_with('\\') {
                push!(DiffLineKind::NoNewline, None, None);
            } else {
                let index = lines.len() as u32;
                if let Some(rest) = line.strip_prefix("diff --git ") {
                    let path = rest.rsplit_once(" b/").map(|(_, p)| p).unwrap_or(rest);
                    files.push(DiffFile {
                        path: path.to_string(),
                        first_line: index,
                    });
                } else if let (Some(p), Some(f)) = (line.strip_prefix("+++ b/"), files.last_mut()) {
                    f.path = p.to_string();
                }
                push!(DiffLineKind::FileHeader, None, None);
            }
            pos = next;
        }
        if rem_old > 0 || rem_new > 0 {
            return Err(err(lineno, "the diff ends inside a hunk"));
        }
        Ok(Diff { text, lines, files })
    }

    /// The whole diff text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// All lines.
    pub fn lines(&self) -> &[DiffLine] {
        &self.lines
    }

    /// Number of lines.
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// True for an empty diff.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Files in order.
    pub fn files(&self) -> &[DiffFile] {
        &self.files
    }

    /// Full text of line `i` (with its `+`, `-` or space prefix).
    pub fn line_text(&self, i: usize) -> &str {
        let l = &self.lines[i];
        &self.text[l.start as usize..l.end as usize]
    }

    /// Text of line `i` without the one-character prefix of context, added and removed lines.
    pub fn content(&self, i: usize) -> &str {
        let t = self.line_text(i);
        match self.lines[i].kind {
            DiffLineKind::Context | DiffLineKind::Added | DiffLineKind::Removed
                if !t.is_empty() =>
            {
                &t[1..]
            }
            _ => t,
        }
    }
}

/// Parses `@@ -a[,b] +c[,d] @@...` into `(a, b, c, d)`; a missing count is 1.
fn parse_hunk_header(line: &str) -> Option<(u32, u32, u32, u32)> {
    let rest = line.strip_prefix("@@ -")?;
    let (ranges, _) = rest.split_once(" @@")?;
    let (old, new) = ranges.split_once(" +")?;
    let range = |r: &str| -> Option<(u32, u32)> {
        match r.split_once(',') {
            Some((a, b)) => Some((a.parse().ok()?, b.parse().ok()?)),
            None => Some((r.parse().ok()?, 1)),
        }
    };
    let (a, b) = range(old)?;
    let (c, d) = range(new)?;
    Some((a, b, c, d))
}

/// Default size of the generated diff, in lines.
pub const DEFAULT_DIFF_LINES: u32 = 20_000;

/// Generates a deterministic unified diff of about `target_lines` lines: several files (modified,
/// one new, one deleted, one binary), many hunks with context, added and removed lines of
/// source-code-like text, and a few very long lines. Line endings are `\n`.
pub fn generate_diff(seed: u64, target_lines: u32) -> String {
    let mut g = DiffGen {
        rng: Rng::new(seed ^ 0x0D1F_F00D_5EED),
        out: String::new(),
        lines: 0,
        depth: 0,
    };
    let t = target_lines.max(200);
    // (path, language, kind, share of the line budget in thousandths)
    let plan: [(&str, Lang, FileKind, u32); 12] = [
        ("src/graph/layout.rs", Lang::Rust, FileKind::Modified, 150),
        ("src/graph/render.rs", Lang::Rust, FileKind::Modified, 120),
        ("src/ui/theme.ts", Lang::Ts, FileKind::Modified, 90),
        (
            "src/ui/components/CommitRow.tsx",
            Lang::Ts,
            FileKind::Modified,
            110,
        ),
        ("src/git/parse_log.c", Lang::C, FileKind::Modified, 100),
        ("docs/architecture.md", Lang::Md, FileKind::Modified, 60),
        (
            "assets/fixtures/graph.min.json",
            Lang::Json,
            FileKind::LongLines,
            2,
        ),
        ("src/diff/word_diff.rs", Lang::Rust, FileKind::New, 90),
        (
            "src/legacy/old_renderer.ts",
            Lang::Ts,
            FileKind::Deleted,
            60,
        ),
        ("assets/icons/logo.png", Lang::Md, FileKind::Binary, 0),
        ("src/git/remote.rs", Lang::Rust, FileKind::Modified, 110),
        ("tests/graph_tests.rs", Lang::Rust, FileKind::Modified, 108),
    ];
    for (path, lang, kind, share) in plan {
        let budget = (t as u64 * share as u64 / 1000) as u32;
        g.file(path, lang, kind, budget);
    }
    g.out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lang {
    Rust,
    Ts,
    C,
    Md,
    Json,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FileKind {
    Modified,
    New,
    Deleted,
    Binary,
    LongLines,
}

const VARS: [&str; 20] = [
    "row", "lane", "commit", "parents", "edges", "width", "index", "cache", "buffer", "theme",
    "color", "node", "offset", "chip", "author", "subject", "range", "window", "slot", "count",
];
const FUNCS: [&str; 15] = [
    "layout_row",
    "draw_edges",
    "parse_header",
    "resolve_parent",
    "load_snapshot",
    "format_date",
    "measure_text",
    "intern_author",
    "find_lane",
    "push_chip",
    "render_node",
    "scroll_to",
    "hit_test",
    "clamp_range",
    "reuse_slot",
];
const TYPES: [&str; 10] = [
    "Row", "Lane", "Commit", "Edge", "Snapshot", "Theme", "Chip", "Range", "Window", "Graph",
];
const COMMENTS: [&str; 10] = [
    "Keep the lane of the first parent so a branch never drifts.",
    "This runs once per frame; do not allocate here.",
    "Clamp to the visible window before measuring text.",
    "TODO: handle the empty repository case.",
    "Merge commits draw a dot instead of an avatar.",
    "Edges leaving the node bend at the child row.",
    "Remote branches with a local twin share one chip.",
    "Reuse the buffer; the probe calls this every frame.",
    "Dates are relative to the newest commit.",
    "SAFETY: the index was checked above.",
];

struct DiffGen {
    rng: Rng,
    out: String,
    lines: u32,
    depth: u32,
}

impl DiffGen {
    fn emit(&mut self, line: &str) {
        self.out.push_str(line);
        self.out.push('\n');
        self.lines += 1;
    }

    fn hash(&mut self) -> String {
        format!("{:07x}", self.rng.next_u64() & 0xFFF_FFFF)
    }

    fn code(&mut self, lang: Lang) -> String {
        let r = &mut self.rng;
        let v = *r.pick(&VARS);
        let v2 = *r.pick(&VARS);
        let f = *r.pick(&FUNCS);
        let t = *r.pick(&TYPES);
        let n = r.range(0, 4096);
        let c = *r.pick(&COMMENTS);
        let roll = r.below(100);
        if lang == Lang::Md {
            return match roll {
                0..=9 => format!("## {t} {f}"),
                10..=24 => String::new(),
                25..=54 => format!("- `{f}` takes the {v} and returns the {v2} ({n} at most)."),
                _ => format!("{c} The {v} is stored next to the {v2}, so {f} stays cheap."),
            };
        }
        let indent = "    ".repeat(self.depth as usize + 1);
        if self.depth > 0 && roll < 12 {
            self.depth -= 1;
            let indent = "    ".repeat(self.depth as usize + 1);
            return format!("{indent}}}");
        }
        if self.depth < 3 && roll < 24 {
            self.depth += 1;
            return match lang {
                Lang::Rust => format!("{indent}if {v}.len() > {n} {{"),
                Lang::Ts => format!("{indent}for (const {v} of {v2}) {{"),
                _ => format!("{indent}if ({v}->count > {n}) {{"),
            };
        }
        match (lang, roll % 6) {
            (_, 0) if roll > 90 => String::new(),
            (Lang::Rust, 0) => format!("{indent}let {v} = {f}(&{v2}, {n});"),
            (Lang::Rust, 1) => format!("{indent}{v}.push({t}::new({v2}, {n}));"),
            (Lang::Rust, 2) => format!("{indent}// {c}"),
            (Lang::Rust, 3) => format!("{indent}let {v}: Vec<{t}> = Vec::with_capacity({n});"),
            (Lang::Rust, 4) => format!("{indent}self.{v} = self.{v2}.saturating_sub({n});"),
            (Lang::Rust, _) => format!("{indent}return Err(Error::Invalid{t}({v}));"),
            (Lang::Ts, 0) => format!("{indent}const {v} = await {f}({v2}, {n});"),
            (Lang::Ts, 1) => format!("{indent}{v}.push(new {t}({v2}));"),
            (Lang::Ts, 2) => format!("{indent}// {c}"),
            (Lang::Ts, 3) => format!("{indent}let {v}: {t}[] = [];"),
            (Lang::Ts, 4) => format!("{indent}this.{v} = Math.max(this.{v2}, {n});"),
            (Lang::Ts, _) => format!("{indent}if (!{v}) return null;"),
            (_, 0) => format!("{indent}{v} = {f}({v2}, {n});"),
            (_, 1) => format!("{indent}{v}->count += {n};"),
            (_, 2) => format!("{indent}/* {c} */"),
            (_, 3) => format!("{indent}struct {} *{v} = NULL;", t.to_lowercase()),
            (_, 4) => format!("{indent}memset({v}, 0, sizeof(*{v}));"),
            _ => format!("{indent}return -{n};"),
        }
    }

    fn header(&mut self, path: &str, kind: FileKind) {
        self.emit(&format!("diff --git a/{path} b/{path}"));
        let (h1, h2) = (self.hash(), self.hash());
        match kind {
            FileKind::New => {
                self.emit("new file mode 100644");
                self.emit(&format!("index 0000000..{h2}"));
                self.emit("--- /dev/null");
                self.emit(&format!("+++ b/{path}"));
            }
            FileKind::Deleted => {
                self.emit("deleted file mode 100644");
                self.emit(&format!("index {h1}..0000000"));
                self.emit(&format!("--- a/{path}"));
                self.emit("+++ /dev/null");
            }
            FileKind::Binary => {
                self.emit(&format!("index {h1}..{h2} 100644"));
                self.emit(&format!("Binary files a/{path} and b/{path} differ"));
            }
            _ => {
                self.emit(&format!("index {h1}..{h2} 100644"));
                self.emit(&format!("--- a/{path}"));
                self.emit(&format!("+++ b/{path}"));
            }
        }
    }

    fn file(&mut self, path: &str, lang: Lang, kind: FileKind, budget: u32) {
        self.depth = 0;
        self.header(path, kind);
        match kind {
            FileKind::Binary => {}
            FileKind::New | FileKind::Deleted => {
                let n = budget.max(1);
                let (sign, head) = if kind == FileKind::New {
                    ('+', format!("@@ -0,0 +1,{n} @@"))
                } else {
                    ('-', format!("@@ -1,{n} +0,0 @@"))
                };
                self.emit(&head);
                for _ in 0..n {
                    let l = self.code(lang);
                    self.emit(&format!("{sign}{l}"));
                }
            }
            FileKind::LongLines => {
                let mut at = 1;
                for _ in 0..2 {
                    at += self.rng.range(0, 3) as u32;
                    let (a, b) = (self.long_line(), self.long_line());
                    self.emit(&format!("@@ -{at},3 +{at},3 @@"));
                    self.emit(" {\"version\": 3,");
                    self.emit(&format!("-{a}"));
                    self.emit(&format!("+{b}"));
                    self.emit(" \"end\": true}");
                    at += 3;
                }
            }
            FileKind::Modified => self.hunks(lang, budget, path.ends_with("render.rs")),
        }
    }

    /// A minified-JSON-like line of 2,000 to 12,000 characters.
    fn long_line(&mut self) -> String {
        let len = self.rng.range(2_000, 12_000) as usize;
        let mut s = String::from(" \"lanes\": [");
        while s.len() < len {
            let v = *self.rng.pick(&VARS);
            s.push_str(&format!(
                "{{\"{v}\":{},\"c\":{}}},",
                self.rng.below(100_000),
                self.rng.below(8)
            ));
        }
        s.push_str("{}],");
        s
    }

    fn hunks(&mut self, lang: Lang, budget: u32, with_long_literal: bool) {
        let start = self.lines;
        let (mut old, mut new) = (1u32, 1u32);
        let mut long_literal = with_long_literal;
        while self.lines - start < budget {
            let gap = self.rng.range(5, 60) as u32;
            old += gap;
            new += gap;
            let mut body: Vec<String> = Vec::new();
            let (mut oc, mut nc) = (0u32, 0u32);
            let context = |g: &mut DiffGen, body: &mut Vec<String>, n: u32| {
                for _ in 0..n {
                    let l = g.code(lang);
                    body.push(format!(" {l}"));
                }
            };
            context(self, &mut body, 3);
            oc += 3;
            nc += 3;
            for block in 0..self.rng.range(1, 4) {
                if block > 0 {
                    let k = self.rng.range(1, 5) as u32;
                    context(self, &mut body, k);
                    oc += k;
                    nc += k;
                }
                let removed = self.rng.range(0, 6) as u32;
                let added = self.rng.range(if removed == 0 { 1 } else { 0 }, 9) as u32;
                for _ in 0..removed {
                    let l = self.code(lang);
                    body.push(format!("-{l}"));
                }
                for _ in 0..added {
                    let l = self.code(lang);
                    body.push(format!("+{l}"));
                }
                if long_literal && added > 0 {
                    // One very long added line: a string literal of about 1,500 characters.
                    long_literal = false;
                    let words: Vec<&str> = (0..230).map(|_| *self.rng.pick(&VARS)).collect();
                    body.push(format!("+    const HELP: &str = \"{}\";", words.join(" ")));
                    nc += 1;
                }
                oc += removed;
                nc += added;
            }
            context(self, &mut body, 3);
            oc += 3;
            nc += 3;
            let func = *self.rng.pick(&FUNCS);
            self.emit(&format!("@@ -{old},{oc} +{new},{nc} @@ fn {func}("));
            for l in &body {
                self.emit(l);
            }
            old += oc;
            new += nc;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DiffLineKind::*;
    use super::*;

    const SAMPLE: &str = "diff --git a/src/a.rs b/src/a.rs
index 1111111..2222222 100644
--- a/src/a.rs
+++ b/src/a.rs
@@ -1,3 +1,4 @@ fn main() {
 fn main() {
--- not a header, a removed line starting with two dashes
+++ not a header either, an added line
+    let x = 1;
     run();
@@ -10,2 +11,2 @@
 a
-b
+c
\\ No newline at end of file
diff --git a/new.txt b/new.txt
new file mode 100644
index 0000000..3333333
--- /dev/null
+++ b/new.txt
@@ -0,0 +1,2 @@
+one
+two
diff --git a/old.txt b/old.txt
deleted file mode 100644
--- a/old.txt
+++ /dev/null
@@ -1 +0,0 @@
-gone
diff --git a/img.png b/img.png
Binary files a/img.png and b/img.png differ
";

    fn kinds(d: &Diff) -> Vec<DiffLineKind> {
        d.lines().iter().map(|l| l.kind).collect()
    }

    #[test]
    fn parses_headers_hunks_and_line_numbers() {
        let d = Diff::parse(SAMPLE.to_string()).unwrap();
        assert_eq!(
            kinds(&d)[..17],
            [
                FileHeader, FileHeader, FileHeader, FileHeader, HunkHeader, Context, Removed,
                Added, Added, Context, HunkHeader, Context, Removed, Added, NoNewline, FileHeader,
                FileHeader
            ]
        );
        let nums: Vec<(Option<u32>, Option<u32>)> = d.lines()[5..15]
            .iter()
            .map(|l| (l.old_line, l.new_line))
            .collect();
        assert_eq!(
            nums,
            vec![
                (Some(1), Some(1)),
                (Some(2), None),
                (None, Some(2)),
                (None, Some(3)),
                (Some(3), Some(4)),
                (None, None),
                (Some(10), Some(11)),
                (Some(11), None),
                (None, Some(12)),
                (None, None),
            ]
        );
        assert_eq!(
            d.content(6),
            "-- not a header, a removed line starting with two dashes"
        );
        assert_eq!(d.line_text(4), "@@ -1,3 +1,4 @@ fn main() {");
        assert_eq!(
            d.files()
                .iter()
                .map(|f| f.path.as_str())
                .collect::<Vec<_>>(),
            vec!["src/a.rs", "new.txt", "old.txt", "img.png"]
        );
        let new_file = d.files()[1].first_line as usize;
        assert_eq!(d.line_text(new_file), "diff --git a/new.txt b/new.txt");
        let last = d.len() - 1;
        assert_eq!(d.lines()[last].kind, FileHeader);
        assert_eq!(
            d.line_text(last),
            "Binary files a/img.png and b/img.png differ"
        );
        // Deleted file: removed line numbered in the old file.
        let gone = (0..d.len()).find(|&i| d.line_text(i) == "-gone").unwrap();
        assert_eq!(
            (d.lines()[gone].old_line, d.lines()[gone].new_line),
            (Some(1), None)
        );
    }

    #[test]
    fn accepts_crlf_and_rejects_broken_hunks() {
        let crlf = SAMPLE.replace('\n', "\r\n");
        let d = Diff::parse(crlf).unwrap();
        assert_eq!(
            d.content(6),
            "-- not a header, a removed line starting with two dashes"
        );
        assert_eq!(d.len(), Diff::parse(SAMPLE.to_string()).unwrap().len());

        let bad = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,2 +1,2 @@\n a\n?b\n";
        let err = Diff::parse(bad.to_string()).unwrap_err();
        assert_eq!(err.line, 6);
        let bad_header = "diff --git a/x b/x\n@@ -x +1 @@\n";
        assert_eq!(Diff::parse(bad_header.to_string()).unwrap_err().line, 2);
        let short = "diff --git a/x b/x\n@@ -1,3 +1,3 @@\n a\n";
        assert!(
            Diff::parse(short.to_string()).is_err(),
            "hunk ends before its counts are met"
        );
    }

    #[test]
    fn generated_diff_is_large_deterministic_and_well_formed() {
        let a = generate_diff(1, DEFAULT_DIFF_LINES);
        assert_eq!(a, generate_diff(1, DEFAULT_DIFF_LINES));
        assert_ne!(a, generate_diff(2, DEFAULT_DIFF_LINES));
        let d = Diff::parse(a).unwrap();
        assert!((19_000..=21_000).contains(&d.len()), "{} lines", d.len());
        assert!(d.files().len() >= 8, "{} files", d.files().len());
        let count = |k| d.lines().iter().filter(|l| l.kind == k).count();
        assert!(count(HunkHeader) >= 200, "{} hunks", count(HunkHeader));
        assert!(count(Added) > 3_000 && count(Removed) > 2_000 && count(Context) > 5_000);
        let long = (0..d.len())
            .filter(|&i| d.line_text(i).len() > 1_000)
            .count();
        assert!((3..=20).contains(&long), "{long} very long lines");
        assert!(d.text().lines().any(|l| l.starts_with("Binary files")));
        assert!(d.text().contains("new file mode"));
        assert!(d.text().contains("deleted file mode"));
        assert!(!d.text().contains('\r'));
        // Line numbers increase within each file.
        let mut last = (0u32, 0u32);
        for l in d.lines() {
            match l.kind {
                FileHeader => last = (0, 0),
                Context | Added | Removed => {
                    if let Some(o) = l.old_line {
                        assert!(o > last.0);
                        last.0 = o;
                    }
                    if let Some(n) = l.new_line {
                        assert!(n > last.1);
                        last.1 = n;
                    }
                }
                _ => {}
            }
        }
    }
}
