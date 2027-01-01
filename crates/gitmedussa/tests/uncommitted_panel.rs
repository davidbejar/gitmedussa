//! The uncommitted-changes panel against real repositories: the three lists with their exact
//! counts, the cap of 1,000 entries, opening untracked folders, the Path and Tree layouts, the
//! notices, and what a refresh keeps. The panel alone in a window, with the real Git behind it.

#[path = "uncommitted_common/mod.rs"]
mod uncommitted_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::{AddVisualWindow as _, VisualTestContext};
use gitmedussa::{DetailsChoices, FileLayout};
use gitmedussa::{
    FileChosen, RealWorkTree, StatusFailed, UncommittedList as List, UncommittedMark as Mark,
    UncommittedPanel, UncommittedRow as Row, WorkTreePort,
};
use gitmedussa_core::RunOrigin;
use gitmedussa_core::{
    Conflict, Error, Git, Result, UntrackedFolder, WorkTreeDiff, WorkTreeFileRequest, WorkTreeSide,
    WorkTreeStatus, read_status,
};
use gpui::{Entity, Modifiers, TestAppContext};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use uncommitted_common::*;

/// The real port, counting what is asked of it, and able to fail on demand.
struct Counting {
    real: RealWorkTree,
    statuses: AtomicUsize,
    listings: AtomicUsize,
    status_fails: AtomicBool,
    status_stops: AtomicBool,
    listing_fails: AtomicBool,
    /// The origin of each folder listing.
    listing_origins: std::sync::Mutex<Vec<RunOrigin>>,
    /// The origin of each status read.
    origins: std::sync::Mutex<Vec<gitmedussa_core::RunOrigin>>,
}

impl Counting {
    fn new(root: &Path) -> Arc<Counting> {
        Arc::new(Counting {
            real: RealWorkTree::new(root),
            statuses: AtomicUsize::new(0),
            listings: AtomicUsize::new(0),
            status_fails: AtomicBool::new(false),
            status_stops: AtomicBool::new(false),
            listing_fails: AtomicBool::new(false),
            listing_origins: Default::default(),
            origins: Default::default(),
        })
    }
}

impl WorkTreePort for Counting {
    fn read_status(&self, origin: gitmedussa_core::RunOrigin) -> Result<Option<WorkTreeStatus>> {
        self.statuses.fetch_add(1, Ordering::SeqCst);
        self.origins.lock().unwrap().push(origin);
        if self.status_fails.load(Ordering::SeqCst) {
            return Err(Error::GitNotFound);
        }
        if self.status_stops.load(Ordering::SeqCst) {
            return Err(Error::git_stopped(
                "git status",
                gitmedussa_core::RunOrigin::Refresh,
            ));
        }
        self.real.read_status(origin)
    }

    fn untracked_files(
        &self,
        folder: &[u8],
        limit: usize,
        origin: gitmedussa_core::RunOrigin,
    ) -> Result<Option<UntrackedFolder>> {
        self.listings.fetch_add(1, Ordering::SeqCst);
        self.listing_origins.lock().unwrap().push(origin);
        if self.listing_fails.load(Ordering::SeqCst) {
            return Err(Error::GitNotFound);
        }
        self.real.untracked_files(folder, limit, origin)
    }

    fn diff(
        &self,
        request: &WorkTreeFileRequest,
        origin: gitmedussa_core::RunOrigin,
    ) -> WorkTreeDiff {
        self.real.diff(request, origin)
    }
}

