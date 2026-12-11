//! The state of a pop-up menu: its items, which of them can be chosen, and which one the keys or
//! the pointer have reached. Plain data and pure functions, so that it is tested without a window.
//! [`super::menu_view`] draws it.

use gpui::SharedString;

/// One line of a menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuItem {
    /// What the line says.
    pub label: SharedString,
    /// False: the line is drawn dim and cannot be chosen or highlighted.
    pub enabled: bool,
}

impl MenuItem {
    /// An item that can be chosen.
    pub fn new(label: impl Into<SharedString>) -> MenuItem {
        MenuItem {
            label: label.into(),
            enabled: true,
        }
    }

    /// The same item, with `enabled` as given.
    pub fn enabled(mut self, enabled: bool) -> MenuItem {
        self.enabled = enabled;
        self
    }
}

/// The items of a menu and the highlighted one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuState {
    items: Vec<MenuItem>,
    highlighted: Option<usize>,
}

impl MenuState {
    /// A menu with nothing highlighted.
    pub fn new(items: Vec<MenuItem>) -> MenuState {
        MenuState {
            items,
            highlighted: None,
        }
    }

    /// The items, in order.
    pub fn items(&self) -> &[MenuItem] {
        &self.items
    }

    /// The highlighted item, if any.
    pub fn highlighted(&self) -> Option<usize> {
        self.highlighted
    }

    /// Highlights `index` when that item exists and is enabled. True when the highlight changed.
    pub fn highlight(&mut self, _index: usize) -> bool {
        false
    }

    /// Takes the highlight off `index` when it is the highlighted item. True when it changed.
    pub fn unhighlight(&mut self, _index: usize) -> bool {
        false
    }

    /// Moves the highlight to the next enabled item, past the last to the first. With nothing
    /// highlighted it goes to the first enabled item.
    pub fn next(&mut self) {}

    /// Moves the highlight to the previous enabled item, past the first to the last. With nothing
    /// highlighted it goes to the last enabled item.
    pub fn previous(&mut self) {}

    /// The item Enter would choose: the highlighted one.
    pub fn chosen(&self) -> Option<usize> {
        None
    }

    /// `index` when that item exists and is enabled: the item a click on it chooses.
    pub fn choose(&self, _index: usize) -> Option<usize> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(enabled: &[bool]) -> MenuState {
        MenuState::new(
            enabled
                .iter()
                .enumerate()
                .map(|(i, on)| MenuItem::new(format!("item {i}")).enabled(*on))
                .collect(),
        )
    }

    #[test]
    fn nothing_is_highlighted_to_begin_with() {
        let state = menu(&[true, true]);
        assert_eq!(state.highlighted(), None);
        assert_eq!(state.chosen(), None);
    }

    #[test]
    fn down_from_nothing_goes_to_the_first_enabled_item_and_up_to_the_last() {
        let mut down = menu(&[false, true, true]);
        down.next();
        assert_eq!(down.highlighted(), Some(1));
        let mut up = menu(&[true, true, false]);
        up.previous();
        assert_eq!(up.highlighted(), Some(1));
    }

    #[test]
    fn the_keys_skip_disabled_items_and_wrap_round() {
        let mut state = menu(&[true, false, true]);
        state.next();
        state.next();
        assert_eq!(state.highlighted(), Some(2), "item 1 is skipped");
        state.next();
        assert_eq!(state.highlighted(), Some(0), "past the last, the first");
        state.previous();
        assert_eq!(state.highlighted(), Some(2), "before the first, the last");
        state.previous();
        assert_eq!(state.highlighted(), Some(0), "item 1 is skipped going up");
    }

    #[test]
    fn a_menu_with_nothing_enabled_never_highlights() {
        let mut state = menu(&[false, false]);
        state.next();
        state.previous();
        assert_eq!(state.highlighted(), None);
        assert_eq!(MenuState::new(Vec::new()).chosen(), None);
        let mut empty = MenuState::new(Vec::new());
        empty.next();
        assert_eq!(empty.highlighted(), None);
    }

    #[test]
    fn the_pointer_highlights_enabled_items_only() {
        let mut state = menu(&[true, false]);
        assert!(state.highlight(0));
        assert!(!state.highlight(0), "no change the second time");
        assert!(!state.highlight(1), "a disabled item is not highlighted");
        assert!(!state.highlight(9), "no such item");
        assert_eq!(state.highlighted(), Some(0));
        assert!(!state.unhighlight(1), "item 1 was not the highlighted one");
        assert!(state.unhighlight(0));
        assert_eq!(state.highlighted(), None);
    }

    #[test]
    fn enter_chooses_the_highlighted_item_and_a_click_an_enabled_one() {
        let mut state = menu(&[true, false, true]);
        state.next();
        assert_eq!(state.chosen(), Some(0));
        assert_eq!(state.choose(2), Some(2));
        assert_eq!(state.choose(1), None, "a disabled item cannot be chosen");
        assert_eq!(state.choose(3), None);
    }
}
