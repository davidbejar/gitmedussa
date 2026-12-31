//! The commit details panel on GPUI's test platform: what it draws for a commit, as the
//! worker's replies arrive, and what it tells its owner when the user clicks.

#[path = "common/visual.rs"]
mod visual;

use crate::visual::{AddVisualWindow as _, VisualTestContext};
use gitmedussa::{
    details_format, CommitDetailsPanel, CommitSummary, FileSelected, ParentLink, ParentSelected,
};
use gitmedussa_core::{
    changed_files_from_output, CommitObject, DetailsEvent, DetailsReply, FileListing, ObjectId,
    Signature,
};
use gpui::Platform as _;
use gpui::{
    div, prelude::*, px, Bounds, Entity, IntoElement, Modifiers, Pixels, Render, TestAppContext,
    Window,
};
use std::cell::RefCell;
use std::rc::Rc;

const NOW: i64 = 1_700_000_000 + 2 * 3600;
const PANEL_W: f32 = 380.;
const PANEL_H: f32 = 760.;

/// Hosts the panel at the right panel's default width.
struct Host(Entity<CommitDetailsPanel>);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "host".into())
            .flex()
            .flex_col()
            .w(px(PANEL_W))
            .h(px(PANEL_H))
            .child(self.0.clone())
    }
}

fn open(cx: &mut TestAppContext) -> (Entity<CommitDetailsPanel>, &mut VisualTestContext) {
    let panel_slot = Rc::new(RefCell::new(None));
    let slot = Rc::clone(&panel_slot);
    let (_host, cx) = cx.add_visual_window(move |_, cx| {
        let panel = cx.new(CommitDetailsPanel::new);
        *slot.borrow_mut() = Some(panel.clone());
        Host(panel)
    });
    let panel = panel_slot.borrow_mut().take().unwrap();
    cx.run_until_parked();
    (panel, cx)
}

fn oid(n: u8) -> ObjectId {
    ObjectId::from_bytes([n; 20])
}

fn summary(parents: &[(u8, Option<u32>)]) -> CommitSummary {
    CommitSummary {
        row: 5,
        id: ObjectId::from_hex("0123456789abcdef0123456789abcdef01234567").unwrap(),
        parents: parents
            .iter()
            .map(|&(n, row)| ParentLink {
                id: oid(n),
                row,
                subject: row.map(|_| "Parent subject".into()),
            })
            .collect(),
        author_name: "Maya Okafor".into(),
        author_email: "maya.okafor@example.org".into(),
        author_time: 1_700_000_000,
        author_utc_offset_minutes: 330,
        subject: "Replay queued writes when the socket reconnects".into(),
        is_stash: false,
        lane_color: 2,
        scanned_rows: 10,
    }
}

fn show(
    panel: &Entity<CommitDetailsPanel>,
    cx: &mut VisualTestContext,
    s: CommitSummary,
    generation: u64,
) {
    panel.update(cx, |p, cx| p.show(s, generation, NOW, cx));
    cx.run_until_parked();
}

fn apply(
    panel: &Entity<CommitDetailsPanel>,
    cx: &mut VisualTestContext,
    generation: u64,
    reply: DetailsReply,
) {
    panel.update(cx, |p, cx| p.apply(DetailsEvent { generation, reply }, cx));
    cx.run_until_parked();
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
}

