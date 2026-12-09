//! Numbers and sizes as the diff view's messages write them. Pure.

/// `1234567` as `"1,234,567"`.
pub fn group_digits(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A size for people: `"0 bytes"`, `"1 byte"`, `"512 bytes"`, `"1.5 KB"`, `"4.2 MB"`, `"2.0 GB"`.
/// Units are powers of 1024, with one decimal from KB up.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 3] = ["KB", "MB", "GB"];
    if bytes < 1024 {
        return match bytes {
            1 => "1 byte".to_string(),
            n => format!("{n} bytes"),
        };
    }
    let mut value = bytes as f64 / 1024.;
    let mut unit = 0;
    while value >= 1024. && unit + 1 < UNITS.len() {
        value /= 1024.;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

/// A size with its exact count: `"4.2 MB (4,404,019 bytes)"`; below 1 KB just `"512 bytes"`.
pub fn size_with_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        human_size(bytes)
    } else {
        format!("{} ({} bytes)", human_size(bytes), group_digits(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_are_grouped_in_threes() {
        assert_eq!(group_digits(0), "0");
        assert_eq!(group_digits(999), "999");
        assert_eq!(group_digits(1000), "1,000");
        assert_eq!(group_digits(1_234_567), "1,234,567");
        assert_eq!(group_digits(u64::MAX), "18,446,744,073,709,551,615");
    }

    #[test]
    fn sizes_are_read_in_the_largest_unit_under_a_thousand_and_twenty_four() {
        assert_eq!(human_size(0), "0 bytes");
        assert_eq!(human_size(1), "1 byte");
        assert_eq!(human_size(1023), "1023 bytes");
        assert_eq!(human_size(1024), "1.0 KB");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(human_size(4_404_019), "4.2 MB");
        assert_eq!(human_size(3 * 1024 * 1024 * 1024), "3.0 GB");
        assert_eq!(human_size(u64::MAX), "17179869184.0 GB");
    }

    #[test]
    fn the_exact_count_follows_from_one_kilobyte_up() {
        assert_eq!(size_with_bytes(512), "512 bytes");
        assert_eq!(size_with_bytes(4_404_019), "4.2 MB (4,404,019 bytes)");
    }
}