fn open_panel<'a>(
    cx: &'a mut TestAppContext,
    root: &Path,
) -> (Entity<UncommittedPanel>, &'a mut VisualTestContext) {
    let (panel, cx) = cx.add_visual_window(|_, cx| UncommittedPanel::new(cx));
    panel.update(cx, |panel, cx| {
        panel.set_port(Some(Arc::new(RealWorkTree::new(root))), cx);
        panel.refresh(cx);
    });
    cx.run_until_parked();
    (panel, cx)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The rows of `list` as text: a path, `path/` for an untracked folder, `[dir]` for a directory
/// row of the Tree layout, an indented path inside an opened folder, and the "more" rows.
fn shown(panel: &Entity<UncommittedPanel>, cx: &mut VisualTestContext, list: List) -> Vec<String> {
    panel.read_with(cx, |panel, _| {
        let snapshot = panel.snapshot().expect("a state was read");
        panel
            .rows(list)
            .iter()
            .map(|row| match *row {
                Row::Entry(i) => match list {
                    List::Staged => text(snapshot.staged[i as usize].path()),
                    List::Unstaged => text(snapshot.unstaged[i as usize].path()),
                    List::Untracked => {
                        let item = &snapshot.untracked[i as usize];
                        format!(
                            "{}{}",
                            text(&item.path),
                            if item.is_folder { "/" } else { "" }
                        )
                    }
                },
                Row::Folder { first } => {
                    let first = first as usize;
                    let path = match list {
                        List::Staged => snapshot.staged[first].path().to_vec(),
                        List::Unstaged => snapshot.unstaged[first].path().to_vec(),
                        List::Untracked => snapshot.untracked[first].path.to_vec(),
                    };
                    format!("[{}]", text(gitmedussa_core::folder_of(&path)))
                }
                Row::Child { folder, file } => {
                    let folder = &snapshot.untracked[folder as usize];
                    let gitmedussa::FolderState::Listed(listing) =
                        panel.folder_state(&folder.path).expect("opened")
                    else {
                        panic!("listed")
                    };
                    format!(
                        "  {}",
                        text(listing.files().nth(file as usize).unwrap().path)
                    )
                }
                Row::ChildLoading { .. } => "  loading".to_string(),
                Row::ChildFailed { .. } => "  failed".to_string(),
                Row::More { folder: None } => format!("and {} more", snapshot.more(list)),
                Row::More { folder: Some(_) } => "  and more".to_string(),
            })
            .collect()
    })
}

fn present(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
        .center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn row_selector(list: List, n: usize) -> &'static str {
    Box::leak(format!("uncommitted-{}-row-{n}", list.key()).into_boxed_str())
}

fn chosen(
    panel: &Entity<UncommittedPanel>,
    cx: &mut VisualTestContext,
) -> Rc<RefCell<Vec<FileChosen>>> {
    let log = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&log);
    let sub = cx.update(|_, cx| {
        cx.subscribe(panel, move |_, event: &FileChosen, _| {
            sink.borrow_mut().push(event.clone())
        })
    });
    std::mem::forget(sub);
    log
}

// ---- the three lists --------------------------------------------------------------------------

#[gpui::test]
fn the_three_lists_show_what_a_real_repository_has_with_their_counts(cx: &mut TestAppContext) {
    let repo = messy("lists");
    let (panel, cx) = open_panel(cx, &repo.root);
    assert_eq!(
        shown(&panel, cx, List::Staged),
        ["new.txt", "staged-gone.txt"]
    );
    assert_eq!(shown(&panel, cx, List::Unstaged), ["edit.txt", "gone.txt"]);
    assert_eq!(shown(&panel, cx, List::Untracked), ["folder/", "loose.txt"]);
    let counts = panel.read_with(cx, |p, _| p.snapshot().unwrap().counts);
    assert_eq!(
        (
            counts.staged,
            counts.unstaged,
            counts.untracked,
            counts.conflicted
        ),
        (2, 2, 2, 0)
    );
    for list in List::ALL {
        assert!(present(
            cx,
            leak_selector(format!("uncommitted-{}", list.key()))
        ));
        assert!(present(
            cx,
            leak_selector(format!("uncommitted-{}-count", list.key()))
        ));
    }
    assert!(!present(cx, "uncommitted-notice"));
    assert!(!present(cx, "uncommitted-filtered"));
    assert_eq!(
        panel.read_with(cx, |p, _| p.summary().map(|s| s.counts.staged)),
        Some(2)
    );
}