fn drawn(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

fn object(body: &str) -> CommitObject {
    CommitObject {
        subject: "Replay queued writes when the socket reconnects".into(),
        body: body.into(),
        ..CommitObject::default()
    }
}

type Seen<T> = Rc<RefCell<Vec<T>>>;

fn clicks(
    panel: &Entity<CommitDetailsPanel>,
    cx: &mut VisualTestContext,
) -> (Seen<ParentSelected>, Seen<FileSelected>) {
    let parents = Rc::new(RefCell::new(Vec::new()));
    let files = Rc::new(RefCell::new(Vec::new()));
    let (p, f) = (Rc::clone(&parents), Rc::clone(&files));
    cx.update(|_, app| {
        app.subscribe(panel, move |_, e: &ParentSelected, _| {
            p.borrow_mut().push(*e)
        })
        .detach();
        app.subscribe(panel, move |_, e: &FileSelected, _| {
            f.borrow_mut().push(e.clone())
        })
        .detach();
    });
    (parents, files)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = bounds(cx, selector).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn record(old: &str, new: &str, status: &str, path: &str) -> Vec<u8> {
    format!(
        ":{old} {new} {} {} {status}\0{path}\0",
        "1".repeat(40),
        "2".repeat(40)
    )
    .into_bytes()
}

fn some_files(counts: bool) -> FileListing {
    let mut raw = record("100644", "100644", "M", "src/sync/socket.ts");
    raw.extend(record("000000", "100644", "A", "src/sync/backoff.ts"));
    let numstat =
        counts.then_some(&b"3\t1\tsrc/sync/socket.ts\x0012\t0\tsrc/sync/backoff.ts\x00"[..]);
    FileListing::new(changed_files_from_output(&raw, numstat).unwrap())
}

// ---- nothing selected, and the top of a selected commit -------------------------------------

#[gpui::test]
fn with_nothing_selected_the_panel_is_what_the_right_panel_was(cx: &mut TestAppContext) {
    let (_panel, cx) = open(cx);
    assert!(drawn(cx, "staging-form"));
    assert!(!drawn(cx, "details-kind"));
}

#[gpui::test]
fn selecting_a_commit_replaces_the_idle_content_at_once(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 1);
    assert!(!drawn(cx, "staging-form"));
    for selector in [
        "details-kind",
        "details-short-sha",
        "details-relative-date",
        "details-summary",
    ] {
        assert!(drawn(cx, selector), "{selector}");
    }
    let texts = panel.read_with(cx, |p, _| p.texts().cloned()).unwrap();
    assert_eq!(texts.kind, "Commit");
    assert_eq!(texts.short_id, "0123456");
    assert_eq!(texts.relative, "2 hours ago");
}

#[gpui::test]
fn clearing_brings_the_idle_content_back(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 1);
    panel.update(cx, |p, cx| p.clear(cx));
    cx.run_until_parked();
    assert!(drawn(cx, "staging-form"));
    assert!(!drawn(cx, "details-kind"));
    assert!(panel.read_with(cx, |p, _| p.shown().is_none() && p.texts().is_none()));
}

#[gpui::test]
fn a_merge_says_merge_commit_and_a_stash_says_stash(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, None), (2, None)]), 1);
    assert_eq!(
        panel.read_with(cx, |p, _| p.texts().unwrap().kind),
        "Merge commit"
    );
    let mut stash = summary(&[(1, None), (2, None)]);
    stash.is_stash = true;
    show(&panel, cx, stash, 2);
    assert_eq!(panel.read_with(cx, |p, _| p.texts().unwrap().kind), "Stash");
}

#[gpui::test]
fn the_date_sits_at_the_right_edge_and_the_kind_at_the_left(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 1);
    let host = bounds(cx, "host");
    // The header keeps 36 points clear on its right for the arrow that collapses the panel.
    let end = host.right() - bounds(cx, "details-relative-date").right();
    assert!((end - px(gitmedussa::HEADER_END)).abs() < px(1.), "{end:?}");
    assert!(bounds(cx, "details-kind").left() - host.left() < px(17.));
    assert_eq!(bounds(cx, "details-header").size.height, px(44.));
}

// ---- author and message -----------------------------------------------------------------------

#[gpui::test]
fn the_author_has_an_avatar_with_initials_a_name_and_an_email(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 1);
    let avatar = bounds(cx, "details-avatar");
    assert_eq!((avatar.size.width, avatar.size.height), (px(44.), px(44.)));
    assert_eq!(
        panel.read_with(cx, |p, _| p.texts().unwrap().initials.clone()),
        "MO"
    );
    assert!(drawn(cx, "details-author-name"));
    assert!(drawn(cx, "details-author-email"));
    assert!(drawn(cx, "details-avatar-ring"));
}

