//! What the places that offer hiding and soloing a branch tell the window: the left panel's eye,
//! the graph's labels, the details panel's chips and the right-click menu all send a
//! [`BranchCommand`], and a right-click asks for the menu with [`BranchMenuRequested`]. The window
//! applies a command to the graph of the page ([`crate::graph::GraphView::hide`] and the rest).

use crate::graph::GraphView;
use crate::graph::cut::cut_in_the_middle;
use crate::overlay::menu::MenuItem;
use crate::overlay::menu_view::MenuEvent;
use crate::shell::left_panel::icons::Icon;
use gitmedussa_core::{GitRef, RefKind};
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

/// A right-click on a commit row asked for the menu of Hide and Solo for the branches at that
/// commit (DES-0157).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowMenuRequested {
    /// Where the click was, in window coordinates.
    pub position: Point<Pixels>,
    /// The local and remote-tracking branches that point at the commit, in the order of the refs,
    /// each with whether it is hidden. Empty for a commit with no branch.
    pub branches: Vec<(GitRef, bool)>,
}

/// Up to this many branches, the row menu lists Hide and Solo of each branch flat; with more,
/// each branch is one line that opens a submenu with Hide and Solo.
pub const ROW_MENU_FLAT_MAX: usize = 4;

/// The longest branch name the row menu shows, in characters: a longer one is cut in the middle
/// (DES-0159's rule), so that its start and its ending stay readable and no line wraps.
pub const ROW_MENU_NAME_CHARS: usize = 40;

/// What each line of the row menu does, kept beside its items: see [`row_menu`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RowMenuCommands {
    /// By top-level item: what choosing it does (`None` for a line that does nothing).
    top: Vec<Option<BranchCommand>>,
    /// By top-level item: what choosing each line of its submenu does (empty without one).
    sub: Vec<Vec<BranchCommand>>,
}

impl RowMenuCommands {
    /// What `event` of the row menu does.
    pub fn command(&self, event: MenuEvent) -> Option<BranchCommand> {
        match event {
            MenuEvent::Chosen(index) => self.top.get(index)?.clone(),
            MenuEvent::ChosenInSubmenu { item, child } => self.sub.get(item)?.get(child).cloned(),
            MenuEvent::Closed => None,
        }
    }

    /// Adds a top-level line that does `command`, and no submenu.
    fn line(&mut self, command: Option<BranchCommand>) {
        self.top.push(command);
        self.sub.push(Vec::new());
    }
}

/// The right-click menu of a commit row with `branches` (each with whether it is hidden), and
/// what each of its lines does. "Show all" works only while something (`any_hidden`) is hidden.
///
/// - No branch: "Hide" and "Solo" greyed out and the note "This commit has no branch".
/// - Up to [`ROW_MENU_FLAT_MAX`] branches: "Hide <branch>" and "Solo <branch>" for each branch,
///   a separator between branches ("Show <branch>" for a hidden one, as the label's own menu).
/// - More: one line per branch, with a submenu of "Hide" (or "Show") and "Solo".
///
/// Then "Show all", set apart.
pub fn row_menu(branches: &[(GitRef, bool)], any_hidden: bool) -> (Vec<MenuItem>, RowMenuCommands) {
    let mut items = Vec::with_capacity(2 * branches.len().min(ROW_MENU_FLAT_MAX) + 3);
    let mut commands = RowMenuCommands::default();
    if branches.is_empty() {
        items.push(MenuItem::new("Hide").icon(Icon::EyeClosed).enabled(false));
        items.push(MenuItem::new("Solo").icon(Icon::Solo).enabled(false));
        items.push(MenuItem::note("This commit has no branch"));
        (0..3).for_each(|_| commands.line(None));
    } else if branches.len() <= ROW_MENU_FLAT_MAX {
        for (n, (branch, hidden)) in branches.iter().enumerate() {
            let name = shown_name(branch);
            let (word, icon) = hide_or_show(*hidden);
            let hide = MenuItem::new(format!("{word} {name}")).icon(icon);
            items.push(if n > 0 { hide.separated() } else { hide });
            items.push(MenuItem::new(format!("Solo {name}")).icon(Icon::Solo));
            commands.line(Some(hide_or_show_command(branch, *hidden)));
            commands.line(Some(BranchCommand::Solo(branch.clone())));
        }
    } else {
        for (branch, hidden) in branches {
            let (word, icon) = hide_or_show(*hidden);
            let kind = if branch.kind == RefKind::RemoteBranch {
                Icon::Cloud
            } else {
                Icon::Branch
            };
            items.push(MenuItem::new(shown_name(branch)).icon(kind).submenu(vec![
                MenuItem::new(word).icon(icon),
                MenuItem::new("Solo").icon(Icon::Solo),
            ]));
            commands.top.push(None);
            commands.sub.push(vec![
                hide_or_show_command(branch, *hidden),
                BranchCommand::Solo(branch.clone()),
            ]);
        }
    }
    items.push(
        MenuItem::new("Show all")
            .icon(Icon::Eye)
            .separated()
            .enabled(any_hidden),
    );
    commands.line(Some(BranchCommand::ShowAll));
    (items, commands)
}

