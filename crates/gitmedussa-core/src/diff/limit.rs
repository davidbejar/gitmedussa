//! The size limit above which a diff is not computed unless the user asks ("load anyway").

use super::lines::count_lines;

/// Default limit on lines, counted over both sides.
pub const DEFAULT_MAX_LINES: u64 = 20_000;
/// Default limit on bytes, counted over both sides: 5 MiB (see
/// [`SizeLimit`]).
pub const DEFAULT_MAX_BYTES: u64 = 5 * 1024 * 1024;

/// Which limit a pair of files went over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exceeded {
    /// `old bytes + new bytes` is above [`SizeLimit::max_bytes`].
    Bytes,
    /// `old lines + new lines` is above [`SizeLimit::max_lines`].
    Lines,
}

/// The answer of a size check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeCheck {
    /// Within both limits: diff it.
    Fits,
    /// Over a limit: show "too large" with a "load anyway" button.
    TooLarge(Exceeded),
    /// The sizes alone cannot tell; count the lines and call [`SizeLimit::check_lines`] (or call
    /// [`SizeLimit::check_content`], which does both).
    NeedLineCount,
}

/// Limits above which a file diff is refused until the user says "load anyway".
///
/// # Counting rule
///
/// Both limits are counted **over both sides together**: `old + new`.
///
/// - Bytes: the length of the old content plus the length of the new content. An absent side
///   counts 0.
/// - Lines: the lines of the old content plus the lines of the new content. A line is a run of
///   bytes ending in `\n`; a last run without a `\n` counts as a line; an empty buffer has 0
///   lines.
///
/// A limit is exceeded when the count is **strictly greater** than it: exactly 20,000 lines or
/// exactly 5 MiB is allowed. The default byte limit is 5 MiB (5 x 1,048,576), the default line
/// limit 20,000.
///
/// Override ("load anyway"): the caller does not check, or uses [`SizeLimit::unlimited`]. The
/// diff functions themselves never refuse on size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SizeLimit {
    /// The most lines, both sides together.
    pub max_lines: u64,
    /// The most bytes, both sides together.
    pub max_bytes: u64,
}

impl Default for SizeLimit {
    fn default() -> Self {
        SizeLimit {
            max_lines: DEFAULT_MAX_LINES,
            max_bytes: DEFAULT_MAX_BYTES,
        }
    }
}

impl SizeLimit {
    /// No limit at all ("load anyway").
    pub const fn unlimited() -> SizeLimit {
        SizeLimit {
            max_lines: u64::MAX,
            max_bytes: u64::MAX,
        }
    }

    /// The cheap check, from the sizes of the two sides alone (for example from `git cat-file -s`),
    /// before any content is read.
    ///
    /// Answers [`SizeCheck::TooLarge`] when the bytes are over the limit, [`SizeCheck::Fits`] when
    /// even one line per byte would stay within the line limit, and [`SizeCheck::NeedLineCount`]
    /// otherwise.
    pub fn check_sizes(&self, old_bytes: u64, new_bytes: u64) -> SizeCheck {
        let bytes = old_bytes.saturating_add(new_bytes);
        if bytes > self.max_bytes {
            SizeCheck::TooLarge(Exceeded::Bytes)
        } else if bytes <= self.max_lines {
            // A buffer has at most one line per byte, so the lines are within the limit too.
            SizeCheck::Fits
        } else {
            SizeCheck::NeedLineCount
        }
    }

    /// The check from line counts (never answers `NeedLineCount`).
    pub fn check_lines(&self, old_lines: u64, new_lines: u64) -> SizeCheck {
        if old_lines.saturating_add(new_lines) > self.max_lines {
            SizeCheck::TooLarge(Exceeded::Lines)
        } else {
            SizeCheck::Fits
        }
    }

    /// Both checks in order on content already in memory: sizes first, line count only when
    /// needed. Never answers `NeedLineCount`. An absent side is `None`.
    pub fn check_content(&self, old: Option<&[u8]>, new: Option<&[u8]>) -> SizeCheck {
        let len = |side: Option<&[u8]>| side.map_or(0, |data| data.len() as u64);
        match self.check_sizes(len(old), len(new)) {
            SizeCheck::NeedLineCount => {
                let lines = |side: Option<&[u8]>| side.map_or(0, count_lines);
                self.check_lines(lines(old), lines(new))
            }
            answer => answer,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_20000_lines_and_5_mib() {
        let limit = SizeLimit::default();
        assert_eq!(limit.max_lines, 20_000);
        assert_eq!(limit.max_bytes, 5 * 1024 * 1024);
    }

    #[test]
    fn too_many_bytes_is_answered_from_sizes_alone() {
        let limit = SizeLimit::default();
        let max = limit.max_bytes;
        assert_eq!(limit.check_sizes(max, 0), SizeCheck::NeedLineCount);
        assert_eq!(
            limit.check_sizes(max, 1),
            SizeCheck::TooLarge(Exceeded::Bytes)
        );
        // Both sides count together.
        assert_eq!(
            limit.check_sizes(max / 2 + 1, max / 2 + 1),
            SizeCheck::TooLarge(Exceeded::Bytes)
        );
        assert_eq!(
            limit.check_sizes(u64::MAX, u64::MAX),
            SizeCheck::TooLarge(Exceeded::Bytes)
        );
    }

    #[test]
    fn small_files_fit_without_counting_lines() {
        let limit = SizeLimit::default();
        assert_eq!(limit.check_sizes(0, 0), SizeCheck::Fits);
        assert_eq!(limit.check_sizes(10_000, 10_000), SizeCheck::Fits);
        assert_eq!(limit.check_sizes(10_000, 10_001), SizeCheck::NeedLineCount);
    }

    #[test]
    fn lines_are_counted_over_both_sides_and_exactly_the_limit_is_allowed() {
        let limit = SizeLimit::default();
        assert_eq!(limit.check_lines(10_000, 10_000), SizeCheck::Fits);
        assert_eq!(
            limit.check_lines(10_000, 10_001),
            SizeCheck::TooLarge(Exceeded::Lines)
        );
        assert_eq!(
            limit.check_lines(20_001, 0),
            SizeCheck::TooLarge(Exceeded::Lines)
        );
    }

    #[test]
    fn content_check_counts_lines_only_when_sizes_cannot_tell() {
        let limit = SizeLimit {
            max_lines: 4,
            max_bytes: 1000,
        };
        let three = b"a\nb\nc\n";
        let two = b"x\ny";
        // 6 + 3 bytes > 4 lines' worth: lines are counted: 3 + 2 = 5 > 4.
        assert_eq!(
            limit.check_content(Some(three), Some(two)),
            SizeCheck::TooLarge(Exceeded::Lines)
        );
        assert_eq!(limit.check_content(Some(three), None), SizeCheck::Fits);
        assert_eq!(limit.check_content(None, None), SizeCheck::Fits);
        let big = vec![b'a'; 1001];
        assert_eq!(
            limit.check_content(Some(&big), None),
            SizeCheck::TooLarge(Exceeded::Bytes)
        );
    }

    #[test]
    fn unlimited_accepts_anything() {
        let limit = SizeLimit::unlimited();
        assert_eq!(
            limit.check_sizes(u64::MAX / 2, u64::MAX / 2),
            SizeCheck::Fits
        );
        assert_eq!(limit.check_lines(u64::MAX, 0), SizeCheck::Fits);
    }
}