#[gpui::test]
fn the_summary_is_there_at_once_and_the_body_comes_with_the_object(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 1);
    assert!(drawn(cx, "details-summary"));
    assert!(!drawn(cx, "details-body"));
    let summary_box = bounds(cx, "details-message");
    apply(
        &panel,
        cx,
        1,
        DetailsReply::Commit(Ok(object(
            "Pending mutations are flushed in order.\nWrites rejected with 409 are rebased.",
        ))),
    );
    assert!(drawn(cx, "details-body"));
    assert!(bounds(cx, "details-message").size.height > summary_box.size.height);
    assert_eq!(
        bounds(cx, "details-message").top(),
        summary_box.top(),
        "nothing above moved"
    );
}

#[gpui::test]
fn a_commit_without_a_body_draws_no_body(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 1);
    apply(&panel, cx, 1, DetailsReply::Commit(Ok(object(""))));
    assert!(!drawn(cx, "details-body"));
}

#[gpui::test]
fn a_cut_or_lossy_message_says_so(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 1);
    apply(&panel, cx, 1, DetailsReply::Commit(Ok(object("Body"))));
    assert!(!drawn(cx, "details-message-note"));
    let cut = CommitObject {
        truncated: true,
        ..object("Body")
    };
    apply(&panel, cx, 1, DetailsReply::Commit(Ok(cut)));
    assert!(drawn(cx, "details-message-note"));
    let other = CommitObject {
        encoding: gitmedussa_core::MessageEncoding::Other("Shift_JIS".into()),
        lossy: true,
        ..object("Body")
    };
    apply(&panel, cx, 1, DetailsReply::Commit(Ok(other)));
    assert!(drawn(cx, "details-message-note"));
}

#[gpui::test]
fn a_commit_that_cannot_be_read_says_so_quietly_and_keeps_the_summary(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 1);
    apply(
        &panel,
        cx,
        1,
        DetailsReply::Commit(Err(gitmedussa_core::Error::malformed_output(
            "git cat-file",
            "gone",
        ))),
    );
    assert!(drawn(cx, "details-summary"));
    assert!(drawn(cx, "details-message-note"));
    assert!(!drawn(cx, "details-body"));
}

#[gpui::test]
fn a_cancelled_reply_shows_nothing(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 1);
    apply(
        &panel,
        cx,
        1,
        DetailsReply::Commit(Err(gitmedussa_core::Error::cancelled("git cat-file"))),
    );
    assert!(!drawn(cx, "details-message-note"));
}

#[gpui::test]
fn a_stale_reply_changes_nothing(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 2);
    apply(&panel, cx, 1, DetailsReply::Commit(Ok(object("Old body"))));
    assert!(!drawn(cx, "details-body"));
}

#[gpui::test]
fn a_long_message_scrolls_inside_the_panel_and_leaves_room_for_the_files(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 1);
    let long: String = (0..200)
        .map(|n| format!("Line {n} of a very long message\n"))
        .collect();
    apply(&panel, cx, 1, DetailsReply::Commit(Ok(object(&long))));
    let top = bounds(cx, "details-top");
    assert!(
        top.size.height <= px(PANEL_H - 150.),
        "{:?}",
        top.size.height
    );
    let host = bounds(cx, "host");
    assert!(bounds(cx, "details-counts").bottom() <= host.bottom());
    assert!(drawn(cx, "details-files-area"));
    assert!(bounds(cx, "details-files-area").size.height >= px(149.5));
}

// ---- the grid: id, parents, author, date, committer ------------------------------------------------------

#[gpui::test]
fn the_full_id_can_be_copied(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 1);
    assert!(drawn(cx, "details-sha"));
    click(cx, "details-copy-sha");
    let copied = cx
        .platform()
        .read_clipboard(gpui::ClipboardKind::Standard)
        .and_then(|c| c.text());
    assert_eq!(
        copied.as_deref(),
        Some("0123456789abcdef0123456789abcdef01234567")
    );
}