fn leak_selector(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

#[gpui::test]
fn the_tree_layout_gathers_files_under_their_directory(cx: &mut TestAppContext) {
    let repo = base("tree");
    repo.write("src/a.rs", "a\n");
    repo.write("src/sub/x.rs", "x\n");
    repo.write("top.rs", "t\n");
    repo.git(&["add", "."]);
    let (panel, cx) = open_panel(cx, &repo.root);
    assert_eq!(
        shown(&panel, cx, List::Staged),
        ["src/a.rs", "src/sub/x.rs", "top.rs"]
    );
    click(cx, "uncommitted-layout-tree");
    assert_eq!(
        shown(&panel, cx, List::Staged),
        ["top.rs", "[src]", "src/a.rs", "[src/sub]", "src/sub/x.rs"]
    );
    click(cx, "uncommitted-layout-path");
    assert_eq!(shown(&panel, cx, List::Staged).len(), 3);
}

#[gpui::test]
fn conflicted_files_are_in_the_unstaged_list_and_a_merge_in_progress_is_a_notice(
    cx: &mut TestAppContext,
) {
    let repo = conflicted("conflict");
    let (panel, cx) = open_panel(cx, &repo.root);
    assert_eq!(shown(&panel, cx, List::Unstaged), ["both.txt"]);
    panel.read_with(cx, |p, _| {
        let s = p.snapshot().unwrap();
        assert_eq!(s.counts.conflicted, 1);
        assert_eq!(s.unstaged[0].conflict, Some(Conflict::BothModified));
        assert_eq!(s.staged.len(), 1, "other.txt, staged by the merge");
    });
    assert!(present(cx, "uncommitted-notice"));
}

#[gpui::test]
fn files_that_could_not_be_checked_because_of_a_filter_are_a_quiet_line(cx: &mut TestAppContext) {
    let repo = filtered("filtered");
    let (panel, cx) = open_panel(cx, &repo.root);
    panel.read_with(cx, |p, _| {
        let s = p.snapshot().unwrap();
        assert_eq!(s.filtered_unknown, 1);
        assert_eq!(s.counts.unstaged, 1, "only grown.bin is listed");
    });
    assert!(present(cx, "uncommitted-filtered"));
}

#[gpui::test]
fn an_empty_list_says_so(cx: &mut TestAppContext) {
    let repo = base("empty");
    repo.write("only-untracked.txt", "x\n");
    let (panel, cx) = open_panel(cx, &repo.root);
    assert_eq!(shown(&panel, cx, List::Staged), Vec::<String>::new());
    assert_eq!(shown(&panel, cx, List::Untracked), ["only-untracked.txt"]);
}

// ---- the cap ----------------------------------------------------------------------------------

fn many(repo: &Repo, folder: &str, n: usize) {
    for i in 0..n {
        repo.write(&format!("{folder}/f{i:05}.txt"), "x\n");
    }
}

#[gpui::test]
fn a_list_shows_at_most_a_thousand_entries_and_says_how_many_more(cx: &mut TestAppContext) {
    let repo = base("cap");
    many(&repo, "staged", 1100);
    repo.git(&["add", "staged"]);
    many(&repo, "loose", 1100);
    let (panel, cx) = open_panel(cx, &repo.root);
    panel.read_with(cx, |p, _| {
        let s = p.snapshot().unwrap();
        assert_eq!(s.counts.staged, 1100, "the count is exact");
        assert_eq!(s.staged.len(), 1000, "the entries are capped");
        assert_eq!(s.more(List::Staged), 100);
        assert_eq!(s.counts.untracked, 1, "one folder is one entry");
    });
    let rows = shown(&panel, cx, List::Staged);
    assert_eq!(rows.len(), 1001);
    assert_eq!(rows.last().unwrap(), "and 100 more");
    // Only the rows in view are built.
    let built = (0..1001)
        .filter(|&n| present(cx, row_selector(List::Staged, n)))
        .count();
    assert!(built > 0 && built < 40, "{built}");
}

#[gpui::test]
fn fifty_thousand_untracked_files_cost_the_view_a_thousand_entries(cx: &mut TestAppContext) {
    let repo = base("huge");
    for i in 0..50 {
        many(&repo, &format!("pile{i:02}/inner"), 1);
    }
    // 1,200 loose files at the top level: more entries than the cap, each its own entry.
    for i in 0..1200 {
        repo.write(&format!("loose{i:05}.txt"), "x\n");
    }
    let (panel, cx) = open_panel(cx, &repo.root);
    panel.read_with(cx, |p, _| {
        let s = p.snapshot().unwrap();
        assert_eq!(s.counts.untracked, 1250);
        assert_eq!(s.untracked.len(), 1000);
        assert_eq!(p.rows(List::Untracked).len(), 1001);
    });
}

// ---- untracked folders ------------------------------------------------------------------------

#[gpui::test]
fn an_untracked_folder_opens_and_closes_with_its_files_listed_only_when_open(
    cx: &mut TestAppContext,
) {
    let repo = messy("folders");
    let port = Counting::new(&repo.root);
    let (panel, cx) = cx.add_visual_window(|_, cx| UncommittedPanel::new(cx));
    panel.update(cx, |p, cx| {
        p.set_port(Some(port.clone()), cx);
        p.refresh(cx);
    });
    cx.run_until_parked();
    assert_eq!(
        port.listings.load(Ordering::SeqCst),
        0,
        "nothing listed yet"
    );
    assert_eq!(shown(&panel, cx, List::Untracked), ["folder/", "loose.txt"]);
    click(cx, row_selector(List::Untracked, 0));
    assert_eq!(port.listings.load(Ordering::SeqCst), 1);
    assert!(panel.read_with(cx, |p, _| p.is_open(b"folder")));
    assert_eq!(
        shown(&panel, cx, List::Untracked),
        [
            "folder/",
            "  folder/a.txt",
            "  folder/deep/b.txt",
            "loose.txt"
        ]
    );
    // The count stays 2: an opened folder is still one entry.
    assert_eq!(
        panel.read_with(cx, |p, _| p.snapshot().unwrap().counts.untracked),
        2
    );
    click(cx, row_selector(List::Untracked, 0));
    assert!(!panel.read_with(cx, |p, _| p.is_open(b"folder")));
    assert_eq!(shown(&panel, cx, List::Untracked), ["folder/", "loose.txt"]);
}

#[gpui::test]
fn an_opened_folder_shows_at_most_a_thousand_files_and_says_how_many_more(cx: &mut TestAppContext) {
    let repo = base("folder-cap");
    many(&repo, "pile", 1100);
    let (panel, cx) = open_panel(cx, &repo.root);
    panel.update(cx, |p, cx| p.toggle_folder(b"pile", cx));
    cx.run_until_parked();
    let rows = shown(&panel, cx, List::Untracked);
    assert_eq!(rows.len(), 1 + 1000 + 1);
    assert_eq!(rows.last().unwrap(), "  and more");
    panel.read_with(cx, |p, _| {
        let Some(gitmedussa::FolderState::Listed(listing)) = p.folder_state(b"pile") else {
            panic!("listed")
        };
        assert_eq!((listing.total(), listing.more()), (1100, 100));
    });
}

#[gpui::test]
fn a_folder_that_is_not_an_untracked_folder_does_not_open(cx: &mut TestAppContext) {
    let repo = messy("not-a-folder");
    let (panel, cx) = open_panel(cx, &repo.root);
    panel.update(cx, |p, cx| p.toggle_folder(b"loose.txt", cx));
    panel.update(cx, |p, cx| p.toggle_folder(b"nowhere", cx));
    cx.run_until_parked();
    assert!(!panel.read_with(cx, |p, _| p.is_open(b"loose.txt")));
    assert!(!panel.read_with(cx, |p, _| p.is_open(b"nowhere")));
}

// ---- choosing a file --------------------------------------------------------------------------

#[gpui::test]
fn choosing_a_file_says_which_list_and_asks_for_that_sides_diff(cx: &mut TestAppContext) {
    let repo = messy("choose");
    let (panel, cx) = open_panel(cx, &repo.root);
    let log = chosen(&panel, cx);
    click(cx, row_selector(List::Staged, 0));
    click(cx, row_selector(List::Unstaged, 0));
    click(cx, row_selector(List::Untracked, 1));
    let log = log.borrow();
    assert_eq!(log.len(), 3);
    assert_eq!(
        (log[0].list, log[0].request.side),
        (List::Staged, WorkTreeSide::Staged)
    );
    assert_eq!(&*log[0].request.path, b"new.txt");
    assert_eq!(
        (log[1].list, log[1].request.side),
        (List::Unstaged, WorkTreeSide::Unstaged)
    );
    assert_eq!(&*log[1].request.path, b"edit.txt");
    assert_eq!(
        (log[2].list, log[2].request.side),
        (List::Untracked, WorkTreeSide::Untracked)
    );
    assert_eq!(&*log[2].request.path, b"loose.txt");
    assert_eq!(
        panel.read_with(cx, |p, _| p.selected().map(|(l, path)| (l, path.to_vec()))),
        Some((List::Untracked, b"loose.txt".to_vec()))
    );
}

#[gpui::test]
fn a_file_inside_an_opened_folder_can_be_chosen_and_the_folder_itself_cannot(
    cx: &mut TestAppContext,
) {
    let repo = messy("choose-child");
    let (panel, cx) = open_panel(cx, &repo.root);
    let log = chosen(&panel, cx);
    click(cx, row_selector(List::Untracked, 0));
    assert!(log.borrow().is_empty(), "a folder row only opens");
    click(cx, row_selector(List::Untracked, 2));
    let log = log.borrow();
    assert_eq!(log.len(), 1);
    assert_eq!(&*log[0].request.path, b"folder/deep/b.txt");
    assert_eq!(log[0].request.side, WorkTreeSide::Untracked);
}

// ---- refresh ----------------------------------------------------------------------------------

#[gpui::test]
fn a_refresh_keeps_the_selected_file_the_opened_folders_and_the_scroll(cx: &mut TestAppContext) {
    let repo = messy("keep");
    many(&repo, "folder/many", 60);
    let (panel, cx) = open_panel(cx, &repo.root);
    click(cx, row_selector(List::Untracked, 0));
    click(cx, row_selector(List::Staged, 1));
    // Scroll the untracked list down.
    panel.read_with(cx, |p, _| {
        p.scroll_handle(List::Untracked)
            .0
            .borrow()
            .base_handle
            .set_offset(gpui::point(gpui::px(0.), gpui::px(-100.)));
    });
    let offset = |panel: &Entity<UncommittedPanel>, cx: &mut VisualTestContext| {
        panel.read_with(cx, |p, _| {
            f32::from(
                p.scroll_handle(List::Untracked)
                    .0
                    .borrow()
                    .base_handle
                    .offset()
                    .y,
            )
        })
    };
    assert_eq!(offset(&panel, cx), -100.);
    // A file is added to the work tree, and the state is read again.
    repo.write("another.txt", "x\n");
    let status = read_status(&Git::start(None).unwrap().open(&repo.root).unwrap())
        .unwrap()
        .unwrap();
    panel.update(cx, |p, cx| {
        p.apply_status(Some(status), RunOrigin::User, cx)
    });
    cx.run_until_parked();
    assert_eq!(
        panel.read_with(cx, |p, _| p.snapshot().unwrap().counts.untracked),
        3
    );
    assert!(
        panel.read_with(cx, |p, _| p.is_open(b"folder")),
        "still open"
    );
    assert_eq!(
        panel.read_with(cx, |p, _| p.selected().map(|(l, path)| (l, path.to_vec()))),
        Some((List::Staged, b"staged-gone.txt".to_vec()))
    );
    assert_eq!(offset(&panel, cx), -100., "the scroll stays");
    assert_eq!(
        shown(&panel, cx, List::Untracked)[..2],
        ["another.txt", "folder/"]
    );
}

#[gpui::test]
fn a_refresh_follows_a_file_to_its_new_list_drops_it_when_gone_and_closes_a_gone_folder(
    cx: &mut TestAppContext,
) {
    let repo = messy("gone");
    let (panel, cx) = open_panel(cx, &repo.root);
    click(cx, row_selector(List::Untracked, 0));
    click(cx, row_selector(List::Unstaged, 0));
    repo.git(&["add", "edit.txt"]);
    std::fs::remove_dir_all(repo.root.join("folder")).unwrap();
    panel.update(cx, |p, cx| p.refresh(cx));
    cx.run_until_parked();
    // The staged file is still marked, in the list it moved to.
    assert_eq!(
        panel.read_with(cx, |p, _| p.selected().map(|(l, _)| l)),
        Some(List::Staged)
    );
    assert!(!panel.read_with(cx, |p, _| p.is_open(b"folder")));
    // Committed, it is in no list: nothing is marked.
    repo.git(&["commit", "-q", "-m", "edit"]);
    panel.update(cx, |p, cx| p.refresh(cx));
    cx.run_until_parked();
    assert!(panel.read_with(cx, |p, _| p.selected().is_none()));
}

#[gpui::test]
fn refreshes_asked_for_together_make_one_read_and_one_after_it(cx: &mut TestAppContext) {
    let repo = messy("coalesce");
    let port = Counting::new(&repo.root);
    let (panel, cx) = cx.add_visual_window(|_, cx| UncommittedPanel::new(cx));
    panel.update(cx, |p, cx| {
        p.set_port(Some(port.clone()), cx);
        p.refresh(cx);
        p.refresh(cx);
        p.refresh(cx);
        p.refresh(cx);
    });
    cx.run_until_parked();
    assert_eq!(port.statuses.load(Ordering::SeqCst), 2);
}

#[gpui::test]
fn a_read_runs_with_theorigin_asked_for_and_a_read_asked_meanwhile_is_the_users_if_any_was(
    cx: &mut TestAppContext,
) {
    use gitmedussa_core::RunOrigin::{Refresh, User};
    let repo = messy("origins");
    let port = Counting::new(&repo.root);
    let (panel, cx) = cx.add_visual_window(|_, cx| UncommittedPanel::new(cx));
    panel.update(cx, |p, cx| {
        p.set_port(Some(port.clone()), cx);
        p.refresh_as(Refresh, cx);
        p.refresh_as(Refresh, cx);
    });
    cx.run_until_parked();
    panel.update(cx, |p, cx| {
        p.refresh_as(Refresh, cx);
        p.refresh_as(User, cx);
        p.refresh_as(Refresh, cx);
    });
    cx.run_until_parked();
    assert_eq!(
        *port.origins.lock().unwrap(),
        [Refresh, Refresh, Refresh, User]
    );
}

#[gpui::test]
fn a_new_port_drops_what_the_old_one_was_still_reading(cx: &mut TestAppContext) {
    let first = messy("old");
    let second = base("new");
    let (panel, cx) = cx.add_visual_window(|_, cx| UncommittedPanel::new(cx));
    panel.update(cx, |p, cx| {
        p.set_port(Some(Arc::new(RealWorkTree::new(&first.root))), cx);
        p.refresh(cx);
        p.set_port(Some(Arc::new(RealWorkTree::new(&second.root))), cx);
    });
    cx.run_until_parked();
    assert!(panel.read_with(cx, |p, _| p.snapshot().is_none()));
    panel.update(cx, |p, cx| p.refresh(cx));
    cx.run_until_parked();
    assert!(panel.read_with(cx, |p, _| p.snapshot().unwrap().staged.is_empty()));
}

#[gpui::test]
fn the_panel_remembers_the_layout_only_until_asked_otherwise(cx: &mut TestAppContext) {
    let repo = messy("layout");
    let (panel, cx) = open_panel(cx, &repo.root);
    assert_eq!(panel.read_with(cx, |p, _| p.layout()), FileLayout::Path);
    panel.update(cx, |p, cx| p.set_layout(FileLayout::Tree, cx));
    assert_eq!(panel.read_with(cx, |p, _| p.layout()), FileLayout::Tree);
    let _ = DetailsChoices::default();
}

// ---- what the rows say -----------------------------------------------------------------------

fn counting_panel<'a>(
    cx: &'a mut TestAppContext,
    root: &Path,
) -> (
    Arc<Counting>,
    Entity<UncommittedPanel>,
    &'a mut VisualTestContext,
) {
    let port = Counting::new(root);
    let (panel, cx) = cx.add_visual_window(|_, cx| UncommittedPanel::new(cx));
    panel.update(cx, |p, cx| {
        p.set_port(Some(port.clone()), cx);
        p.refresh(cx);
    });
    cx.run_until_parked();
    (port, panel, cx)
}

