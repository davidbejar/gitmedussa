//! Date formatting for rows, without a time-zone database.

use std::fmt::Write;

/// Appends a relative date such as `3 days ago` for time `t` seen at time `now` (both seconds
/// since the Unix epoch). Months are 30 days and years 365 days.
pub fn format_relative(out: &mut String, t: i64, now: i64) {
    let _ = (out, t, now);
    todo!("format_relative")
}

/// Appends `YYYY-MM-DD HH:MM` for time `t` shown in the UTC offset `tz_minutes` (the author's own
/// offset, as `git log` shows it by default).
pub fn format_absolute(out: &mut String, t: i64, tz_minutes: i16) {
    let _ = (out, t, tz_minutes);
    todo!("format_absolute")
}

#[allow(dead_code)]
fn unused(out: &mut String) {
    let _ = write!(out, "");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(delta: i64) -> String {
        let mut s = String::new();
        format_relative(&mut s, 1_000_000_000, 1_000_000_000 + delta);
        s
    }

    fn abs(t: i64, tz: i16) -> String {
        let mut s = String::new();
        format_absolute(&mut s, t, tz);
        s
    }

    #[test]
    fn relative_dates() {
        let day = 86_400;
        let cases = [
            (0, "just now"),
            (59, "just now"),
            (60, "1 minute ago"),
            (125, "2 minutes ago"),
            (3_600, "1 hour ago"),
            (7_199, "1 hour ago"),
            (day, "1 day ago"),
            (2 * day + 5, "2 days ago"),
            (29 * day, "29 days ago"),
            (30 * day, "1 month ago"),
            (364 * day, "12 months ago"),
            (365 * day, "1 year ago"),
            (800 * day, "2 years ago"),
            (-100, "in the future"),
        ];
        for (delta, want) in cases {
            assert_eq!(rel(delta), want, "delta {delta}");
        }
    }

    #[test]
    fn absolute_dates() {
        assert_eq!(abs(0, 0), "1970-01-01 00:00");
        assert_eq!(abs(-60, 0), "1969-12-31 23:59");
        assert_eq!(abs(1_700_000_000, 0), "2023-11-14 22:13");
        assert_eq!(abs(1_700_000_000, 60), "2023-11-14 23:13");
        assert_eq!(abs(1_700_000_000, -23 * 60), "2023-11-13 23:13");
        assert_eq!(abs(951_782_400, 0), "2000-02-29 00:00");
        assert_eq!(abs(4_102_444_800, 0), "2100-01-01 00:00");
    }

    #[test]
    fn appends_rather_than_replaces() {
        let mut s = String::from("x ");
        format_absolute(&mut s, 0, 0);
        format_relative(&mut s, 0, 0);
        assert_eq!(s, "x 1970-01-01 00:00just now");
    }
}