#[gpui::test]
fn a_loaded_parent_is_a_link_that_says_which_row_to_select(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    let (parents, _) = clicks(&panel, cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 1);
    assert_eq!(
        panel.read_with(cx, |p, _| p.texts().unwrap().parent_label),
        "Parent"
    );
    click(cx, "details-parent-0");
    assert_eq!(*parents.borrow(), [ParentSelected { id: oid(1), row: 6 }]);
}

#[gpui::test]
fn a_parent_that_is_not_loaded_is_plain_text_and_does_nothing(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    let (parents, _) = clicks(&panel, cx);
    show(&panel, cx, summary(&[(1, Some(6)), (2, None)]), 1);
    assert_eq!(
        panel.read_with(cx, |p, _| p.texts().unwrap().parent_label),
        "Parents"
    );
    assert!(drawn(cx, "details-parent-0"));
    assert!(!drawn(cx, "details-parent-1"), "no link");
    assert!(drawn(cx, "details-parent-text-1"));
    click(cx, "details-parent-text-1");
    assert!(parents.borrow().is_empty());
}

#[gpui::test]
fn a_root_commit_says_it_has_no_parent(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[]), 1);
    assert!(drawn(cx, "details-parent-none"));
}

#[gpui::test]
fn a_parent_found_later_becomes_a_link(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    let (parents, _) = clicks(&panel, cx);
    show(&panel, cx, summary(&[(1, None)]), 1);
    assert!(!drawn(cx, "details-parent-0"));
    panel.update(cx, |p, cx| {
        p.update_parents(
            |summary| {
                summary.parents[0].row = Some(9);
                true
            },
            cx,
        )
    });
    cx.run_until_parked();
    click(cx, "details-parent-0");
    assert_eq!(*parents.borrow(), [ParentSelected { id: oid(1), row: 9 }]);
}

#[gpui::test]
fn the_author_and_the_long_date_are_listed(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 1);
    assert!(drawn(cx, "details-author"));
    assert!(drawn(cx, "details-date"));
    assert_eq!(
        panel.read_with(cx, |p, _| p.texts().unwrap().long_date.clone()),
        "Wednesday, Nov 15, 2023 at 03:43"
    );
    assert!(!drawn(cx, "details-committer"));
}

#[gpui::test]
fn a_committer_who_is_not_the_author_gets_a_row(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 1);
    let who = |name: &str| Signature {
        name: name.into(),
        email: "x@example.org".into(),
        time: 1_700_000_000,
        utc_offset_minutes: 0,
    };
    let c = CommitObject {
        author: Some(who("Maya Okafor")),
        committer: Some(who("Grace Hopper")),
        ..object("")
    };
    apply(&panel, cx, 1, DetailsReply::Commit(Ok(c)));
    assert!(drawn(cx, "details-committer"));
}

#[gpui::test]
fn nothing_is_wider_than_the_panel(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    let mut s = summary(&[(1, Some(6)), (2, Some(7))]);
    s.author_email =
        "an.extremely.long.email.address.that.does.not.fit@a-very-long-domain-name.example.org"
            .into();
    s.subject =
        "A very long subject line that goes on and on and on and on and on and on and on".into();
    show(&panel, cx, s, 1);
    apply(
        &panel,
        cx,
        1,
        DetailsReply::Commit(Ok(object(&"word ".repeat(200)))),
    );
    let host = bounds(cx, "host");
    for selector in [
        "details-header",
        "details-author-email",
        "details-message",
        "details-body",
        "details-sha",
        "details-parent-0",
        "details-parent-1",
        "details-date",
        "details-counts",
    ] {
        let b = bounds(cx, selector);
        assert!(
            b.right() <= host.right() + px(0.5),
            "{selector} sticks out: {:?}",
            b
        );
        assert!(b.left() >= host.left() - px(0.5), "{selector}");
    }
    let _ = details_format::kind_label(1, false);
}

// ---- the counts line ---------------------------------------------------------------------------------

