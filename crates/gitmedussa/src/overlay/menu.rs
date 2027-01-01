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
    /// The items of this item's submenu. Empty: the item has none, and choosing it chooses it.
    /// Not empty: the item opens its submenu instead of being chosen. A submenu has one level:
    /// the children's own children are not shown.
    pub children: Vec<MenuItem>,
    /// True: the line is a note, plain muted text and not an item. It keeps its index, and the
    /// keys and the pointer never reach it.
    pub note: bool,
}

impl MenuItem {
    /// An item that can be chosen.
    pub fn new(label: impl Into<SharedString>) -> MenuItem {
        MenuItem {
            label: label.into(),
            enabled: true,
            separated: false,
            icon: None,
            children: Vec::new(),
            note: false,
        }
    }

    /// A note: a line of plain muted text that is not an item (see [`MenuItem::note`]).
    pub fn note(text: impl Into<SharedString>) -> MenuItem {
        MenuItem {
            note: true,
            ..MenuItem::new(text).enabled(false)
        }
    }

    /// The same item, with `children` as its submenu.
    pub fn submenu(mut self, children: Vec<MenuItem>) -> MenuItem {
        self.children = children;
        self
    }

    /// True when the item has a submenu.
    pub fn has_submenu(&self) -> bool {
        !self.children.is_empty()
    }

    /// True when the item can show its submenu: it has one and is enabled.
    fn opens(&self) -> bool {
        self.enabled && self.has_submenu()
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

/// The items of a menu, the highlighted one, and the submenu that is shown, if any.
///
/// At most one submenu is shown at a time. The keys act on one level: the top level, or the
/// shown submenu once the keys or the pointer went into it ([`MenuState::in_submenu`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuState {
    items: Vec<MenuItem>,
    highlighted: Option<usize>,
    /// The item whose submenu is shown.
    shown: Option<usize>,
    /// The highlighted item of the shown submenu.
    child_highlighted: Option<usize>,
    /// True: the keys act in the shown submenu.
    in_submenu: bool,
}

impl MenuState {
    /// A menu with nothing highlighted.
    pub fn new(items: Vec<MenuItem>) -> MenuState {
        MenuState {
            items,
            highlighted: None,
            shown: None,
            child_highlighted: None,
            in_submenu: false,
        }
    }

    /// The item whose submenu is shown, if any.
    pub fn submenu(&self) -> Option<usize> {
        self.shown
    }

    /// The items of the shown submenu; empty when none is shown.
    pub fn children(&self) -> &[MenuItem] {
        self.shown
            .map_or(&[][..], |item| self.items[item].children.as_slice())
    }

    /// The highlighted item of the shown submenu, if any.
    pub fn child_highlighted(&self) -> Option<usize> {
        self.child_highlighted
    }

    /// True when the keys act in the shown submenu.
    pub fn in_submenu(&self) -> bool {
        self.in_submenu
    }

    /// The pointer rested on item `item` (`Some`) or on a line without a submenu (`None`):
    /// shows that item's submenu, highlighted, or closes the shown one. An item without a
    /// submenu, or a disabled one, closes it too. True when something changed.
    pub fn show_submenu(&mut self, item: Option<usize>) -> bool {
        let item = item.filter(|&index| self.items.get(index).is_some_and(MenuItem::opens));
        if item == self.shown {
            return false;
        }
        self.close_submenu();
        if let Some(index) = item {
            self.highlighted = Some(index);
            self.shown = Some(index);
        }
        true
    }

    /// Hides the shown submenu, if any, and gives the keys back to the top level.
    fn close_submenu(&mut self) {
        self.shown = None;
        self.child_highlighted = None;
        self.in_submenu = false;
    }

    /// Right arrow, or Enter on an item with a submenu: shows the highlighted item's submenu and
    /// takes the keys into it, on its first enabled item. True when something changed.
    pub fn enter_submenu(&mut self) -> bool {
        let Some(index) = self.highlighted else {
            return false;
        };
        if self.in_submenu || !self.items[index].opens() {
            return false;
        }
        self.shown = Some(index);
        self.in_submenu = true;
        self.child_highlighted = step(self.children(), None, true);
        true
    }

