//! What the finder lists: [`Entry`] values handed over by a [`FinderSource`].
//!
//! The finder knows nothing about repositories. The window's source builds the entries once when
//! the finder opens, and maps the id of the entry that was run back to an action.
//!
//! ```ignore
//! struct Commands;
//!
//! impl FinderSource for Commands {
//!     fn entries(&self, mode: FinderMode, _: &MainView, _: &App) -> Vec<Entry> {
//!         vec![Entry::new("cmd:refresh", "Refresh", Group::new(1, "COMMANDS"))
//!             .description("Read the repository again")
//!             .icon(EntryIcon::new(Icon::Fetch, theme::body()))
//!             .keys(platform_keys(&["\u{2318}", "R"], &["Ctrl", "R"]))]
//!     }
//!
//!     fn run(
//!         &self,
//!         id: &EntryId,
//!         main: &mut MainView,
//!         window: &mut Window,
//!         cx: &mut Context<MainView>,
//!     ) {
//!         if id.as_str() == "cmd:refresh" { /* ... */ }
//!     }
//! }
//! ```

use crate::main_window::MainView;
use crate::shell::left_panel::icons::Icon;
use crate::theme;
use gitmedussa_core::fuzzy::MatchKind;
use gpui::{App, Context, Rgba, SharedString, Window};

/// What the finder is asked to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinderMode {
    /// Everything in one box (Cmd/Ctrl+P): repositories, refs, files and commands.
    Everything,
    /// Commands only (Cmd/Ctrl+Shift+P).
    Commands,
}

/// The name an owner gives an entry, and gets back when the entry is run. Any text; the owner
/// decides what it means (for example `"cmd:refresh"` or `"branch:feature/x"`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EntryId(SharedString);

impl EntryId {
    /// An id from any text.
    pub fn new(id: impl Into<SharedString>) -> Self {
        EntryId(id.into())
    }

    /// The text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<T: Into<SharedString>> From<T> for EntryId {
    fn from(id: T) -> Self {
        EntryId::new(id)
    }
}

/// A group of entries: its place in the list (a lower number comes first) and its title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Group {
    /// The place among the groups; also what groups are told apart by.
    pub number: u8,
    /// The title shown above the group's rows, in capitals as in the mockup (`BRANCHES`).
    pub title: &'static str,
}

impl Group {
    /// A group.
    pub const fn new(number: u8, title: &'static str) -> Self {
        Group { number, title }
    }

    /// Branches, remotes' branches, tags and the detached HEAD, first in the mockup.
    pub const BRANCHES: Group = Group::new(0, "BRANCHES");
    /// Stashes, right after the branches (0.6.1; the mockup had them under `BRANCHES`).
    pub const STASHES: Group = Group::new(1, "STASHES");
    /// Commands, after the stashes.
    pub const COMMANDS: Group = Group::new(2, "COMMANDS");
    /// Files, after the commands.
    pub const FILES: Group = Group::new(3, "FILES");
    /// Repositories (open tabs and recent ones), last in the mockup.
    pub const REPOSITORIES: Group = Group::new(4, "REPOSITORIES");
}

/// An icon in the little box at the start of a row, and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EntryIcon {
    /// Which glyph.
    pub icon: Icon,
    /// The colour of the stroke.
    pub color: Rgba,
}

impl EntryIcon {
    /// A glyph in a colour.
    pub fn new(icon: Icon, color: Rgba) -> Self {
        EntryIcon { icon, color }
    }

    /// A glyph in the soft grey of the mockup's commands (`#c3c8d1`).
    pub fn plain(icon: Icon) -> Self {
        EntryIcon::new(icon, theme::body())
    }
}

/// One line of the finder.
#[derive(Clone, Debug)]
pub struct Entry {
    /// What the owner gets back when the entry is run.
    pub id: EntryId,
    /// The text that is matched and shown, with the matched characters emphasised.
    pub label: SharedString,
    /// A second line in the smaller grey type, if any.
    pub description: Option<SharedString>,
    /// The group the entry is listed under.
    pub group: Group,
    /// How the label is matched (see `gitmedussa_core::fuzzy`).
    pub kind: MatchKind,
    /// The icon, if any.
    pub icon: Option<EntryIcon>,
    /// The key hints at the end of the row, one chip each (for example `["Ctrl", "Z"]`).
    pub keys: Vec<SharedString>,
    /// A disabled entry is greyed out, ranks below usable ones and cannot be run.
    pub enabled: bool,
    /// The thing the entry names is the one that is current (the checked-out branch, the tab
    /// that is open): the finder does not select it first.
    pub current: bool,
    /// The owner's order among equal matches, for example recency: lower comes first.
    pub order: u32,
}

impl Entry {
    /// An enabled entry matched as words, with no description, icon or keys.
    pub fn new(id: impl Into<EntryId>, label: impl Into<SharedString>, group: Group) -> Self {
        Entry {
            id: id.into(),
            label: label.into(),
            description: None,
            group,
            kind: MatchKind::Words,
            icon: None,
            keys: Vec::new(),
            enabled: true,
            current: false,
            order: 0,
        }
    }

    /// Sets the second line.
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }

    /// Sets how the label is matched.
    pub fn kind(mut self, kind: MatchKind) -> Self {
        self.kind = kind;
        self
    }

    /// Sets the icon.
    pub fn icon(mut self, icon: EntryIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets the key hints.
    pub fn keys<S: Into<SharedString>>(mut self, keys: impl IntoIterator<Item = S>) -> Self {
        self.keys = keys.into_iter().map(Into::into).collect();
        self
    }

    /// Greys the entry out: it cannot be run.
    pub fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }

    /// Marks the entry as the current one.
    pub fn current(mut self) -> Self {
        self.current = true;
        self
    }

    /// Sets the owner's order.
    pub fn order(mut self, order: u32) -> Self {
        self.order = order;
        self
    }
}

/// The key hints of the platform the program runs on: `mac` on macOS, `other` elsewhere.
pub fn platform_keys(mac: &[&'static str], other: &[&'static str]) -> Vec<SharedString> {
    let chosen = if cfg!(target_os = "macos") {
        mac
    } else {
        other
    };
    chosen
        .iter()
        .map(|key| SharedString::new_static(key))
        .collect()
}

/// What the window asks when the finder opens and tells when an entry was run.
pub trait FinderSource {
    /// The entries to show for `mode`. Asked once, when the finder opens; the list is kept while
    /// it is open. `main` is the window that opens the finder.
    fn entries(&self, mode: FinderMode, main: &MainView, cx: &App) -> Vec<Entry>;

    /// The entry `id` was run: the finder has closed and the keyboard is back where it was.
    fn run(
        &self,
        id: &EntryId,
        main: &mut MainView,
        window: &mut Window,
        cx: &mut Context<MainView>,
    );
}