fn note(
    panel: &Entity<UncommittedPanel>,
    cx: &mut VisualTestContext,
    list: List,
    n: usize,
) -> Option<String> {
    panel.read_with(cx, |p, _| p.note_text(list, n))
}

#[gpui::test]
fn the_staged_list_says_how_many_more_than_the_thousand_it_shows(cx: &mut TestAppContext) {
    let repo = base("note-staged");
    many(&repo, "staged", 1100);
    repo.git(&["add", "staged"]);
    let (_, panel, cx) = counting_panel(cx, &repo.root);
    assert_eq!(
        note(&panel, cx, List::Staged, 1000).as_deref(),
        Some("and 100 more")
    );
    assert_eq!(note(&panel, cx, List::Staged, 999), None);
    assert_eq!(note(&panel, cx, List::Staged, 1001), None);
}

#[gpui::test]
fn the_unstaged_list_says_how_many_more_than_the_thousand_it_shows(cx: &mut TestAppContext) {
    let repo = many_unstaged("note-unstaged", 1100);
    let (_, panel, cx) = counting_panel(cx, &repo.root);
    panel.read_with(cx, |p, _| {
        let s = p.snapshot().unwrap();
        assert_eq!((s.counts.unstaged, s.unstaged.len()), (1100, 1000));
    });
    assert_eq!(
        note(&panel, cx, List::Unstaged, 1000).as_deref(),
        Some("and 100 more")
    );
    assert_eq!(note(&panel, cx, List::Unstaged, 5), None);
}