    /// Left arrow, or Escape while a submenu is shown: closes it and gives the keys back to the
    /// top level, where its item stays highlighted. True when a submenu was shown.
    pub fn leave_submenu(&mut self) -> bool {
        if self.shown.is_none() {
            return false;
        }
        self.close_submenu();
        true
    }

    /// The pointer is on item `child` of the shown submenu: highlights it when it is enabled, and
    /// the keys go into the submenu. True when something changed.
    pub fn highlight_child(&mut self, child: usize) -> bool {
        if !self.children().get(child).is_some_and(|item| item.enabled)
            || (self.in_submenu && self.child_highlighted == Some(child))
        {
            return false;
        }
        self.highlighted = self.shown;
        self.child_highlighted = Some(child);
        self.in_submenu = true;
        true
    }

    /// Takes the highlight off item `child` of the shown submenu. True when it changed.
    pub fn unhighlight_child(&mut self, child: usize) -> bool {
        if self.child_highlighted != Some(child) {
            return false;
        }
        self.child_highlighted = None;
        true
    }

    /// The submenu item Enter would choose, as (item, child): the highlighted one, while the keys
    /// are in the submenu.
    pub fn chosen_child(&self) -> Option<(usize, usize)> {
        if !self.in_submenu {
            return None;
        }
        self.child_highlighted
            .and_then(|child| self.choose_child(child))
    }

