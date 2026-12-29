//! The finder's real source in a window with tabs: the repositories group (open and recent
//! tabs), the commands, and what running them does. The finder is opened by its key, typed into
//! and run with Enter, as a user would.

mod common;
mod tabs_common;
#[path = "common/visual.rs"]
mod visual;

use gitmedussa::{
    CloseTab, DiffMode, EntryId, FileLayout, FinderMode, FinderSource, FinderView, NextTab,
    PreviousTab, Quit, RealSource,
};
use gpui::Platform as _;
use gpui::{Entity, TestAppContext};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use tabs_common::*;

const MODE_ALL: &str = "secondary-p";
const MODE_COMMANDS: &str = "secondary-shift-p";

/// A window with the text input's keys bound.
fn start(cx: &mut TestAppContext) -> Rig<'_> {
    let rig = open(cx);
    rig.cx.update(|_, cx| gitmedussa::bind_text_input_keys(cx));
    rig
}

/// Three repositories open, the last one shown.
fn three(cx: &mut TestAppContext) -> Rig<'_> {
    let mut rig = start(cx);
    for name in ["lumen-notes", "zeta-server", "quartz-tokens"] {
        rig.open_and_load(&folder(name), 30);
    }
    rig
}

fn finder(rig: &mut Rig<'_>) -> Entity<FinderView> {
    rig.main
        .read_with(rig.cx, |m, _| m.finder_view())
        .expect("the finder is open")
}

fn is_open(rig: &mut Rig<'_>) -> bool {
    rig.main.read_with(rig.cx, |m, _| m.finder_view().is_some())
}

fn groups(rig: &mut Rig<'_>) -> Vec<(String, usize)> {
    let finder = finder(rig);
    finder.read_with(rig.cx, |f, _| f.group_counts())
}

fn labels(rig: &mut Rig<'_>) -> Vec<String> {
    let finder = finder(rig);
    finder.read_with(rig.cx, |f, _| f.row_labels())
}

fn selected(rig: &mut Rig<'_>) -> Option<String> {
    let finder = finder(rig);
    finder.read_with(rig.cx, |f, _| f.selected_label())
}

/// Opens the finder with `key`, types `text` and presses Enter.
fn run(rig: &mut Rig<'_>, key: &str, text: &str, expect_selected: &str) {
    rig.cx.simulate_keystrokes(key);
    rig.cx.simulate_input(text);
    assert_eq!(selected(rig).as_deref(), Some(expect_selected));
    rig.cx.simulate_keystrokes("enter");
    rig.cx.run_until_parked();
}

fn titles(rig: &mut Rig<'_>) -> Vec<String> {
    rig.titles().into_iter().map(|(title, _)| title).collect()
}

// ---- repositories ----------------------------------------------------------------------------

#[gpui::test]
fn everything_lists_the_open_tabs_in_the_repositories_group(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    rig.cx.simulate_keystrokes(MODE_ALL);
    let all = labels(&mut rig);
    for name in ["lumen-notes", "zeta-server", "quartz-tokens"] {
        assert!(all.iter().any(|l| l == name), "{name} in {all:?}");
    }
    let groups = groups(&mut rig);
    let repositories = groups.iter().find(|(title, _)| title == "REPOSITORIES");
    assert_eq!(repositories, Some(&("REPOSITORIES".to_string(), 3)));
}

#[gpui::test]
fn choosing_an_open_repository_switches_to_its_tab(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let ids = rig.ids();
    let loads = rig.load_count();
    run(&mut rig, MODE_ALL, "zeta", "zeta-server");
    assert!(!is_open(&mut rig));
    assert_eq!(rig.active(), ids[1], "the tab of zeta-server is shown");
    assert_eq!(rig.load_count(), loads, "nothing was loaded again");
}

