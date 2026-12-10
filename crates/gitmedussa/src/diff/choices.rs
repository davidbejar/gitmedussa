//! The choices a reader makes about how a diff looks, remembered until the program quits.

use std::cell::Cell;
use std::rc::Rc;

/// How a file's diff is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffMode {
    /// One column: removed lines, then added lines.
    Unified,
    /// Old and new side by side.
    Split,
    /// Changed lines merged into one row with the changes marked inside it (needs word-level
    /// changes).
    Inline,
}

/// The view choices of the diff: they outlive one diff view and one repository (they belong to the
/// window), and a new diff view starts from them. The window saves them in the settings file (see
/// `crate::session`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffChoices {
    /// The layout.
    pub mode: DiffMode,
    /// Whether changes inside a line are marked (the mockup's default is on).
    pub word_diff: bool,
    /// Whether whitespace is ignored when comparing lines.
    pub ignore_whitespace: bool,
    /// Whether the whole file is shown instead of the changed hunks.
    pub whole_file: bool,
}

impl Default for DiffChoices {
    fn default() -> Self {
        DiffChoices {
            mode: DiffMode::Unified,
            word_diff: true,
            ignore_whitespace: false,
            whole_file: false,
        }
    }
}

/// The window's one copy of the [`DiffChoices`]: every diff view holds a handle to it, writes a
/// choice into it when the user makes one, and starts from it when it is made. Cloning gives
/// another handle to the same choices.
#[derive(Clone, Debug, Default)]
pub struct SharedChoices(Rc<Cell<DiffChoices>>);

impl SharedChoices {
    /// A new set of choices, with the defaults.
    pub fn new() -> SharedChoices {
        SharedChoices::default()
    }

    /// The choices now.
    pub fn get(&self) -> DiffChoices {
        self.0.get()
    }

    /// Replaces the choices.
    pub fn set(&self, choices: DiffChoices) {
        self.0.set(choices);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_unified_with_word_marks_on() {
        let choices = DiffChoices::default();
        assert_eq!(choices.mode, DiffMode::Unified);
        assert!(choices.word_diff);
        assert!(!choices.ignore_whitespace);
        assert!(!choices.whole_file);
    }

    #[test]
    fn every_handle_sees_what_another_handle_sets() {
        let one = SharedChoices::new();
        let two = one.clone();
        two.set(DiffChoices {
            mode: DiffMode::Split,
            ..DiffChoices::default()
        });
        assert_eq!(one.get().mode, DiffMode::Split);
    }
}