    /// (item, `child`) when `child` of the shown submenu exists and is enabled: what a click on
    /// it chooses.
    pub fn choose_child(&self, child: usize) -> Option<(usize, usize)> {
        let item = self.shown?;
        self.children()
            .get(child)
            .is_some_and(|line| line.enabled)
            .then_some((item, child))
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
    /// The keys come back to the top level if they were in the submenu.
    pub fn highlight(&mut self, index: usize) -> bool {
        if !self.items.get(index).is_some_and(|item| item.enabled)
            || (self.highlighted == Some(index) && !self.in_submenu)
        {
            return false;
        }
        self.highlighted = Some(index);
        self.child_highlighted = None;
        self.in_submenu = false;
        true
    }

    /// Takes the highlight off `index` when it is the highlighted item. True when it changed.
    /// The item whose submenu is shown keeps it: the pointer leaves it on its way to the submenu.
    pub fn unhighlight(&mut self, index: usize) -> bool {
        if self.highlighted != Some(index) || self.shown == Some(index) {
            return false;
        }
        self.highlighted = None;
        true
    }

    /// Moves the highlight to the next enabled item, past the last to the first. With nothing
    /// highlighted it goes to the first enabled item. It moves in the submenu while the keys are
    /// in it; on the top level, a move away from the item whose submenu is shown closes it.
    pub fn next(&mut self) {
        self.walk(true);
    }

    /// Moves the highlight to the previous enabled item, past the first to the last. With nothing
    /// highlighted it goes to the last enabled item. The levels as for [`MenuState::next`].
    pub fn previous(&mut self) {
        self.walk(false);
    }

    /// One step of the keys on the level they act on.
    fn walk(&mut self, forward: bool) {
        if self.in_submenu {
            if let Some(at) = step(self.children(), self.child_highlighted, forward) {
                self.child_highlighted = Some(at);
            }
            return;
        }
        if let Some(at) = step(&self.items, self.highlighted, forward) {
            self.highlighted = Some(at);
            if self.shown != Some(at) {
                self.close_submenu();
            }
        }
    }

    /// The item Enter would choose: the highlighted one, unless it opens a submenu.
    pub fn chosen(&self) -> Option<usize> {
        self.highlighted.and_then(|index| self.choose(index))
    }

    /// `index` when that item exists, is enabled and has no submenu: the item a click on it
    /// chooses.
    pub fn choose(&self, index: usize) -> Option<usize> {
        self.items
            .get(index)
            .is_some_and(|item| item.enabled && !item.has_submenu())
            .then_some(index)
    }
}

/// Walks the ring of `items` one place at a time from `from`, forward or backward, to the first
/// enabled one. With nothing highlighted, forward starts before the first item and backward after
/// the last, so the walk ends on the first or the last enabled item. `None` when none is enabled.
fn step(items: &[MenuItem], from: Option<usize>, forward: bool) -> Option<usize> {
    let len = items.len();
    let mut at = match (from, forward) {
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
        if items[at].enabled {
            return Some(at);
        }
    }
    None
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

    fn with_submenus() -> MenuState {
        // 0: plain, 1: submenu (a, b disabled, c), 2: submenu (x), 3: plain disabled
        MenuState::new(vec![
            MenuItem::new("plain"),
            MenuItem::new("one").submenu(vec![
                MenuItem::new("a"),
                MenuItem::new("b").enabled(false),
                MenuItem::new("c"),
            ]),
            MenuItem::new("two").submenu(vec![MenuItem::new("x")]),
            MenuItem::new("off").enabled(false),
        ])
    }

    #[test]
    fn a_note_is_text_that_keeps_its_index_and_is_never_reached() {
        let note = MenuItem::note("No branch here");
        assert!(note.note);
        assert!(!note.enabled);
        assert_eq!(note.label.as_ref(), "No branch here");
        assert!(note.icon.is_none() && !note.has_submenu());
        let mut state = MenuState::new(vec![
            MenuItem::new("a"),
            MenuItem::note("note"),
            MenuItem::new("b"),
        ]);
        assert!(!state.highlight(1));
        state.next();
        state.next();
        assert_eq!(state.highlighted(), Some(2), "the note is walked over");
        assert_eq!(state.choose(1), None);
    }

    #[test]
    fn an_item_with_children_has_a_submenu_and_a_plain_one_has_none() {
        let parent = MenuItem::new("p").submenu(vec![MenuItem::new("c")]);
        assert!(parent.has_submenu());
        assert_eq!(parent.children.len(), 1);
        assert!(!MenuItem::new("plain").has_submenu());
        assert!(!MenuItem::new("empty").submenu(Vec::new()).has_submenu());
    }

    #[test]
    fn nothing_is_shown_to_begin_with() {
        let state = with_submenus();
        assert_eq!(state.submenu(), None);
        assert!(state.children().is_empty());
        assert_eq!(state.child_highlighted(), None);
        assert!(!state.in_submenu());
    }

    #[test]
    fn an_item_with_a_submenu_is_never_chosen() {
        let mut state = with_submenus();
        assert_eq!(state.choose(1), None, "a click opens it instead");
        state.highlight(1);
        assert_eq!(state.chosen(), None, "Enter opens it instead");
        assert_eq!(state.choose(0), Some(0));
    }

    #[test]
    fn right_shows_the_submenu_of_the_highlighted_item_and_takes_the_keys_in() {
        let mut state = with_submenus();
        assert!(!state.enter_submenu(), "nothing highlighted");
        state.highlight(0);
        assert!(!state.enter_submenu(), "item 0 has no submenu");
        assert_eq!(state.submenu(), None);
        state.highlight(1);
        assert!(state.enter_submenu());
        assert_eq!(state.submenu(), Some(1));
        assert_eq!(state.children().len(), 3);
        assert!(state.in_submenu());
        assert_eq!(state.child_highlighted(), Some(0), "its first enabled item");
        assert_eq!(state.highlighted(), Some(1), "the parent stays highlighted");
        assert!(!state.enter_submenu(), "already in");
    }

    #[test]
    fn in_the_submenu_up_and_down_stay_in_it_and_skip_disabled_items() {
        let mut state = with_submenus();
        state.highlight(1);
        state.enter_submenu();
        state.next();
        assert_eq!(state.child_highlighted(), Some(2), "b is disabled");
        state.next();
        assert_eq!(
            state.child_highlighted(),
            Some(0),
            "wraps inside the submenu"
        );
        state.previous();
        assert_eq!(state.child_highlighted(), Some(2));
        assert_eq!(state.highlighted(), Some(1), "the top level did not move");
        assert_eq!(state.submenu(), Some(1));
    }

    #[test]
    fn left_closes_the_submenu_and_gives_the_keys_back_to_its_parent() {
        let mut state = with_submenus();
        assert!(!state.leave_submenu(), "nothing shown");
        state.highlight(1);
        state.enter_submenu();
        state.next();
        assert!(state.leave_submenu());
        assert_eq!(state.submenu(), None);
        assert!(!state.in_submenu());
        assert_eq!(state.child_highlighted(), None);
        assert_eq!(state.highlighted(), Some(1));
        state.next();
        assert_eq!(
            state.highlighted(),
            Some(2),
            "the keys walk the top level again"
        );
    }

    #[test]
    fn enter_in_the_submenu_chooses_the_highlighted_child_and_a_click_an_enabled_one() {
        let mut state = with_submenus();
        assert_eq!(state.chosen_child(), None);
        state.highlight(1);
        state.enter_submenu();
        assert_eq!(state.chosen_child(), Some((1, 0)));
        assert_eq!(state.choose_child(2), Some((1, 2)));
        assert_eq!(state.choose_child(1), None, "b is disabled");
        assert_eq!(state.choose_child(3), None, "no such child");
        assert_eq!(state.chosen(), None, "Enter does not choose the parent");
    }

    #[test]
    fn the_pointer_shows_one_submenu_at_a_time_and_a_plain_line_closes_it() {
        let mut state = with_submenus();
        assert!(state.show_submenu(Some(1)));
        assert_eq!(state.submenu(), Some(1));
        assert_eq!(state.highlighted(), Some(1));
        assert!(!state.in_submenu(), "the keys stay on the top level");
        assert!(!state.show_submenu(Some(1)), "no change the second time");
        assert!(state.show_submenu(Some(2)));
        assert_eq!(state.submenu(), Some(2), "the other one is closed");
        assert_eq!(state.children().len(), 1);
        assert!(
            state.show_submenu(Some(0)),
            "item 0 has no submenu: closes it"
        );
        assert_eq!(state.submenu(), None);
        assert!(state.show_submenu(Some(2)));
        assert!(state.show_submenu(None));
        assert_eq!(state.submenu(), None);
        assert!(!state.show_submenu(None));
    }

    #[test]
    fn a_disabled_item_never_shows_its_submenu() {
        let mut state = MenuState::new(vec![
            MenuItem::new("p")
                .submenu(vec![MenuItem::new("c")])
                .enabled(false),
        ]);
        assert!(!state.show_submenu(Some(0)));
        assert!(!state.highlight(0));
        assert!(!state.enter_submenu());
        assert_eq!(state.submenu(), None);
    }

    #[test]
    fn the_pointer_on_a_child_highlights_it_and_takes_the_keys_into_the_submenu() {
        let mut state = with_submenus();
        assert!(!state.highlight_child(0), "no submenu shown");
        state.show_submenu(Some(1));
        assert!(state.highlight_child(2));
        assert!(state.in_submenu());
        assert_eq!(state.child_highlighted(), Some(2));
        assert!(!state.highlight_child(2), "no change the second time");
        assert!(!state.highlight_child(1), "b is disabled");
        assert!(!state.unhighlight_child(0), "0 was not highlighted");
        assert!(state.unhighlight_child(2));
        assert_eq!(state.child_highlighted(), None);
        assert!(state.in_submenu(), "the keys stay in the submenu");
        state.next();
        assert_eq!(state.child_highlighted(), Some(0));
    }

    #[test]
    fn the_parent_of_the_shown_submenu_keeps_its_highlight_when_the_pointer_leaves_it() {
        let mut state = with_submenus();
        state.show_submenu(Some(1));
        assert!(
            !state.unhighlight(1),
            "the pointer is on its way to the submenu"
        );
        assert_eq!(state.highlighted(), Some(1));
    }

    #[test]
    fn the_pointer_back_on_the_top_level_takes_the_keys_out_of_the_submenu() {
        let mut state = with_submenus();
        state.highlight(1);
        state.enter_submenu();
        assert!(state.highlight(1), "the keys leave the submenu: a change");
        assert!(!state.in_submenu());
        assert_eq!(state.child_highlighted(), None);
        assert_eq!(
            state.submenu(),
            Some(1),
            "the submenu stays until the pointer rests"
        );
    }

    #[test]
    fn the_keys_on_the_top_level_close_a_submenu_the_pointer_opened() {
        let mut state = with_submenus();
        state.show_submenu(Some(1));
        state.next();
        assert_eq!(state.highlighted(), Some(2));
        assert_eq!(state.submenu(), None, "a submenu opens with Right only");
        state.show_submenu(Some(2));
        state.previous();
        assert_eq!(state.submenu(), None);
    }

    #[test]
    fn right_on_a_shown_submenu_takes_the_keys_in() {
        let mut state = with_submenus();
        state.show_submenu(Some(2));
        assert!(state.enter_submenu());
        assert!(state.in_submenu());
        assert_eq!(state.child_highlighted(), Some(0));
    }
}