#[gpui::test]
fn the_untracked_list_and_an_opened_folder_say_how_many_more(cx: &mut TestAppContext) {
    let repo = base("note-untracked");
    for i in 0..1100 {
        repo.write(&format!("loose{i:05}.txt"), "x\n");
    }
    many(&repo, "aaa-pile", 1100);
    let (port, panel, cx) = counting_panel(cx, &repo.root);
    let _ = port;
    // 1,101 entries: one folder and 1,100 files; the first 1,000 are shown.
    assert_eq!(
        note(&panel, cx, List::Untracked, 1000).as_deref(),
        Some("and 101 more")
    );
    // The folder is the first row; open it: reading, then its first thousand and a note.
    panel.update(cx, |p, cx| p.toggle_folder(b"aaa-pile", cx));
    assert_eq!(
        note(&panel, cx, List::Untracked, 1).as_deref(),
        Some("Reading the files\u{2026}")
    );
    cx.run_until_parked();
    let rows = panel.read_with(cx, |p, _| p.rows(List::Untracked).len());
    assert_eq!(rows, 1 + 1000 + 1 + 999 + 1);
    assert_eq!(
        note(&panel, cx, List::Untracked, 1001).as_deref(),
        Some("and 100 more")
    );
    assert_eq!(
        note(&panel, cx, List::Untracked, rows - 1).as_deref(),
        Some("and 101 more")
    );
}

