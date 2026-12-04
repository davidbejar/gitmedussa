//! Events from the background loader to the view.

use crate::commit::RowIndex;
use crate::error::Error;
use crate::refs::GitRef;

/// One message from the loading thread to the interface. Plain owned data, `Send`.
///
/// Produced by the commit loader as it streams `git log`; consumed by the window's model, which
/// extends the layout and repaints. For one load the events come in order, and the last one is
/// either [`LoadEvent::Finished`] or [`LoadEvent::Failed`].
///
/// # Open question: how the view reads a commit
///
/// [`LoadEvent::CommitsAppended`] is a notification: it says which rows are now available, it
/// does not carry the commits (carrying them would force one `String` per field per commit, which
/// the compact store exists to avoid). How the view then reads the commit at row N (author,
/// subject, date) is the interface of the loader's store, which belongs to the loader package and
/// is not defined here. The packages that build the loader and the graph rows must agree on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadEvent {
    /// `count` commits were appended to the store, at rows `first_row..first_row + count`. Rows
    /// are numbered from the top of the display order, so `first_row` equals the number of rows
    /// announced so far.
    CommitsAppended {
        /// Row of the first appended commit.
        first_row: RowIndex,
        /// How many commits were appended (at least 1).
        count: u32,
    },
    /// The refs of the repository, all of them. A later `RefsKnown` replaces an earlier one.
    RefsKnown(Vec<GitRef>),
    /// The history is complete.
    Finished {
        /// The total number of commits (rows).
        total: u32,
    },
    /// Loading stopped. Rows announced before stay valid.
    Failed(Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_can_be_sent_to_another_thread() {
        fn assert_send<T: Send + 'static>() {}
        assert_send::<LoadEvent>();
    }

    #[test]
    fn events_pass_through_a_channel() {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            tx.send(LoadEvent::CommitsAppended {
                first_row: 0,
                count: 500,
            })
            .unwrap();
            tx.send(LoadEvent::Finished { total: 500 }).unwrap();
        });
        let events: Vec<_> = rx.iter().collect();
        assert_eq!(
            events,
            vec![
                LoadEvent::CommitsAppended {
                    first_row: 0,
                    count: 500
                },
                LoadEvent::Finished { total: 500 }
            ]
        );
    }
}