#[gpui::test]
fn the_tab_shown_is_current_and_not_selected_first(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    rig.cx.simulate_keystrokes(MODE_ALL);
    rig.cx.simulate_input("quartz");
    assert_eq!(selected(&mut rig).as_deref(), Some("quartz-tokens"));
    rig.cx.simulate_keystrokes("enter");
    rig.cx.run_until_parked();
    assert_eq!(titles(&mut rig).len(), 3, "no tab was added");
    assert_eq!(rig.active(), rig.ids()[2], "it stays where it is");
}

#[gpui::test]
fn a_tab_closed_behind_the_open_finder_does_nothing_when_chosen(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let ids = rig.ids();
    rig.cx.simulate_keystrokes(MODE_ALL);
    rig.cx.simulate_input("zeta");
    assert_eq!(selected(&mut rig).as_deref(), Some("zeta-server"));
    assert!(rig.close(ids[1]).is_some());
    rig.cx.simulate_keystrokes("enter");
    rig.cx.run_until_parked();
    assert!(!is_open(&mut rig));
    assert_eq!(rig.ids(), [ids[0], ids[2]]);
    assert_eq!(rig.active(), ids[2], "nothing else happened");
}

#[gpui::test]
fn a_recent_repository_opens_in_a_new_tab(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let older = PathBuf::from("projects").join("older-project");
    let recents = vec![older.clone(), folder("zeta-server")];
    rig.main.update(rig.cx, |m, _| {
        m.set_finder_source(Rc::new(RealSource::with_recents({
            let recents = recents.clone();
            move |_| recents.clone()
        })))
    });
    rig.cx.simulate_keystrokes(MODE_ALL);
    let groups = groups(&mut rig);
    assert!(
        groups.contains(&("REPOSITORIES".to_string(), 4)),
        "three tabs and one recent: the recent that is open is listed once, {groups:?}"
    );
    rig.cx.simulate_keystrokes("escape");
    let loads = rig.load_count();
    run(&mut rig, MODE_ALL, "older", "older-project");
    assert_eq!(rig.load_count(), loads + 1, "its history load started");
    assert_eq!(titles(&mut rig).len(), 4);
    assert_eq!(
        titles(&mut rig).last().map(String::as_str),
        Some("older-project")
    );
    assert!(
        rig.main
            .read_with(rig.cx, |m, _| m.tabs().last().is_some_and(|t| t.active)),
        "and it is the tab shown"
    );
}

#[gpui::test]
fn a_recent_that_the_list_no_longer_has_is_not_opened(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let older = PathBuf::from("projects").join("older-project");
    let shown: Rc<std::cell::RefCell<Vec<PathBuf>>> = Rc::new(vec![older].into());
    let list = Rc::clone(&shown);
    rig.main.update(rig.cx, |m, _| {
        m.set_finder_source(Rc::new(RealSource::with_recents(move |_| {
            list.borrow().clone()
        })))
    });
    rig.cx.simulate_keystrokes(MODE_ALL);
    rig.cx.simulate_input("older");
    assert_eq!(selected(&mut rig).as_deref(), Some("older-project"));
    shown.borrow_mut().clear();
    let loads = rig.load_count();
    rig.cx.simulate_keystrokes("enter");
    rig.cx.run_until_parked();
    assert_eq!(rig.load_count(), loads);
    assert_eq!(titles(&mut rig).len(), 3);
}

// ---- modes -----------------------------------------------------------------------------------

#[gpui::test]
fn the_commands_key_lists_commands_only(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    rig.cx.simulate_keystrokes(MODE_COMMANDS);
    let groups = groups(&mut rig);
    assert_eq!(groups.len(), 1, "{groups:?}");
    assert_eq!(groups[0].0, "COMMANDS");
}

#[gpui::test]
fn with_no_repository_the_finder_lists_the_commands_that_work_there(cx: &mut TestAppContext) {
    let mut rig = start(cx);
    rig.cx.simulate_keystrokes(MODE_ALL);
    let groups = groups(&mut rig);
    assert_eq!(groups.len(), 1, "only commands: {groups:?}");
    // The first usable command: Open repository. Enter asks for a folder.
    assert_eq!(
        selected(&mut rig).as_deref(),
        Some("Open repository\u{2026}")
    );
    rig.cx.simulate_keystrokes("enter");
    rig.cx.run_until_parked();
    assert!(rig.cx.platform().did_prompt_for_paths());
}