#[gpui::test]
fn a_folder_that_could_not_be_listed_says_so_in_its_row(cx: &mut TestAppContext) {
    let repo = messy("note-failed");
    let (port, panel, cx) = counting_panel(cx, &repo.root);
    port.listing_fails.store(true, Ordering::SeqCst);
    panel.update(cx, |p, cx| p.toggle_folder(b"folder", cx));
    cx.run_until_parked();
    assert_eq!(
        note(&panel, cx, List::Untracked, 1).as_deref(),
        Some("The files could not be listed.")
    );
}

#[gpui::test]
fn the_total_and_the_filtered_line_say_one_and_many_differently(cx: &mut TestAppContext) {
    let one = base("total-one");
    one.write("edit.txt", "changed\n");
    let (_, panel, cx) = counting_panel(cx, &one.root);
    assert_eq!(panel.read_with(cx, |p, _| p.total_text()), "1 change");
    assert_eq!(panel.read_with(cx, |p, _| p.filtered_text()), None);
    let many = messy("total-many");
    let (_, panel, cx) = counting_panel(cx, &many.root);
    assert_eq!(panel.read_with(cx, |p, _| p.total_text()), "6 changes");

    let single = filtered_with("filtered-one", &["big.bin"], None);
    let (_, panel, cx) = counting_panel(cx, &single.root);
    assert_eq!(
        panel.read_with(cx, |p, _| p.filtered_text()).as_deref(),
        Some("1 filtered file could not be checked")
    );
    let two = filtered_with("filtered-two", &["big.bin", "bigger.bin"], None);
    let (_, panel, cx) = counting_panel(cx, &two.root);
    assert_eq!(
        panel.read_with(cx, |p, _| p.filtered_text()).as_deref(),
        Some("2 filtered files could not be checked")
    );
}

