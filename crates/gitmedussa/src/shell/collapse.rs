//! Whether the right panel is open or collapsed to the thin strip at the right edge of the window
//! (decided 2026-12-10). Plain data: the window keeps one and asks it, nothing here draws.
//!
//! The automatic rule: the panel is open while a commit, a stash or the uncommitted-changes row is
//! selected, and collapsed while nothing is. The user may open it (a click on the strip) or close
//! it (the arrow in its header) by hand; that choice holds until the next change of selection, and
//! then the automatic rule applies again.

/// What the user chose by hand, until the next change of selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Manual {
    /// No choice: the automatic rule applies.
    #[default]
    Automatic,
    /// Opened by hand (a click on the strip).
    Open,
    /// Closed by hand (the arrow in the panel's header).
    Closed,
}

/// The state of the right panel. The default is the state at start: nothing selected, no choice,
/// so the panel is collapsed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Collapse {
    /// Something is selected in the graph.
    selected: bool,
    manual: Manual,
}

impl Collapse {
    /// Whether the panel is open.
    pub fn is_open(self) -> bool {
        match self.manual {
            Manual::Automatic => self.selected,
            Manual::Open => true,
            Manual::Closed => false,
        }
    }

    /// What the user chose by hand, if anything (read by the tests).
    #[cfg(test)]
    pub fn manual(self) -> Manual {
        self.manual
    }

    /// The selection changed; `selected` says whether something is selected now. The choice made
    /// by hand ends. True when the panel opened or closed.
    pub fn selection_changed(&mut self, selected: bool) -> bool {
        let was = self.is_open();
        self.selected = selected;
        self.manual = Manual::Automatic;
        was != self.is_open()
    }

    /// The user opens (`true`) or closes the panel by hand. True when the panel opened or closed.
    pub fn choose(&mut self, open: bool) -> bool {
        let was = self.is_open();
        self.manual = if open { Manual::Open } else { Manual::Closed };
        was != self.is_open()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(steps: &[Step]) -> Collapse {
        let mut state = Collapse::default();
        for step in steps {
            match *step {
                Step::Select(selected) => {
                    state.selection_changed(selected);
                }
                Step::Choose(open) => {
                    state.choose(open);
                }
            }
        }
        state
    }

    #[derive(Clone, Copy)]
    enum Step {
        Select(bool),
        Choose(bool),
    }
    use Step::{Choose, Select};

    #[test]
    fn it_starts_collapsed_with_no_choice() {
        let state = Collapse::default();
        assert!(!state.is_open());
        assert_eq!(state.manual(), Manual::Automatic);
    }

    #[test]
    fn a_selection_opens_it_and_no_selection_collapses_it() {
        assert!(after(&[Select(true)]).is_open());
        assert!(!after(&[Select(true), Select(false)]).is_open());
        assert!(after(&[Select(false), Select(true)]).is_open());
    }

    #[test]
    fn opening_by_hand_holds_with_nothing_selected() {
        let state = after(&[Choose(true)]);
        assert!(state.is_open());
        assert_eq!(state.manual(), Manual::Open);
    }

    #[test]
    fn closing_by_hand_holds_with_something_selected() {
        let state = after(&[Select(true), Choose(false)]);
        assert!(!state.is_open());
        assert_eq!(state.manual(), Manual::Closed);
    }

    #[test]
    fn any_change_of_selection_ends_the_choice_made_by_hand() {
        // Closed by hand, then another row: open again.
        let state = after(&[Select(true), Choose(false), Select(true)]);
        assert!(state.is_open());
        assert_eq!(state.manual(), Manual::Automatic);
        // Opened by hand, then a selection that ends: collapsed.
        let state = after(&[Choose(true), Select(true), Select(false)]);
        assert!(!state.is_open());
        assert_eq!(state.manual(), Manual::Automatic);
        // Opened by hand with nothing selected, and the selection is cleared again (a repository
        // closes): the rule applies, collapsed.
        let state = after(&[Choose(true), Select(false)]);
        assert!(!state.is_open());
        assert_eq!(state.manual(), Manual::Automatic);
    }

    #[test]
    fn each_step_says_whether_the_panel_opened_or_closed() {
        let mut state = Collapse::default();
        assert!(state.selection_changed(true), "opens");
        assert!(!state.selection_changed(true), "another row: still open");
        assert!(state.choose(false), "closed by hand");
        assert!(!state.choose(false), "already closed");
        assert!(state.choose(true), "opened by hand");
        assert!(
            state.selection_changed(false),
            "nothing selected: collapses"
        );
        assert!(!state.selection_changed(false));
    }
}
