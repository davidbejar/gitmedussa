//! The left panel view. Stub.

use super::backend::{PanelBackend, RealBackend};
use super::input::FilterInput;
use gitmedussa_core::panel::{PanelCounts, PanelEntry, PanelRow, TrackingPolicy};
use gitmedussa_core::{GitRef, ObjectId};
use gpui::{div, AppContext as _, Context, Entity, EventEmitter, IntoElement, Render, Window};
use std::path::PathBuf;
use std::sync::Arc;

/// What the panel tells its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelEvent {
    /// The user clicked a branch, tag, stash or detached HEAD: show this commit.
    Jump(ObjectId),
    /// Escape was pressed in the empty filter box: give the keyboard back to the graph.
    ReleaseFocus,
}

/// The view.
pub struct PanelView {
    input: Entity<FilterInput>,
}

impl EventEmitter<PanelEvent> for PanelView {}

impl PanelView {
    /// A panel with no repository and the real Git.
    pub fn new(cx: &mut Context<Self>) -> PanelView {
        let _ = Arc::new(RealBackend::default());
        PanelView {
            input: cx.new(FilterInput::new),
        }
    }

    /// Replaces the Git work (tests).
    pub fn set_backend(&mut self, _backend: Arc<dyn PanelBackend>) {}

    /// Switches repository.
    pub fn set_repository(&mut self, _folder: Option<PathBuf>, _cx: &mut Context<Self>) {}

    /// The entry point for new refs.
    pub fn set_refs(&mut self, _refs: &[GitRef], _cx: &mut Context<Self>) {}

    /// Sets the stashes.
    pub fn set_stashes(&mut self, _stashes: Vec<PanelEntry>, _cx: &mut Context<Self>) {}

    /// The commit highlighted as selected in the graph.
    pub fn set_selected_commit(&mut self, _id: Option<ObjectId>, _cx: &mut Context<Self>) {}

    /// The rows as drawn.
    pub fn rows(&self) -> &[PanelRow] {
        &[]
    }

    /// The totals of the four sections.
    pub fn counts(&self) -> PanelCounts {
        PanelCounts::default()
    }

    /// The filter text.
    pub fn filter_text(&self) -> &str {
        ""
    }

    /// The filter box.
    pub fn input(&self) -> Entity<FilterInput> {
        self.input.clone()
    }

    /// The ahead and behind steps started so far: the policy, and whether the panel had been
    /// drawn with the refs when it started.
    pub fn tracking_log(&self) -> &[(TrackingPolicy, bool)] {
        &[]
    }
}

impl Render for PanelView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