#[gpui::test]
fn each_kind_of_file_has_its_own_glyph_and_a_conflict_its_label(cx: &mut TestAppContext) {
    let repo = messy("marks");
    let (_, panel, cx) = counting_panel(cx, &repo.root);
    let mark = |list, n| panel.read_with(cx, |p, _| p.row_mark(list, n));
    assert_eq!(mark(List::Staged, 0), Some(Mark::Added));
    assert_eq!(mark(List::Staged, 1), Some(Mark::Deleted));
    assert_eq!(mark(List::Unstaged, 0), Some(Mark::Modified));
    assert_eq!(mark(List::Unstaged, 1), Some(Mark::Deleted));
    assert_eq!(mark(List::Untracked, 1), Some(Mark::Untracked));
    assert_eq!(mark(List::Untracked, 0), None, "a folder has none");

    let conflict = conflicted("marks-conflict");
    let (_, panel, cx) = counting_panel(cx, &conflict.root);
    assert_eq!(
        panel.read_with(cx, |p, _| p.row_mark(List::Unstaged, 0)),
        Some(Mark::Conflict)
    );
    assert_eq!(
        panel.read_with(cx, |p, _| p.row_note(List::Unstaged, 0)),
        Some("conflict")
    );
    assert_eq!(
        panel.read_with(cx, |p, _| p.row_note(List::Staged, 0)),
        None
    );
}

// ---- a read that fails, and what a refresh keeps -----------------------------------------------

#[gpui::test]
fn a_failed_read_keeps_what_is_shown_and_says_so_through_an_event(cx: &mut TestAppContext) {
    let repo = messy("read-fails");
    let (port, panel, cx) = counting_panel(cx, &repo.root);
    let failures = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&failures);
    let applied = Rc::new(RefCell::new(0usize));
    let counter = Rc::clone(&applied);
    let subscriptions = cx.update(|_, cx| {
        (
            cx.subscribe(&panel, move |_, event: &StatusFailed, _| {
                sink.borrow_mut().push(event.clone())
            }),
            cx.subscribe(&panel, move |_, _: &gitmedussa::StatusApplied, _| {
                *counter.borrow_mut() += 1
            }),
        )
    });
    let before = *applied.borrow();
    port.status_fails.store(true, Ordering::SeqCst);
    panel.update(cx, |p, cx| p.refresh(cx));
    cx.run_until_parked();
    assert_eq!(*failures.borrow(), [StatusFailed(Error::GitNotFound)]);
    assert_eq!(*applied.borrow(), before, "nothing was applied");
    assert!(
        panel.read_with(cx, |p, _| p.summary().is_some()),
        "the state stays"
    );
    assert_eq!(shown(&panel, cx, List::Unstaged), ["edit.txt", "gone.txt"]);
    // And once reads work again, the state is replaced.
    port.status_fails.store(false, Ordering::SeqCst);
    repo.git(&["add", "-A"]);
    panel.update(cx, |p, cx| p.refresh(cx));
    cx.run_until_parked();
    assert_eq!(shown(&panel, cx, List::Unstaged), Vec::<String>::new());
    drop(subscriptions);
}

#[gpui::test]
fn open_folders_are_listed_again_once_not_once_per_refresh(cx: &mut TestAppContext) {
    let repo = messy("relist");
    let (port, panel, cx) = counting_panel(cx, &repo.root);
    panel.update(cx, |p, cx| p.toggle_folder(b"folder", cx));
    cx.run_until_parked();
    assert_eq!(port.listings.load(Ordering::SeqCst), 1);
    // Four refreshes at once while the first listing of the new state is in flight: the folder
    // is listed once more for all of them, not once for each.
    let status = |repo: &Repo| {
        read_status(&Git::start(None).unwrap().open(&repo.root).unwrap())
            .unwrap()
            .unwrap()
    };
    for _ in 0..4 {
        let status = status(&repo);
        panel.update(cx, |p, cx| {
            p.apply_status(Some(status), RunOrigin::User, cx)
        });
    }
    cx.run_until_parked();
    assert_eq!(
        port.listings.load(Ordering::SeqCst),
        3,
        "one in flight, one after it"
    );
}

