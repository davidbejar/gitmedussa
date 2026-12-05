//! The text of a row, as pure functions: no GPUI, no clock (the caller passes "now").

use crate::theme;

/// How long ago `then` was, seen from `now` (both seconds since 1970): "just now", "5 minutes
/// ago", "3 hours ago", "yesterday", "4 days ago", "last week", "2 weeks ago", "3 months ago",
/// "2 years ago". A time after `now` (clock skew in the history) reads as "just now".
pub fn relative_date(now: i64, then: i64) -> String {
    const MINUTE: i64 = 60;
    const HOUR: i64 = 60 * MINUTE;
    const DAY: i64 = 24 * HOUR;
    let seconds = now.saturating_sub(then);
    let days = seconds / DAY;
    let (count, unit) = if seconds < MINUTE {
        return "just now".to_string();
    } else if seconds < HOUR {
        (seconds / MINUTE, "minute")
    } else if seconds < DAY {
        (seconds / HOUR, "hour")
    } else if days == 1 {
        return "yesterday".to_string();
    } else if days < 7 {
        (days, "day")
    } else if days < 14 {
        return "last week".to_string();
    } else if days < 30 {
        (days / 7, "week")
    } else if days < 365 {
        ((days / 30).min(11), "month")
    } else {
        (days / 365, "year")
    };
    if count == 1 {
        format!("1 {unit} ago")
    } else {
        format!("{count} {unit}s ago")
    }
}

/// The name to show for an author: the name; when it is empty or only white space, the part of
/// the email before the `@` (the whole email when that part is empty); `""` when both are empty.
pub fn author_label<'a>(name: &'a str, email: &'a str) -> &'a str {
    if !name.trim().is_empty() {
        return name;
    }
    match email.split_once('@') {
        Some((local, _)) if !local.is_empty() => local,
        _ => email,
    }
}

/// Up to two capital letters for an avatar, from an author name: the first letter of the first and
/// of the last word, or the first two letters of a single word. Words are cut on whitespace and
/// letters are found by characters, not bytes. `"?"` when the name has no letter or digit.
pub fn initials(name: &str) -> String {
    // The first letter or digit of a word, in capitals (some letters have a longer capital form:
    // the first character of it is kept).
    fn lead(word: &str) -> Option<char> {
        word.chars()
            .find(|c| c.is_alphanumeric())
            .and_then(|c| c.to_uppercase().next())
    }
    let mut words = name
        .split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric));
    let Some(first) = words.next() else {
        return "?".to_string();
    };
    let mut out = String::with_capacity(8);
    out.extend(lead(first));
    match words.next_back() {
        Some(last) => out.extend(lead(last)),
        None => {
            // One word: its first two letters.
            let second = first
                .chars()
                .filter(|c| c.is_alphanumeric())
                .nth(1)
                .and_then(|c| c.to_uppercase().next());
            out.extend(second);
        }
    }
    out
}

/// The avatar colour of an author, `0xRRGGBB`, from a fixed palette: the same text always gives
/// the same colour. The caller passes the email when there is one (it is the better identity)
/// and the name otherwise.
pub fn avatar_color(identity: &str) -> u32 {
    // FNV-1a over the lower-cased bytes: stable across runs and platforms, no allocation.
    let mut hash: u32 = 0x811c_9dc5;
    for byte in identity.bytes() {
        hash ^= u32::from(byte.to_ascii_lowercase());
        hash = hash.wrapping_mul(0x0100_0193);
    }
    // Mix the high bits down: the low bits of FNV-1a are the weakest.
    hash ^= hash >> 15;
    theme::AVATAR_PALETTE[hash as usize % AVATAR_COLORS]
}