#[gpui::test]
fn the_counts_line_is_there_at_once_and_fills_in_with_the_list(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 1);
    assert!(drawn(cx, "details-counts"));
    let before = bounds(cx, "details-counts");
    apply(&panel, cx, 1, DetailsReply::Files(some_files(false)));
    assert_eq!(
        bounds(cx, "details-counts"),
        before,
        "no jump when the list arrives"
    );
    assert!(drawn(cx, "details-count-added"));
    assert!(drawn(cx, "details-count-modified"));
    assert!(drawn(cx, "details-count-deleted"));
    assert!(!drawn(cx, "details-count-renamed"));
}

// ---- the file list -------------------------------------------------------------------------------------

use gitmedussa::{FileLayout, Files};
use gitmedussa_core::ChangeStatus;

fn many_files(n: usize, counts: bool) -> FileListing {
    let mut raw = Vec::new();
    let mut numstat = Vec::new();
    for i in 0..n {
        let path = format!("dir{:03}/file{i:05}.rs", i / 100);
        raw.extend(record("100644", "100644", "M", &path));
        numstat.extend(format!("1\t2\t{path}\0").into_bytes());
    }
    let numstat = counts.then_some(&numstat[..]);
    FileListing::new(changed_files_from_output(&raw, numstat).unwrap())
}

fn with_files(
    panel: &Entity<CommitDetailsPanel>,
    cx: &mut VisualTestContext,
    listing: FileListing,
) {
    show(panel, cx, summary(&[(1, Some(6))]), 1);
    apply(panel, cx, 1, DetailsReply::Files(listing));
}

fn row(i: usize) -> &'static str {
    Box::leak(format!("details-row-{i}").into_boxed_str())
}

#[gpui::test]
fn the_files_are_listed_in_28_pixel_rows_in_git_order(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    with_files(&panel, cx, some_files(false));
    let (first, second) = (bounds(cx, row(0)), bounds(cx, row(1)));
    assert_eq!(first.size.height, px(28.));
    assert_eq!(second.top(), first.bottom());
    assert!(first.right() <= bounds(cx, "host").right() + px(0.5));
    assert!(!drawn(cx, row(2)));
    assert!(drawn(cx, "details-glyph-0"));
    assert_eq!(
        first.size.width,
        px(PANEL_W),
        "a row takes the width of the panel"
    );
}

#[gpui::test]
fn a_pending_count_is_an_ellipsis_and_the_final_list_fills_in_without_moving_rows(
    cx: &mut TestAppContext,
) {
    let (panel, cx) = open(cx);
    with_files(&panel, cx, some_files(false));
    assert!(drawn(cx, "details-badge-pending-0"));
    assert!(!drawn(cx, "details-badge-lines-0"));
    let before = bounds(cx, row(0));
    apply(&panel, cx, 1, DetailsReply::FilesFinal(some_files(true)));
    assert!(drawn(cx, "details-badge-lines-0"));
    assert!(!drawn(cx, "details-badge-pending-0"));
    assert_eq!(bounds(cx, row(0)), before);
}

#[gpui::test]
fn a_commit_of_twenty_thousand_files_draws_only_the_rows_in_view(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    with_files(&panel, cx, many_files(20_000, true));
    assert!(drawn(cx, row(0)));
    assert!(!drawn(cx, row(60)), "only the rows in view are drawn");
    assert!(!drawn(cx, row(19_999)));
    let drawn_rows = (0..60).filter(|&i| drawn(cx, row(i))).count();
    assert!((5..=40).contains(&drawn_rows), "{drawn_rows}");
}

#[gpui::test]
fn clicking_a_file_marks_it_and_tells_the_owner_everything_about_it(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    let (_, files) = clicks(&panel, cx);
    with_files(&panel, cx, some_files(true));
    assert!(!drawn(cx, "details-row-selected"));
    click(cx, row(1));
    let events = files.borrow();
    assert_eq!(events.len(), 1);
    let e = &events[0];
    assert_eq!(e.index, 1);
    assert_eq!(e.path, b"src/sync/backoff.ts");
    assert_eq!(e.status, ChangeStatus::Added);
    assert_eq!(e.old_blob, None);
    assert_eq!(e.new_blob, Some(ObjectId::from_bytes([0x22; 20])));
    assert_eq!((e.old_mode, e.new_mode), (0, 0o100644));
    assert_eq!(
        e.commit,
        ObjectId::from_hex("0123456789abcdef0123456789abcdef01234567").unwrap()
    );
    assert_eq!(e.first_parent, Some(oid(1)));
    assert_eq!(e.generation, 1);
    drop(events);
    let marked = bounds(cx, "details-row-selected");
    assert_eq!(marked, bounds(cx, row(1)));
    assert_eq!(
        panel.read_with(cx, |p, _| p.shown().unwrap().selected_file),
        Some(1)
    );
}