#[gpui::test]
fn with_no_repository_a_command_that_needs_one_does_not_run(cx: &mut TestAppContext) {
    let mut rig = start(cx);
    rig.cx.simulate_keystrokes(MODE_ALL);
    rig.cx.simulate_input("Close tab");
    assert_eq!(selected(&mut rig).as_deref(), Some("Close tab"));
    rig.cx.simulate_keystrokes("enter");
    rig.cx.run_until_parked();
    assert!(
        is_open(&mut rig),
        "a disabled command leaves the finder open"
    );
}

// ---- commands --------------------------------------------------------------------------------

#[gpui::test]
fn open_repository_asks_for_a_folder(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    run(
        &mut rig,
        MODE_COMMANDS,
        "Open repository",
        "Open repository\u{2026}",
    );
    assert!(rig.cx.platform().did_prompt_for_paths());
}

#[gpui::test]
fn refresh_reads_the_repository_again(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let reads = Counts::get(&rig.counts.status_reads);
    run(&mut rig, MODE_COMMANDS, "Refresh", "Refresh");
    assert!(
        Counts::get(&rig.counts.status_reads) > reads,
        "a manual refresh read the work tree"
    );
}

#[gpui::test]
fn search_commits_puts_the_caret_in_the_search_box(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    run(&mut rig, MODE_COMMANDS, "Search commits", "Search commits");
    let input = rig.main.read_with(rig.cx, |m, cx| {
        gpui::Focusable::focus_handle(m.search_input().read(cx), cx)
    });
    assert!(rig.cx.update(|window, _| input.is_focused(window)));
}

#[gpui::test]
fn close_tab_closes_the_tab_shown(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    run(&mut rig, MODE_COMMANDS, "Close tab", "Close tab");
    assert_eq!(titles(&mut rig), ["lumen-notes", "zeta-server"]);
}

#[gpui::test]
fn next_and_previous_tab_move_between_tabs(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let ids = rig.ids();
    run(&mut rig, MODE_COMMANDS, "Next tab", "Next tab");
    assert_eq!(rig.active(), ids[0], "after the last comes the first");
    run(&mut rig, MODE_COMMANDS, "Previous tab", "Previous tab");
    assert_eq!(rig.active(), ids[2]);
}

#[gpui::test]
fn the_branches_command_hides_and_shows_the_left_panel(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let open = |rig: &mut Rig<'_>| rig.main.read_with(rig.cx, |m, cx| m.left_panel_open(cx));
    assert!(open(&mut rig));
    run(
        &mut rig,
        MODE_COMMANDS,
        "Hide branches",
        "Hide branches panel",
    );
    assert!(!open(&mut rig));
    run(
        &mut rig,
        MODE_COMMANDS,
        "Show branches",
        "Show branches panel",
    );
    assert!(open(&mut rig));
}

#[gpui::test]
fn the_details_command_hides_and_shows_the_right_panel(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    // With nothing selected the panel is collapsed by the window's own rule.
    assert!(!rig.main.read_with(rig.cx, |m, _| m.right_panel_open()));
    run(
        &mut rig,
        MODE_COMMANDS,
        "Show details",
        "Show details panel",
    );
    assert!(rig.main.read_with(rig.cx, |m, _| m.right_panel_open()));
    run(
        &mut rig,
        MODE_COMMANDS,
        "Hide details",
        "Hide details panel",
    );
    assert!(!rig.main.read_with(rig.cx, |m, _| m.right_panel_open()));
}

