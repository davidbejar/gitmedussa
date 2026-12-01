//! Date formatting for rows, without a time-zone database.

use std::fmt::Write;

/// Appends a relative date such as `3 days ago` for time `t` seen at time `now` (both seconds
/// since the Unix epoch). Months are 30 days and years 365 days.
pub fn format_relative(out: &mut String, t: i64, now: i64) {
    const MINUTE: i64 = 60;
    const HOUR: i64 = 60 * MINUTE;
    const DAY: i64 = 24 * HOUR;
    let d = now - t;
    if d < 0 {
        out.push_str("in the future");
        return;
    }
    let (n, unit) = match d {
        _ if d < MINUTE => {
            out.push_str("just now");
            return;
        }
        _ if d < HOUR => (d / MINUTE, "minute"),
        _ if d < DAY => (d / HOUR, "hour"),
        _ if d < 30 * DAY => (d / DAY, "day"),
        _ if d < 365 * DAY => (d / (30 * DAY), "month"),
        _ => (d / (365 * DAY), "year"),
    };
    let _ = write!(out, "{n} {unit}{} ago", if n == 1 { "" } else { "s" });
}

/// Appends `YYYY-MM-DD HH:MM` for time `t` shown in the UTC offset `tz_minutes` (the author's own
/// offset, as `git log` shows it by default).
pub fn format_absolute(out: &mut String, t: i64, tz_minutes: i16) {
    let local = t + tz_minutes as i64 * 60;
    let (y, m, d) = civil_from_days(local.div_euclid(86_400));
    let secs = local.rem_euclid(86_400);
    let _ = write!(
        out,
        "{y:04}-{m:02}-{d:02} {:02}:{:02}",
        secs / 3600,
        secs % 3600 / 60
    );
}

/// Proleptic Gregorian date of a day count since 1970-01-01 (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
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