#[gpui::test]
fn the_marked_file_stays_marked_when_the_counts_arrive_and_across_the_views(
    cx: &mut TestAppContext,
) {
    let (panel, cx) = open(cx);
    with_files(&panel, cx, some_files(false));
    click(cx, row(1));
    apply(&panel, cx, 1, DetailsReply::FilesFinal(some_files(true)));
    assert_eq!(bounds(cx, "details-row-selected"), bounds(cx, row(1)));
    click(cx, "details-layout-tree");
    assert!(drawn(cx, "details-row-selected"));
    assert_eq!(
        panel.read_with(cx, |p, _| p.shown().unwrap().selected_file),
        Some(1)
    );
}

#[gpui::test]
fn a_new_commit_starts_with_no_file_marked(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    with_files(&panel, cx, some_files(false));
    click(cx, row(0));
    with_files(&panel, cx, some_files(false));
    assert!(!drawn(cx, "details-row-selected"));
}

#[gpui::test]
fn the_tree_view_lists_directories_and_files_and_the_choice_is_remembered(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    with_files(&panel, cx, some_files(true));
    assert_eq!(
        panel.read_with(cx, |p, _| p.choices().file_layout),
        FileLayout::Path
    );
    assert!(drawn(cx, "details-layout-path") && drawn(cx, "details-layout-tree"));
    click(cx, "details-layout-tree");
    assert_eq!(
        panel.read_with(cx, |p, _| p.choices().file_layout),
        FileLayout::Tree
    );
    // [src/sync] backoff.ts socket.ts
    assert!(drawn(cx, "details-folder-0"));
    assert!(drawn(cx, row(1)) && drawn(cx, row(2)));
    assert!(!drawn(cx, "details-folder-1"));
    // The choice survives the panel being cleared (a repository closed) and a new commit.
    panel.update(cx, |p, cx| p.clear(cx));
    with_files(&panel, cx, some_files(true));
    assert!(drawn(cx, "details-folder-0"));
    click(cx, "details-layout-path");
    assert_eq!(
        panel.read_with(cx, |p, _| p.choices().file_layout),
        FileLayout::Path
    );
    assert!(!drawn(cx, "details-folder-0"));
}

#[gpui::test]
fn clicking_a_directory_does_nothing(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    let (_, files) = clicks(&panel, cx);
    with_files(&panel, cx, some_files(true));
    click(cx, "details-layout-tree");
    click(cx, "details-folder-0");
    assert!(files.borrow().is_empty());
    assert!(!drawn(cx, "details-row-selected"));
}

#[gpui::test]
fn the_list_comes_back_to_the_top_for_a_new_commit(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    with_files(&panel, cx, many_files(5_000, true));
    let at = bounds(cx, row(0)).center();
    cx.simulate_event(gpui::ScrollEvent {
        position: at,
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-28. * 300.))),
        modifiers: Modifiers::none(),
        touch_phase: gpui::TouchPhase::Moved,
        source: gpui::ScrollSource::Pointer,
    });
    cx.run_until_parked();
    assert!(!drawn(cx, row(0)), "scrolled away");
    with_files(&panel, cx, many_files(5_000, true));
    assert!(drawn(cx, row(0)));
}