#[gpui::test]
fn the_diff_choices_change_for_the_next_diff(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let choices = rig.main.read_with(rig.cx, |m, _| m.diff_choices());
    run(
        &mut rig,
        MODE_COMMANDS,
        "Diff layout: split",
        "Diff layout: split",
    );
    assert_eq!(choices.get().mode, DiffMode::Split);
    run(
        &mut rig,
        MODE_COMMANDS,
        "Diff layout: inline",
        "Diff layout: inline",
    );
    assert_eq!(choices.get().mode, DiffMode::Inline);
    run(
        &mut rig,
        MODE_COMMANDS,
        "Diff layout: unified",
        "Diff layout: unified",
    );
    assert_eq!(choices.get().mode, DiffMode::Unified);
    assert!(choices.get().word_diff);
    run(
        &mut rig,
        MODE_COMMANDS,
        "Turn word diff off",
        "Turn word diff off",
    );
    assert!(!choices.get().word_diff);
    assert!(!choices.get().ignore_whitespace);
    run(
        &mut rig,
        MODE_COMMANDS,
        "Ignore whitespace in diffs",
        "Ignore whitespace in diffs",
    );
    assert!(choices.get().ignore_whitespace);
}

#[gpui::test]
fn path_and_tree_are_chosen_for_every_list_of_the_right_panel(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let layouts = |rig: &mut Rig<'_>| {
        let choices = rig.main.read_with(rig.cx, |m, cx| m.panel_choices(cx));
        (
            choices.details.file_layout,
            choices.uncommitted,
            choices.stash,
        )
    };
    assert_eq!(
        layouts(&mut rig),
        (FileLayout::Path, FileLayout::Path, FileLayout::Path)
    );
    run(
        &mut rig,
        MODE_COMMANDS,
        "Show changed files as a tree",
        "Show changed files as a tree",
    );
    assert_eq!(
        layouts(&mut rig),
        (FileLayout::Tree, FileLayout::Tree, FileLayout::Tree)
    );
    run(
        &mut rig,
        MODE_COMMANDS,
        "Show changed files as a path",
        "Show changed files as a path list",
    );
    assert_eq!(
        layouts(&mut rig),
        (FileLayout::Path, FileLayout::Path, FileLayout::Path)
    );
}

#[gpui::test]
fn copy_the_commit_hash_puts_the_full_hash_on_the_clipboard(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let graph = rig.graph();
    graph.update_in(rig.cx, |g, window, cx| {
        assert!(g.select_commit_id(&common::oid(3), window, cx));
    });
    rig.cx.run_until_parked();
    run(
        &mut rig,
        MODE_COMMANDS,
        "Copy the commit",
        "Copy the commit hash",
    );
    let copied = rig
        .cx
        .platform()
        .read_clipboard(gpui::ClipboardKind::Standard)
        .and_then(|item| item.text());
    assert_eq!(copied, Some(common::oid(3).to_hex().as_str().to_string()));
}

#[gpui::test]
fn copy_the_commit_hash_needs_a_selected_commit(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    rig.cx.platform().write_clipboard(
        gpui::ClipboardKind::Standard,
        gpui::ClipboardItem::new_string("untouched".into()),
    );
    rig.cx.simulate_keystrokes(MODE_COMMANDS);
    rig.cx.simulate_input("Copy the commit");
    assert_eq!(selected(&mut rig).as_deref(), Some("Copy the commit hash"));
    rig.cx.simulate_keystrokes("enter");
    rig.cx.run_until_parked();
    assert!(
        is_open(&mut rig),
        "a disabled command leaves the finder open"
    );
    let copied = rig
        .cx
        .platform()
        .read_clipboard(gpui::ClipboardKind::Standard)
        .and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("untouched"));
}

#[gpui::test]
fn quit_dispatches_the_quit_action_and_nothing_else(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let quit = Rc::new(Cell::new(0));
    let seen = Rc::clone(&quit);
    rig.cx.update(|_, cx| {
        cx.on_action(move |_: &Quit, _| seen.set(seen.get() + 1));
    });
    run(
        &mut rig,
        MODE_COMMANDS,
        "Quit gitMedussa",
        "Quit gitMedussa",
    );
    assert_eq!(quit.get(), 1);
    assert_eq!(titles(&mut rig).len(), 3, "no tab was closed");
}

// ---- writes ----------------------------------------------------------------------------------