#[gpui::test]
fn a_folder_listed_again_for_the_user_and_a_refresh_is_listed_as_the_users(
    cx: &mut TestAppContext,
) {
    let repo = messy("relist-origin");
    let (port, panel, cx) = counting_panel(cx, &repo.root);
    panel.update(cx, |p, cx| p.toggle_folder(b"folder", cx));
    cx.run_until_parked();
    let status = |repo: &Repo| {
        read_status(&Git::start(None).unwrap().open(&repo.root).unwrap())
            .unwrap()
            .unwrap()
    };
    port.listing_origins.lock().unwrap().clear();
    // A refresh's state: its listing starts. Another refresh's, the user's and a third
    // refresh's come while it is in flight: the one listing after it is the user's.
    for origin in [
        RunOrigin::Refresh,
        RunOrigin::Refresh,
        RunOrigin::User,
        RunOrigin::Refresh,
    ] {
        let status = status(&repo);
        panel.update(cx, |p, cx| p.apply_status(Some(status), origin, cx));
    }
    cx.run_until_parked();
    assert_eq!(
        *port.listing_origins.lock().unwrap(),
        [RunOrigin::Refresh, RunOrigin::User]
    );
}

#[gpui::test]
fn a_stopped_status_read_says_so_keeps_the_state_and_is_forgotten_by_the_next_read(
    cx: &mut TestAppContext,
) {
    let repo = messy("read-stopped");
    let (port, panel, cx) = counting_panel(cx, &repo.root);
    let failures = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&failures);
    let _subscription = cx.update(|_, cx| {
        cx.subscribe(&panel, move |_, event: &StatusFailed, _| {
            sink.borrow_mut().push(event.clone())
        })
    });
    assert!(!panel.read_with(cx, |p, _| p.stopped()));
    port.status_stops.store(true, Ordering::SeqCst);
    panel.update(cx, |p, cx| p.refresh(cx));
    cx.run_until_parked();
    assert_eq!(failures.borrow().len(), 1, "the owner is told");
    assert!(panel.read_with(cx, |p, _| p.stopped()), "the panel says so");
    assert!(cx.debug_bounds("uncommitted-stopped").is_some());
    assert_eq!(shown(&panel, cx, List::Unstaged), ["edit.txt", "gone.txt"]);
    port.status_stops.store(false, Ordering::SeqCst);
    panel.update(cx, |p, cx| p.refresh(cx));
    cx.run_until_parked();
    assert!(!panel.read_with(cx, |p, _| p.stopped()));
    assert!(cx.debug_bounds("uncommitted-stopped").is_none());
}

/// The real port reads the refs with the same runs as the history load: the refresh's refs-only
/// read of a catch-up.
#[test]
fn the_real_port_reads_the_refs() {
    let repo = base("port-refs");
    git(&repo.root, &["branch", "topic"]);
    let read = RealWorkTree::new(&repo.root).read_refs(gitmedussa_core::RunOrigin::User);
    assert!(read.is_ok(), "{read:?}");
    let mut names: Vec<String> = read.unwrap().into_iter().map(|r| r.name).collect();
    names.sort();
    assert_eq!(names, ["main", "topic"]);
}

/// A status read that finds what is shown redraws nothing, and says it found no change; a
/// different one is applied and says so.
#[gpui::test]
fn an_unchanged_status_redraws_nothing(cx: &mut TestAppContext) {
    let repo = messy("same-status");
    let (panel, cx) = open_panel(cx, &repo.root);
    let notified = Rc::new(RefCell::new(0usize));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let (n, c) = (Rc::clone(&notified), Rc::clone(&changes));
    let _subscriptions = cx.update(|_, cx| {
        (
            cx.observe(&panel, move |_, _| *n.borrow_mut() += 1),
            cx.subscribe(&panel, move |_, event: &gitmedussa::StatusApplied, _| {
                c.borrow_mut().push(event.changed)
            }),
        )
    });
    panel.update(cx, |p, cx| p.refresh(cx));
    cx.run_until_parked();
    assert_eq!(*notified.borrow(), 0, "nothing to redraw");
    assert_eq!(*changes.borrow(), [false]);
    repo.write("brand-new.txt", "new\n");
    panel.update(cx, |p, cx| p.refresh(cx));
    cx.run_until_parked();
    assert!(*notified.borrow() > 0);
    assert_eq!(*changes.borrow(), [false, true]);
}

/// The real port reads the stash record as the load does, for the same catch-up.
#[test]
fn the_real_port_reads_the_stash_record() {
    let repo = base("port-stash-record");
    let port = RealWorkTree::new(&repo.root);
    assert_eq!(
        port.read_stash_record(RunOrigin::User).ok(),
        Some(Vec::new())
    );
    repo.write("edit.txt", "changed\n");
    git(&repo.root, &["stash", "push", "-q"]);
    let read = port.read_stash_record(RunOrigin::User);
    assert!(read.as_ref().is_ok_and(|r| r.len() == 1), "{read:?}");
}