/// How many colours the avatar palette has.
pub const AVATAR_COLORS: usize = theme::AVATAR_PALETTE.len();

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;
    const MIN: i64 = 60;
    const HOUR: i64 = 3600;
    const DAY: i64 = 86_400;

    fn ago(seconds: i64) -> String {
        relative_date(NOW, NOW - seconds)
    }

    #[test]
    fn under_a_minute_is_just_now() {
        assert_eq!(ago(0), "just now");
        assert_eq!(ago(59), "just now");
    }

    #[test]
    fn a_time_after_now_is_just_now() {
        assert_eq!(ago(-5), "just now");
        assert_eq!(ago(-10 * DAY), "just now");
        assert_eq!(relative_date(i64::MIN, i64::MAX), "just now");
        assert!(
            relative_date(i64::MAX, i64::MIN).ends_with(" years ago"),
            "no overflow"
        );
    }

    #[test]
    fn minutes() {
        assert_eq!(ago(MIN), "1 minute ago");
        assert_eq!(ago(119), "1 minute ago");
        assert_eq!(ago(2 * MIN), "2 minutes ago");
        assert_eq!(ago(HOUR - 1), "59 minutes ago");
    }

    #[test]
    fn hours() {
        assert_eq!(ago(HOUR), "1 hour ago");
        assert_eq!(ago(2 * HOUR + 59 * MIN), "2 hours ago");
        assert_eq!(ago(DAY - 1), "23 hours ago");
    }

    #[test]
    fn days() {
        assert_eq!(ago(DAY), "yesterday");
        assert_eq!(ago(2 * DAY - 1), "yesterday");
        assert_eq!(ago(2 * DAY), "2 days ago");
        assert_eq!(ago(6 * DAY + HOUR), "6 days ago");
    }

    #[test]
    fn weeks() {
        assert_eq!(ago(7 * DAY), "last week");
        assert_eq!(ago(13 * DAY), "last week");
        assert_eq!(ago(14 * DAY), "2 weeks ago");
        assert_eq!(ago(29 * DAY), "4 weeks ago");
    }

    #[test]
    fn months_and_years() {
        assert_eq!(ago(30 * DAY), "1 month ago");
        assert_eq!(ago(59 * DAY), "1 month ago");
        assert_eq!(ago(60 * DAY), "2 months ago");
        assert_eq!(ago(364 * DAY), "11 months ago");
        assert_eq!(ago(365 * DAY), "1 year ago");
        assert_eq!(ago(2 * 365 * DAY), "2 years ago");
        assert_eq!(ago(20 * 365 * DAY), "20 years ago");
    }

    #[test]
    fn initials_of_two_words_are_the_first_letters() {
        assert_eq!(initials("Ada Lovelace"), "AL");
        assert_eq!(initials("ada lovelace"), "AL");
    }

    #[test]
    fn initials_of_many_words_are_the_first_and_the_last() {
        assert_eq!(initials("Mary Jane van der Berg"), "MB");
        assert_eq!(initials("  Leo   Brandt  "), "LB");
    }

    #[test]
    fn initials_of_one_word_are_its_first_two_letters() {
        assert_eq!(initials("linus"), "LI");
        assert_eq!(initials("x"), "X");
    }

    #[test]
    fn initials_work_on_characters_not_bytes() {
        assert_eq!(initials("Tomás Ferreira"), "TF");
        assert_eq!(initials("Ünal Çelik"), "ÜÇ");
        assert_eq!(initials("李 雷"), "李雷");
        assert_eq!(initials("ßeta"), "SE");
    }

    #[test]
    fn initials_skip_punctuation_and_survive_odd_names() {
        assert_eq!(initials("(bot) release-bot"), "BR");
        assert_eq!(initials(""), "?");
        assert_eq!(initials("   "), "?");
        assert_eq!(initials("--- ***"), "?");
    }

    #[test]
    fn an_empty_name_is_shown_as_the_local_part_of_the_email() {
        assert_eq!(author_label("Ada", "ada@example.org"), "Ada");
        assert_eq!(author_label("", "deploy-bot@example.invalid"), "deploy-bot");
        assert_eq!(author_label("  \t", "bot@example.invalid"), "bot");
        assert_eq!(author_label("", "no-at-sign"), "no-at-sign");
        assert_eq!(author_label("", "@example.invalid"), "@example.invalid");
        assert_eq!(author_label("", ""), "");
        assert_eq!(author_label(" ", ""), "");
        assert_eq!(
            initials(author_label("", "deploy-bot@example.invalid")),
            "DE"
        );
        assert_eq!(initials(author_label("", "")), "?");
    }

    #[test]
    fn avatar_colour_is_deterministic_and_comes_from_the_palette() {
        assert_eq!(
            avatar_color("ada@example.org"),
            avatar_color("ada@example.org")
        );
        let colours: std::collections::HashSet<u32> = (0..500)
            .map(|n| avatar_color(&format!("person{n}@example.org")))
            .collect();
        assert_eq!(
            colours.len(),
            AVATAR_COLORS,
            "all of the palette gets used, nothing else"
        );
        assert!(!colours.contains(&0));
    }

    #[test]
    fn avatar_colour_of_an_empty_identity_is_in_the_palette_too() {
        assert_ne!(avatar_color(""), 0);
    }
}