#[gpui::test]
fn the_write_commands_are_listed_and_cannot_run(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    for label in [
        "Undo",
        "Redo",
        "Stage all changes",
        "Unstage all changes",
        "Discard all changes",
        "Stash changes",
        "Pop stash",
        "Create branch",
        "Fetch all remotes",
        "Pull",
        "Push",
        "Open in external diff tool",
    ] {
        rig.cx.simulate_keystrokes(MODE_COMMANDS);
        rig.cx.simulate_input(label);
        assert_eq!(
            selected(&mut rig).as_deref(),
            Some(label),
            "{label} is listed"
        );
        rig.cx.simulate_keystrokes("enter");
        rig.cx.run_until_parked();
        assert!(
            is_open(&mut rig),
            "{label} did not run: the finder is still open"
        );
        rig.cx.simulate_keystrokes("escape");
        assert!(!is_open(&mut rig));
    }
    assert_eq!(titles(&mut rig).len(), 3);
    assert!(!rig.cx.platform().did_prompt_for_paths());
}

#[gpui::test]
fn the_usable_commands_rank_above_the_writes(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    rig.cx.simulate_keystrokes(MODE_COMMANDS);
    let all = labels(&mut rig);
    let position = |label: &str| all.iter().position(|l| l == label).expect(label);
    assert!(position("Quit gitMedussa") < position("Undo"));
    assert!(position("About gitMedussa") < position("Undo"));
    assert!(position("Refresh") < position("Stage all changes"));
}

// ---- keys ------------------------------------------------------------------------------------

/// The chips of the real binding of `action`, in the order the hints show them.
fn chips_of(binding: &gpui::KeyBinding) -> Vec<String> {
    let keystroke = &binding.keystrokes()[0];
    let modifiers = keystroke.modifiers();
    let mac = cfg!(target_os = "macos");
    let mut chips = Vec::new();
    if modifiers.control {
        chips.push(if mac { "\u{2303}" } else { "Ctrl" }.to_string());
    }
    if modifiers.alt {
        chips.push(if mac { "\u{2325}" } else { "Alt" }.to_string());
    }
    if modifiers.platform {
        chips.push(if mac { "\u{2318}" } else { "Win" }.to_string());
    }
    if modifiers.shift {
        chips.push(if mac { "\u{21e7}" } else { "Shift" }.to_string());
    }
    let key = keystroke.key();
    let mut letters = key.chars();
    let first = letters
        .next()
        .unwrap()
        .to_uppercase()
        .chain(letters)
        .collect();
    chips.push(first);
    chips
}

#[gpui::test]
fn every_key_hint_is_a_real_binding(cx: &mut TestAppContext) {
    let rig = three(cx);
    let hints: Vec<(String, Vec<String>)> = rig.main.read_with(rig.cx, |m, cx| {
        RealSource::new()
            .entries(FinderMode::Commands, m, cx)
            .into_iter()
            .filter(|entry| !entry.keys.is_empty())
            .map(|entry| {
                let keys = entry.keys.iter().map(|k| k.to_string()).collect();
                (entry.label.to_string(), keys)
            })
            .collect()
    });
    assert!(
        hints.len() >= 6,
        "Open, Refresh, Search, Close tab, Next tab and Previous tab show a key: {hints:?}"
    );
    let actions: Vec<(&str, Box<dyn gpui::Action>)> = vec![
        (
            "Open repository\u{2026}",
            Box::new(gitmedussa::OpenRepository),
        ),
        ("Refresh", Box::new(gitmedussa::Refresh)),
        ("Search commits", Box::new(gitmedussa::FocusSearch)),
        ("Close tab", Box::new(CloseTab)),
        ("Next tab", Box::new(NextTab)),
        ("Previous tab", Box::new(PreviousTab)),
        ("Quit gitMedussa", Box::new(Quit)),
        (
            "Hide branches panel",
            Box::new(gitmedussa::ToggleBranchesPanel),
        ),
        (
            "Show details panel",
            Box::new(gitmedussa::ToggleDetailsPanel),
        ),
    ];
    for (label, chips) in &hints {
        let (_, action) = actions
            .iter()
            .find(|(name, _)| name == label)
            .unwrap_or_else(|| panic!("{label} shows a key but has no action here"));
        // The keymap itself, whatever the context: a binding under `!TextInput` (the right panel's
        // key on Windows) is not found through the window while nothing is focused, because GPUI
        // evaluates a negated predicate as false on an empty context stack.
        let bindings: Vec<gpui::KeyBinding> = rig.cx.update(|_, app| {
            let keymap = app.key_bindings();
            let keymap = keymap.borrow();
            keymap
                .bindings_for_action(action.as_ref())
                .cloned()
                .collect()
        });
        assert!(
            bindings.iter().any(|binding| &chips_of(binding) == chips),
            "{label} shows {chips:?} but its bindings are {:?}",
            bindings.iter().map(chips_of).collect::<Vec<_>>()
        );
    }
}

