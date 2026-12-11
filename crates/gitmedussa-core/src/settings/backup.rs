//! Keeping a settings file that cannot be understood, instead of writing over it.
//!
//! The file is moved (renamed) inside the settings folder to a name of its own, so nothing is
//! copied and nothing leaves the folder. The name is `settings.txt.unreadable-<UTC time>`, for
//! example `settings.txt.unreadable-20261211T101500Z`: no colon in it, so it is a legal name on
//! Windows too, and the names sort by time.

use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use super::file::{retry_while_held_open, Fs};
use super::folder::FILE_NAME;

/// What follows the file's name in the name of a backup.
pub(super) const BACKUP_INFIX: &str = ".unreadable-";

/// The name of the backup made at `secs` seconds after the Unix epoch.
pub(super) fn backup_name(secs: u64) -> String {
    format!("{FILE_NAME}{BACKUP_INFIX}{}", utc_stamp(secs))
}

/// Seconds since the Unix epoch of `time` (0 for a clock before it).
pub(super) fn epoch_secs(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `20261211T101500Z` for the given seconds since the Unix epoch (UTC, proleptic Gregorian).
pub(super) fn utc_stamp(secs: u64) -> String {
    let days = i64::try_from(secs / 86_400).unwrap_or(i64::MAX / 2);
    let rest = secs % 86_400;
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// How many backups are kept: the newest ones. Making one more removes the oldest.
pub(super) const MAX_BACKUPS: usize = 5;

/// How many names are tried for one second before giving up (`-2` to this number).
const MAX_SAME_SECOND: u32 = 99;

/// Moves the settings file in `folder` aside and returns the name it was given.
///
/// The name is taken from `now`; if something (even a dangling link) is already there, `-2`, `-3`
/// and so on are tried, so an existing backup is never replaced. The rename is the move of the
/// file itself: a link is moved as a link and never followed. Afterwards the oldest backups
/// beyond [`MAX_BACKUPS`] are removed.
pub(super) fn keep_aside(fs: &dyn Fs, folder: &Path, now: SystemTime) -> io::Result<String> {
    let base = backup_name(epoch_secs(now));
    let source = folder.join(FILE_NAME);
    let mut name = base.clone();
    let mut number = 1;
    while fs.exists(&folder.join(&name))? {
        number += 1;
        if number > MAX_SAME_SECOND {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        name = format!("{base}-{number}");
    }
    retry_while_held_open(|| fs.rename(&source, &folder.join(&name)))?;
    prune(fs, folder, &name);
    Ok(name)
}

/// Whether `name` is one a call of [`keep_aside`] can make: `settings.txt.unreadable-` and a stamp
/// such as `20261211T101500Z`, then either nothing or `-2` to `-99` (no leading zero). Anything
/// else the person put there is theirs.
fn is_backup_name(name: &str) -> bool {
    let Some(rest) = name
        .strip_prefix(FILE_NAME)
        .and_then(|r| r.strip_prefix(BACKUP_INFIX))
    else {
        return false;
    };
    let (stamp, number) = rest
        .split_once('-')
        .map_or((rest, None), |(s, n)| (s, Some(n)));
    let stamp_ok = stamp.len() == 16
        && stamp.bytes().enumerate().all(|(at, byte)| match at {
            8 => byte == b'T',
            15 => byte == b'Z',
            _ => byte.is_ascii_digit(),
        });
    stamp_ok
        && number.is_none_or(|n| {
            !n.starts_with('0')
                && n.bytes().all(|b| b.is_ascii_digit())
                && n.parse::<u32>()
                    .is_ok_and(|n| (2..=MAX_SAME_SECOND).contains(&n))
        })
}

/// Removes the oldest plain-file backups beyond [`MAX_BACKUPS`], never `just_made`. A failure to
/// list or remove is ignored: the backup that matters was made.
fn prune(fs: &dyn Fs, folder: &Path, just_made: &str) {
    let Ok(entries) = fs.list(folder) else {
        return;
    };
    let mut ours: Vec<String> = entries
        .into_iter()
        .filter(|(name, plain)| *plain && is_backup_name(name))
        .map(|(name, _)| name)
        .collect();
    // The stamps are fixed-width UTC, so the order of the names is the order of time; `-2` comes
    // after the name it follows.
    ours.sort();
    let surplus = ours.len().saturating_sub(MAX_BACKUPS);
    for name in ours.iter().take(surplus).filter(|name| *name != just_made) {
        let _ = fs.remove_file(&folder.join(name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stamp_is_the_utc_time_without_colons() {
        assert_eq!(utc_stamp(0), "19700101T000000Z");
        assert_eq!(utc_stamp(951_782_399), "20000228T235959Z");
        assert_eq!(utc_stamp(951_782_400), "20000229T000000Z", "a leap day");
        assert_eq!(utc_stamp(951_782_400 + 86_400), "20000301T000000Z");
        assert_eq!(utc_stamp(1_700_000_000), "20231114T221320Z");
        assert_eq!(utc_stamp(1_796_984_100), "20261211T101500Z");
        assert_eq!(utc_stamp(4_102_444_799), "20991231T235959Z");
        assert!(!utc_stamp(1_796_984_100).contains(':'));
    }

    #[test]
    fn only_names_of_ours_are_recognised() {
        for good in [
            "settings.txt.unreadable-20261211T101500Z",
            "settings.txt.unreadable-20261211T101500Z-2",
            "settings.txt.unreadable-20261211T101500Z-17",
            "settings.txt.unreadable-20261211T101500Z-99",
        ] {
            assert!(is_backup_name(good), "{good}");
        }
        for other in [
            "settings.txt",
            "settings.txt.bak",
            "settings.txt.unreadable-notes",
            "settings.txt.unreadable-20261211T101500",
            "settings.txt.unreadable-20261211T101500Z-",
            "settings.txt.unreadable-20261211T101500Z-x",
            // A suffix that `keep_aside` never makes.
            "settings.txt.unreadable-20261211T101500Z-0",
            "settings.txt.unreadable-20261211T101500Z-1",
            "settings.txt.unreadable-20261211T101500Z-007",
            "settings.txt.unreadable-20261211T101500Z-02",
            "settings.txt.unreadable-20261211T101500Z-100",
            "settings.txt.unreadable-20261211T101500Z-2-3",
            "settings.txt.unreadable-20261211T101500Z.txt",
            "xsettings.txt.unreadable-20261211T101500Z",
            "settings.txt.12-3.tmp",
        ] {
            assert!(!is_backup_name(other), "{other}");
        }
    }

    #[test]
    fn the_name_starts_with_the_file_name_so_it_sorts_by_time() {
        assert_eq!(
            backup_name(1_796_984_100),
            "settings.txt.unreadable-20261211T101500Z"
        );
        assert!(backup_name(1_000_000_000) < backup_name(1_796_984_100));
    }
}
