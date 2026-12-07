//! Which watched folders to read after a wait (Windows). `WaitForMultipleObjects` reports only
//! the lowest signalled handle, so a folder that never stops changing would always be reported
//! first and starve the folders after it until their buffers overflow. Platform-independent, so
//! it is tested everywhere.

/// The folders to read after a wait reported folder `woke` out of `count`: `woke` first, then
/// every other folder whose read has completed (`is_set`), in turn after `woke`.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn in_turn(
    woke: usize,
    count: usize,
    is_set: impl Fn(usize) -> bool,
) -> impl Iterator<Item = usize> {
    let after = woke.saturating_add(1)..count;
    let before = 0..woke.min(count);
    std::iter::once(woke)
        .filter(move |&i| i < count)
        .chain(after.chain(before).filter(move |&i| is_set(i)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_never_stops_changing_does_not_starve_the_others() {
        // The wait reports folder 0 every time; the others are done too.
        let order: Vec<usize> = in_turn(0, 3, |_| true).collect();
        assert_eq!(order, [0, 1, 2]);
    }

    #[test]
    fn only_folders_whose_read_completed_are_read_in_turn_after_the_reported_one() {
        let order: Vec<usize> = in_turn(1, 4, |i| i != 2).collect();
        assert_eq!(order, [1, 3, 0]);
    }

    #[test]
    fn a_reported_folder_out_of_range_is_skipped_and_the_others_are_read() {
        assert_eq!(in_turn(5, 2, |_| true).count(), 2);
    }
}