/// Runs `id` through the source's `run` directly, as nothing in the finder's own list could.
fn run_id(rig: &mut Rig<'_>, id: &str) {
    let source = RealSource::new();
    let id = EntryId::new(id);
    rig.main
        .update_in(rig.cx, |m, window, cx| source.run(&id, m, window, cx));
    rig.cx.run_until_parked();
}

#[gpui::test]
fn a_crafted_id_of_a_write_command_does_nothing(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let before = (rig.ids(), rig.active(), rig.load_count());
    rig.cx.platform().write_clipboard(
        gpui::ClipboardKind::Standard,
        gpui::ClipboardItem::new_string("untouched".into()),
    );
    for name in [
        "undo",
        "redo",
        "stage-all",
        "unstage-all",
        "discard-all",
        "stash",
        "pop-stash",
        "create-branch",
        "fetch",
        "pull",
        "push",
        "external-diff",
    ] {
        run_id(&mut rig, &format!("cmd:{name}"));
    }
    for id in [
        "cmd:",
        "cmd:nope",
        "file:",
        "file:x:y",
        "repo:99999999999999999999",
        "repo:",
        "recent:",
        "ref:",
        "ref:refs/stash/zz",
        "file:commit:0:a:b.txt",
        "file:commit:99999999999999999999:x",
        "x",
        "",
    ] {
        run_id(&mut rig, id);
    }
    assert_eq!((rig.ids(), rig.active(), rig.load_count()), before);
    assert!(!rig.cx.platform().did_prompt_for_paths());
    let copied = rig
        .cx
        .platform()
        .read_clipboard(gpui::ClipboardKind::Standard)
        .and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("untouched"));
}

#[gpui::test]
fn a_click_on_a_disabled_real_command_runs_nothing(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    rig.cx.simulate_keystrokes(MODE_COMMANDS);
    rig.cx.simulate_input("Push");
    assert_eq!(selected(&mut rig).as_deref(), Some("Push"));
    let rows = labels(&mut rig);
    let row = rows.iter().position(|l| l == "Push").expect("listed");
    let bounds = rig
        .cx
        .debug_bounds(common::leak(format!("finder-row-{row}")))
        .expect("drawn");
    rig.cx
        .simulate_click(bounds.center(), gpui::Modifiers::none());
    rig.cx.run_until_parked();
    assert!(is_open(&mut rig), "the finder stays open");
    assert_eq!(titles(&mut rig).len(), 3);
}

#[gpui::test]
fn a_recent_with_a_colon_in_its_path_opens(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let odd = PathBuf::from("projects").join("odd:name");
    rig.main.update(rig.cx, |m, _| {
        m.set_finder_source(Rc::new(RealSource::with_recents({
            let odd = odd.clone();
            move |_| vec![odd.clone()]
        })))
    });
    let loads = rig.load_count();
    run(&mut rig, MODE_ALL, "odd:name", "odd:name");
    assert_eq!(rig.load_count(), loads + 1);
    assert_eq!(titles(&mut rig).len(), 4);
}