/// The word and the icon of the line that hides a branch, or shows it again when it is `hidden`.
fn hide_or_show(hidden: bool) -> (&'static str, Icon) {
    if hidden {
        ("Show", Icon::Eye)
    } else {
        ("Hide", Icon::EyeClosed)
    }
}

/// What the line of [`hide_or_show`] does to `branch`.
fn hide_or_show_command(branch: &GitRef, hidden: bool) -> BranchCommand {
    if hidden {
        BranchCommand::Show(branch.clone())
    } else {
        BranchCommand::Hide(branch.clone())
    }
}

/// `branch`'s name as the row menu shows it: cut in the middle past [`ROW_MENU_NAME_CHARS`].
fn shown_name(branch: &GitRef) -> String {
    cut_in_the_middle(&branch.name, ROW_MENU_NAME_CHARS).into_owned()
}

/// False when `command` hides or solos a branch that `refs` no longer lists (by kind and name):
/// a menu stayed open while a refresh took the branch away. Hiding it would hide a name that
/// is not drawn, and soloing it would hide every other branch.
pub(crate) fn still_listed(command: &BranchCommand, refs: &[GitRef]) -> bool {
    match command {
        BranchCommand::Hide(branch) | BranchCommand::Solo(branch) => refs
            .iter()
            .any(|r| r.kind == branch.kind && r.name == branch.name),
        _ => true,
    }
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
    let (word, icon) = hide_or_show(hidden);
    vec![
        MenuItem::new(word).icon(icon),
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
        0 => Some(hide_or_show_command(branch, hidden)),
        1 => Some(BranchCommand::Solo(branch.clone())),
        2 => Some(BranchCommand::ShowAll),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::ObjectId;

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

    fn local(name: &str) -> GitRef {
        GitRef {
            kind: RefKind::LocalBranch,
            name: name.into(),
            target: ObjectId::from_bytes([2; 20]),
            is_checked_out: false,
        }
    }

    fn remote(name: &str) -> GitRef {
        GitRef {
            kind: RefKind::RemoteBranch,
            ..local(name)
        }
    }

    fn labels(items: &[MenuItem]) -> Vec<String> {
        items.iter().map(|i| i.label.to_string()).collect()
    }

    #[test]
    fn one_branch_gives_hide_solo_and_show_all() {
        let (items, commands) = row_menu(&[(local("main"), false)], true);
        assert_eq!(labels(&items), ["Hide main", "Solo main", "Show all"]);
        let icons: Vec<_> = items.iter().map(|i| i.icon).collect();
        assert_eq!(
            icons,
            [Some(Icon::EyeClosed), Some(Icon::Solo), Some(Icon::Eye)]
        );
        assert!(
            items
                .iter()
                .all(|i| i.enabled && !i.has_submenu() && !i.note)
        );
        assert!(!items[0].separated && !items[1].separated && items[2].separated);
        assert_eq!(
            commands.command(MenuEvent::Chosen(0)),
            Some(BranchCommand::Hide(local("main")))
        );
        assert_eq!(
            commands.command(MenuEvent::Chosen(1)),
            Some(BranchCommand::Solo(local("main")))
        );
        assert_eq!(
            commands.command(MenuEvent::Chosen(2)),
            Some(BranchCommand::ShowAll)
        );
        assert_eq!(commands.command(MenuEvent::Chosen(3)), None);
        assert_eq!(commands.command(MenuEvent::Closed), None);
    }

    #[test]
    fn up_to_four_branches_are_flat_and_grouped_by_branch() {
        let branches = [
            (local("main"), false),
            (remote("origin/main"), true),
            (local("dev"), false),
            (local("fix"), false),
        ];
        let (items, commands) = row_menu(&branches, false);
        assert_eq!(
            labels(&items),
            [
                "Hide main",
                "Solo main",
                "Show origin/main",
                "Solo origin/main",
                "Hide dev",
                "Solo dev",
                "Hide fix",
                "Solo fix",
                "Show all"
            ]
        );
        let separated: Vec<_> = items.iter().map(|i| i.separated).collect();
        assert_eq!(
            separated,
            [false, false, true, false, true, false, true, false, true],
            "a line between the branches, and before Show all"
        );
        assert_eq!(
            items[2].icon,
            Some(Icon::Eye),
            "a hidden branch offers Show"
        );
        assert!(!items[8].enabled, "nothing is hidden: Show all is off");
        assert!(items[..8].iter().all(|i| i.enabled));
        assert_eq!(
            commands.command(MenuEvent::Chosen(2)),
            Some(BranchCommand::Show(remote("origin/main")))
        );
        assert_eq!(
            commands.command(MenuEvent::Chosen(7)),
            Some(BranchCommand::Solo(local("fix")))
        );
        assert_eq!(
            commands.command(MenuEvent::Chosen(8)),
            Some(BranchCommand::ShowAll)
        );
    }

    #[test]
    fn five_branches_or_more_open_a_submenu_each() {
        let branches: Vec<_> = ["a", "b", "c", "d"]
            .iter()
            .map(|n| (local(n), false))
            .chain([(remote("origin/a"), true)])
            .collect();
        let (items, commands) = row_menu(&branches, true);
        assert_eq!(labels(&items), ["a", "b", "c", "d", "origin/a", "Show all"]);
        assert_eq!(items[0].icon, Some(Icon::Branch));
        assert_eq!(items[4].icon, Some(Icon::Cloud), "a remote branch");
        for item in &items[..5] {
            assert!(item.has_submenu() && item.enabled && !item.separated);
            assert_eq!(item.children.len(), 2);
        }
        assert_eq!(labels(&items[0].children), ["Hide", "Solo"]);
        assert_eq!(labels(&items[4].children), ["Show", "Solo"]);
        assert_eq!(items[0].children[0].icon, Some(Icon::EyeClosed));
        assert_eq!(items[4].children[0].icon, Some(Icon::Eye));
        assert_eq!(items[0].children[1].icon, Some(Icon::Solo));
        assert!(items[5].separated && items[5].enabled);
        assert_eq!(
            commands.command(MenuEvent::ChosenInSubmenu { item: 1, child: 0 }),
            Some(BranchCommand::Hide(local("b")))
        );
        assert_eq!(
            commands.command(MenuEvent::ChosenInSubmenu { item: 4, child: 0 }),
            Some(BranchCommand::Show(remote("origin/a")))
        );
        assert_eq!(
            commands.command(MenuEvent::ChosenInSubmenu { item: 3, child: 1 }),
            Some(BranchCommand::Solo(local("d")))
        );
        assert_eq!(
            commands.command(MenuEvent::Chosen(5)),
            Some(BranchCommand::ShowAll)
        );
        assert_eq!(commands.command(MenuEvent::Chosen(0)), None);
        assert_eq!(
            commands.command(MenuEvent::ChosenInSubmenu { item: 5, child: 0 }),
            None
        );
        assert_eq!(
            commands.command(MenuEvent::ChosenInSubmenu { item: 0, child: 2 }),
            None
        );
    }

    #[test]
    fn a_commit_with_no_branch_gets_the_same_shape_greyed_out_and_a_note() {
        let (items, commands) = row_menu(&[], true);
        assert_eq!(
            labels(&items),
            ["Hide", "Solo", "This commit has no branch", "Show all"]
        );
        assert!(!items[0].enabled && !items[1].enabled);
        assert_eq!(items[0].icon, Some(Icon::EyeClosed));
        assert_eq!(items[1].icon, Some(Icon::Solo));
        assert!(items[2].note);
        assert!(items[3].enabled && items[3].separated);
        assert_eq!(commands.command(MenuEvent::Chosen(0)), None);
        assert_eq!(commands.command(MenuEvent::Chosen(2)), None);
        assert_eq!(
            commands.command(MenuEvent::Chosen(3)),
            Some(BranchCommand::ShowAll)
        );
        let (items, _) = row_menu(&[], false);
        assert!(!items[3].enabled, "nothing hidden: Show all is off");
    }

    #[test]
    fn a_long_name_is_cut_in_the_middle_in_both_shapes() {
        let long = "origin/feature/a-very-long-branch-name-that-goes-on-and-on-to-its-end";
        let (items, _) = row_menu(&[(remote(long), false)], false);
        let hide = items[0].label.to_string();
        assert!(hide.starts_with("Hide origin/"), "{hide}");
        assert!(hide.ends_with("its-end"), "{hide}");
        assert!(hide.contains('…'));
        assert_eq!(hide.chars().count(), "Hide ".len() + ROW_MENU_NAME_CHARS);
        let many: Vec<_> = (0..5)
            .map(|n| (local(&format!("{long}-{n}")), false))
            .collect();
        let (items, _) = row_menu(&many, false);
        assert_eq!(items[0].label.chars().count(), ROW_MENU_NAME_CHARS);
        assert!(items[0].label.ends_with("end-0"));
        let short = row_menu(&[(local("main"), false)], false).0;
        assert_eq!(short[0].label.as_ref(), "Hide main", "a short name is kept");
    }
}
