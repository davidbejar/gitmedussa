//! What the places that offer hiding and soloing a branch tell the window: the left panel's eye,
//! the graph's labels, the details panel's chips and the right-click menu all send a
//! [`BranchCommand`], and a right-click asks for the menu with [`BranchMenuRequested`]. The window
//! applies a command to the graph of the page ([`crate::graph::GraphView::hide`] and the rest).

use crate::graph::GraphView;
use crate::overlay::menu::MenuItem;
use crate::shell::left_panel::icons::Icon;
use gitmedussa_core::GitRef;
use gpui::{App, Entity, Pixels, Point};

/// A change of which branches the graph shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BranchCommand {
    /// Hide the branch.
    Hide(GitRef),
    /// Show the branch again.
    Show(GitRef),
    /// Hide these branches at once (a whole remote).
    HideAll(Vec<GitRef>),
    /// Show these branches again at once (a whole remote).
    ShowAllOf(Vec<GitRef>),
    /// Show only this branch.
    Solo(GitRef),
    /// Show every branch.
    ShowAll,
}

/// A right-click on a branch asked for the menu of Hide, Solo and Show all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchMenuRequested {
    /// Where the click was, in window coordinates.
    pub position: Point<Pixels>,
    /// The branch it was on.
    pub branch: GitRef,
}

/// Applies `command` to `graph`.
pub(crate) fn apply(graph: &Entity<GraphView>, command: &BranchCommand, cx: &mut App) {
    graph.update(cx, |graph, cx| {
        match command {
            BranchCommand::Hide(branch) => graph.hide(branch, cx),
            BranchCommand::Show(branch) => graph.unhide(branch, cx),
            BranchCommand::HideAll(branches) => graph.hide_all(branches, cx),
            BranchCommand::ShowAllOf(branches) => graph.unhide_all(branches, cx),
            BranchCommand::Solo(branch) => graph.solo(branch, cx),
            BranchCommand::ShowAll => graph.show_all(cx),
        };
    });
}

/// What the panel and the status bar say while `count` branches are hidden: "1 branch hidden",
/// "3 branches hidden"; `None` while none is.
pub fn hidden_text(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some("1 branch hidden".to_string()),
        n => Some(format!("{n} branches hidden")),
    }
}

/// The items of the right-click menu on a branch: "Hide" ("Show" when `hidden`), "Solo" and
/// "Show all", each with its icon. "Show all" works only while something (`any_hidden`) is.
pub fn menu_items(hidden: bool, any_hidden: bool) -> Vec<MenuItem> {
    let (hide_or_show, icon) = if hidden {
        ("Show", Icon::Eye)
    } else {
        ("Hide", Icon::EyeClosed)
    };
    vec![
        MenuItem::new(hide_or_show).icon(icon),
        MenuItem::new("Solo").icon(Icon::Solo),
        MenuItem::new("Show all")
            .icon(Icon::Eye)
            .separated()
            .enabled(any_hidden),
    ]
}

/// What choosing item `index` of [`menu_items`] does to `branch`.
pub fn menu_command(index: usize, branch: &GitRef, hidden: bool) -> Option<BranchCommand> {
    match index {
        0 if hidden => Some(BranchCommand::Show(branch.clone())),
        0 => Some(BranchCommand::Hide(branch.clone())),
        1 => Some(BranchCommand::Solo(branch.clone())),
        2 => Some(BranchCommand::ShowAll),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::{ObjectId, RefKind};

    fn branch() -> GitRef {
        GitRef {
            kind: RefKind::LocalBranch,
            name: "feature/a".into(),
            target: ObjectId::from_bytes([1; 20]),
            is_checked_out: false,
        }
    }

    #[test]
    fn the_menu_offers_hide_solo_and_show_all_each_with_its_icon() {
        let items = menu_items(false, true);
        let words: Vec<_> = items.iter().map(|i| i.label.to_string()).collect();
        assert_eq!(words, ["Hide", "Solo", "Show all"]);
        let icons: Vec<_> = items.iter().map(|i| i.icon).collect();
        assert_eq!(
            icons,
            [Some(Icon::EyeClosed), Some(Icon::Solo), Some(Icon::Eye)]
        );
        assert!(items.iter().all(|i| i.enabled));
        assert!(items[2].separated, "Show all is set apart");
    }

    #[test]
    fn a_hidden_branch_offers_show_and_show_all_is_off_while_nothing_is_hidden() {
        let items = menu_items(true, true);
        assert_eq!(items[0].label.as_ref(), "Show");
        assert_eq!(items[0].icon, Some(Icon::Eye));
        let none = menu_items(false, false);
        assert!(none[0].enabled && none[1].enabled && !none[2].enabled);
    }

    #[test]
    fn the_hidden_count_is_said_in_the_singular_for_one() {
        assert_eq!(hidden_text(0), None);
        assert_eq!(hidden_text(1).as_deref(), Some("1 branch hidden"));
        assert_eq!(hidden_text(2).as_deref(), Some("2 branches hidden"));
        assert_eq!(hidden_text(120).as_deref(), Some("120 branches hidden"));
    }

    #[test]
    fn each_item_makes_its_command() {
        let b = branch();
        assert_eq!(
            menu_command(0, &b, false),
            Some(BranchCommand::Hide(b.clone()))
        );
        assert_eq!(
            menu_command(0, &b, true),
            Some(BranchCommand::Show(b.clone()))
        );
        assert_eq!(
            menu_command(1, &b, false),
            Some(BranchCommand::Solo(b.clone()))
        );
        assert_eq!(menu_command(2, &b, true), Some(BranchCommand::ShowAll));
        assert_eq!(menu_command(3, &b, true), None);
    }
}