#[gpui::test]
fn files_that_could_not_be_listed_say_so_quietly_and_cancelled_says_nothing(
    cx: &mut TestAppContext,
) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 1);
    assert!(drawn(cx, "details-files-loading"));
    apply(
        &panel,
        cx,
        1,
        DetailsReply::FilesFailed(gitmedussa_core::Error::cancelled("git diff-tree")),
    );
    assert!(!drawn(cx, "details-files-note"));
    assert!(drawn(cx, "details-files-loading"));
    apply(
        &panel,
        cx,
        1,
        DetailsReply::FilesFailed(gitmedussa_core::Error::malformed_output(
            "git diff-tree",
            "broken",
        )),
    );
    assert!(drawn(cx, "details-files-note"));
    assert!(!drawn(cx, "details-files-loading"));
    assert!(matches!(
        panel.read_with(cx, |p, _| p.shown().unwrap().files.clone()),
        Files::Failed(_)
    ));
}

#[gpui::test]
fn a_commit_with_no_files_says_so(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    with_files(
        &panel,
        cx,
        FileListing::new(changed_files_from_output(b"", None).unwrap()),
    );
    assert!(drawn(cx, "details-files-note"));
    assert!(!drawn(cx, row(0)));
}

#[gpui::test]
fn a_very_long_path_stays_inside_its_row(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    let path = format!("{}/{}", "directory".repeat(30), "file-name".repeat(20));
    let raw = format!(
        ":100644 100644 {} {} R090\0{path}\0{path}-renamed\0",
        "1".repeat(40),
        "2".repeat(40)
    )
    .into_bytes();
    let listing = FileListing::new(changed_files_from_output(&raw, None).unwrap());
    with_files(&panel, cx, listing);
    let host = bounds(cx, "host");
    let row = bounds(cx, row(0));
    assert!(row.right() <= host.right() + px(0.5));
    assert!(
        drawn(cx, "details-badge-pending-0"),
        "the badge is not pushed out of the row"
    );
    assert!(bounds(cx, "details-badge-pending-0").right() <= host.right());
}

#[gpui::test]
fn in_a_narrow_row_the_directory_gives_way_and_the_name_stays_whole(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    let path = format!("{}/lib.rs", "very-long-directory-name/".repeat(12));
    let raw = record("100644", "100644", "M", &path);
    with_files(
        &panel,
        cx,
        FileListing::new(changed_files_from_output(&raw, None).unwrap()),
    );
    let row = bounds(cx, row(0));
    let name = bounds(cx, "details-file-name-0");
    let badge = bounds(cx, "details-badge-pending-0");
    assert!(
        name.right() <= badge.left(),
        "name {name:?} badge {badge:?}"
    );
    assert!(name.left() >= row.left());
    assert!(
        name.size.width < px(120.),
        "the name is `lib.rs`, not the whole path: {name:?}"
    );
    let dir = bounds(cx, "details-file-dir-0");
    assert!(
        dir.right() <= name.left() + px(0.5),
        "the directory ends where the name starts"
    );
}

#[gpui::test]
fn the_counts_wrap_instead_of_sticking_out_with_big_numbers_and_renames(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    show(&panel, cx, summary(&[(1, Some(6))]), 1);
    let mut raw = Vec::new();
    for i in 0..12_345 {
        raw.extend(record("000000", "100644", "A", &format!("a/{i}")));
    }
    for i in 0..23_456 {
        raw.extend(record("100644", "100644", "M", &format!("m/{i}")));
    }
    for i in 0..34_567 {
        raw.extend(record("100644", "000000", "D", &format!("d/{i}")));
    }
    for i in 0..45_678 {
        raw.extend(
            format!(
                ":100644 100644 {} {} R090\0o/{i}\0n/{i}\0",
                "1".repeat(40),
                "2".repeat(40)
            )
            .into_bytes(),
        );
    }
    let listing = FileListing::new(changed_files_from_output(&raw, None).unwrap());
    apply(&panel, cx, 1, DetailsReply::Files(listing));
    let host = bounds(cx, "host");
    for selector in [
        "details-counts",
        "details-count-added",
        "details-count-modified",
        "details-count-deleted",
        "details-count-renamed",
    ] {
        let b = bounds(cx, selector);
        assert!(b.right() <= host.right() + px(0.5), "{selector}: {b:?}");
    }
    assert!(drawn(cx, "details-files-area"));
    assert!(bounds(cx, "details-files-area").size.height >= px(149.5));
}
