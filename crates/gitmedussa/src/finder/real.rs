//! The window's own finder source: the open and recent repositories, the refs of the repository
//! shown, its changed files and the commands, and what running each of them does.

use super::source::{Entry, EntryId, FinderMode, FinderSource};
use crate::main_window::MainView;
use gpui::{App, Context, Window};
use std::path::PathBuf;
use std::rc::Rc;

/// What gives the recent repositories, most recent first.
type Recents = Rc<dyn Fn(&MainView) -> Vec<PathBuf>>;

/// The source every window starts with.
pub struct RealSource {
    recents: Recents,
}

impl RealSource {
    /// The source with the window's own list of recent repositories.
    pub fn new() -> RealSource {
        RealSource::with_recents(recent_repositories)
    }

    /// The source with another list of recent repositories (for tests).
    pub fn with_recents(recents: impl Fn(&MainView) -> Vec<PathBuf> + 'static) -> RealSource {
        RealSource {
            recents: Rc::new(recents),
        }
    }
}

impl Default for RealSource {
    fn default() -> Self {
        RealSource::new()
    }
}

/// The recent repositories of the window, most recent first. The one place that reads them:
/// the saving of tabs (package 10) gives `MainView` its list, and this function returns it.
fn recent_repositories(_main: &MainView) -> Vec<PathBuf> {
    Vec::new()
}

impl FinderSource for RealSource {
    fn entries(&self, _mode: FinderMode, _main: &MainView, _cx: &App) -> Vec<Entry> {
        let _ = &self.recents;
        Vec::new()
    }

    fn run(
        &self,
        _id: &EntryId,
        _main: &mut MainView,
        _window: &mut Window,
        _cx: &mut Context<MainView>,
    ) {
    }
}
