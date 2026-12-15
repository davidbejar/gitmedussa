//! The state of a pop-up menu: its items, which of them can be chosen, and which one the keys or
//! the pointer have reached. Plain data and pure functions, so that it is tested without a window.
//! [`super::menu_view`] draws it.

use crate::shell::left_panel::icons::Icon;
use gpui::SharedString;

/// One line of a menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuItem {
    /// What the line says.
    pub label: SharedString,
    /// False: the line is drawn dim and cannot be chosen or highlighted.
    pub enabled: bool,
    /// True: a separator line is drawn above this item. A separator is not an item: it has no
    /// index, and the keys and the pointer never reach it.
    pub separated: bool,
    /// An icon drawn at the left of the text, when there is one.
    pub icon: Option<Icon>,
}

impl MenuItem {
    /// An item that can be chosen.
    pub fn new(label: impl Into<SharedString>) -> MenuItem {
        MenuItem {
            label: label.into(),
            enabled: true,
            separated: false,
            icon: None,
        }
    }

    /// The same item, with a separator line above it.
    pub fn separated(mut self) -> MenuItem {
        self.separated = true;
        self
    }

    /// The same item, with `icon` at the left of its text.
    pub fn icon(mut self, icon: Icon) -> MenuItem {
        self.icon = Some(icon);
        self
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
    pub fn highlight(&mut self, index: usize) -> bool {
        if !self.items.get(index).is_some_and(|item| item.enabled)
            || self.highlighted == Some(index)
        {
            return false;
        }
        self.highlighted = Some(index);
        true
    }

    /// Takes the highlight off `index` when it is the highlighted item. True when it changed.
    pub fn unhighlight(&mut self, index: usize) -> bool {
        if self.highlighted != Some(index) {
            return false;
        }
        self.highlighted = None;
        true
    }

    /// Moves the highlight to the next enabled item, past the last to the first. With nothing
    /// highlighted it goes to the first enabled item.
    pub fn next(&mut self) {
        self.step(true);
    }

    /// Moves the highlight to the previous enabled item, past the first to the last. With nothing
    /// highlighted it goes to the last enabled item.
    pub fn previous(&mut self) {
        self.step(false);
    }

    /// Walks the ring of items one place at a time, forward or backward, to the first enabled
    /// one. With nothing highlighted, forward starts before the first item and backward after the
    /// last, so the walk ends on the first or the last enabled item.
    fn step(&mut self, forward: bool) {
        let len = self.items.len();
        let mut at = match (self.highlighted, forward) {
            (Some(at), _) => at,
            (None, true) => len.saturating_sub(1),
            (None, false) => 0,
        };
        for _ in 0..len {
            at = if forward {
                (at + 1) % len
            } else {
                (at + len - 1) % len
            };
            if self.items[at].enabled {
                self.highlighted = Some(at);
                return;
            }
        }
    }

    /// The item Enter would choose: the highlighted one.
    pub fn chosen(&self) -> Option<usize> {
        self.highlighted
            .filter(|&index| self.items.get(index).is_some_and(|item| item.enabled))
    }

    /// `index` when that item exists and is enabled: the item a click on it chooses.
    pub fn choose(&self, index: usize) -> Option<usize> {
        self.items
            .get(index)
            .is_some_and(|item| item.enabled)
            .then_some(index)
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
    fn a_separator_is_a_flag_of_the_item_below_it_and_the_keys_walk_over_it() {
        let plain = MenuItem::new("a");
        assert!(!plain.separated);
        assert!(plain.clone().separated().separated);
        let mut state = MenuState::new(vec![
            MenuItem::new("a"),
            MenuItem::new("b"),
            MenuItem::new("c").separated(),
        ]);
        assert_eq!(state.items().len(), 3, "the separator is not an item");
        state.next();
        state.next();
        state.next();
        assert_eq!(state.highlighted(), Some(2));
        state.previous();
        assert_eq!(state.highlighted(), Some(1));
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
    fn up_from_nothing_goes_to_the_last_item_of_a_two_item_menu() {
        let mut state = menu(&[true, true]);
        state.previous();
        assert_eq!(state.highlighted(), Some(1));
        let mut state = menu(&[true, true]);
        state.next();
        assert_eq!(state.highlighted(), Some(0));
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
