//! The finder: a fuzzy search box over a list of entries (repositories, refs, files, commands),
//! drawn over the window on the overlay layer. See [`FinderView`] and [`FinderSource`].

pub(crate) mod commands;
mod draw;
mod home;
pub mod model;
mod real;
pub mod source;
mod sources;
mod view;

pub use real::RealSource;
pub use source::{platform_keys, Entry, EntryIcon, EntryId, FinderMode, FinderSource, Group};
pub(crate) use view::panel_shadows;
pub use view::{
    bind_finder_keys, FinderEvent, FinderView, OpenFinder, OpenFinderCommands, PANEL_TOP,
};
