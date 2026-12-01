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
        let _ = text;
        todo!("Diff::parse")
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
            DiffLineKind::Context | DiffLineKind::Added | DiffLineKind::Removed if !t.is_empty() => &t[1..],
            _ => t,
        }
    }
}

/// Default size of the generated diff, in lines.
pub const DEFAULT_DIFF_LINES: u32 = 20_000;

/// Generates a deterministic unified diff of about `target_lines` lines: several files (modified,
/// one new, one deleted, one binary), many hunks with context, added and removed lines of
/// source-code-like text, and a few very long lines. Line endings are `\n`.
pub fn generate_diff(seed: u64, target_lines: u32) -> String {
    let _ = (seed, target_lines, Rng::new(0));
    todo!("generate_diff")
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
                FileHeader, FileHeader, FileHeader, FileHeader, HunkHeader, Context, Removed, Added, Added, Context,
                HunkHeader, Context, Removed, Added, NoNewline, FileHeader, FileHeader
            ]
        );
        let nums: Vec<(Option<u32>, Option<u32>)> = d.lines()[5..15].iter().map(|l| (l.old_line, l.new_line)).collect();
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
        assert_eq!(d.content(6), "-- not a header, a removed line starting with two dashes");
        assert_eq!(d.line_text(4), "@@ -1,3 +1,4 @@ fn main() {");
        assert_eq!(
            d.files().iter().map(|f| f.path.as_str()).collect::<Vec<_>>(),
            vec!["src/a.rs", "new.txt", "old.txt", "img.png"]
        );
        let new_file = d.files()[1].first_line as usize;
        assert_eq!(d.line_text(new_file), "diff --git a/new.txt b/new.txt");
        let last = d.len() - 1;
        assert_eq!(d.lines()[last].kind, FileHeader);
        assert_eq!(d.line_text(last), "Binary files a/img.png and b/img.png differ");
        // Deleted file: removed line numbered in the old file.
        let gone = (0..d.len()).find(|&i| d.line_text(i) == "-gone").unwrap();
        assert_eq!((d.lines()[gone].old_line, d.lines()[gone].new_line), (Some(1), None));
    }

    #[test]
    fn accepts_crlf_and_rejects_broken_hunks() {
        let crlf = SAMPLE.replace('\n', "\r\n");
        let d = Diff::parse(crlf).unwrap();
        assert_eq!(d.content(6), "-- not a header, a removed line starting with two dashes");
        assert_eq!(d.len(), Diff::parse(SAMPLE.to_string()).unwrap().len());

        let bad = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,2 +1,2 @@\n a\n?b\n";
        let err = Diff::parse(bad.to_string()).unwrap_err();
        assert_eq!(err.line, 6);
        let bad_header = "diff --git a/x b/x\n@@ -x +1 @@\n";
        assert_eq!(Diff::parse(bad_header.to_string()).unwrap_err().line, 2);
        let short = "diff --git a/x b/x\n@@ -1,3 +1,3 @@\n a\n";
        assert!(Diff::parse(short.to_string()).is_err(), "hunk ends before its counts are met");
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
        let long = (0..d.len()).filter(|&i| d.line_text(i).len() > 1_000).count();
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
