//! What the application wires to its window once it is open (`opened`, given to
//! `open_main_window_with_options`), on GPUI's test platform. GPUI opens a window in a task of its
//! own; the wiring must run in that same task, right after the window's first draw, so start-up
//! gets no extra turn of the main thread's queue between the open and the wiring.

mod common;
#[path = "common/visual.rs"]
mod visual;

use gitmedussa::{open_main_window_with_options, MainView, Session, StartState};
use gpui::{TestAppContext, WindowHandle};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn loader() -> gitmedussa::StartLoad {
    Rc::new(|_, _| Session::injected().1)
}

/// What `opened` saw when it ran.
#[derive(Debug, Clone, PartialEq)]
struct Seen {
    /// The window it was given is the one the open returned.
    window: WindowHandle<MainView>,
    /// The window could be updated, and it had already painted a frame.
    drawn: bool,
}

#[gpui::test]
fn the_wiring_runs_in_the_open_s_own_task_after_its_first_draw(cx: &mut TestAppContext) {
    cx.update(gitmedussa::bind_graph_keys);
    let seen: Rc<RefCell<Vec<Seen>>> = Rc::default();
    let record = seen.clone();
    let open = cx.update(|cx| {
        open_main_window_with_options(
            StartState::Welcome,
            None,
            loader(),
            |_, _| {},
            move |window, cx| {
                let drawn = window
                    .update(cx, |_, window, _| !window.painted_quads().is_empty())
                    .unwrap_or(false);
                record.borrow_mut().push(Seen { window, drawn });
            },
            cx,
        )
    });
    assert!(
        seen.borrow().is_empty(),
        "nothing runs before the open's task"
    );
    // Nothing else is queued in a new test, so one tick runs the open's task and only that.
    assert!(cx.tick(), "the open is queued as a task");
    let window = futures::FutureExt::now_or_never(open)
        .expect("the open ran in that one task")
        .expect("the window can be opened");
    assert_eq!(
        *seen.borrow(),
        vec![Seen {
            window,
            drawn: true
        }],
        "the wiring ran once, in the open's own task, with the drawn window"
    );
    cx.run_until_parked();
    assert_eq!(seen.borrow().len(), 1, "and never again");
}

#[gpui::test]
fn a_frame_callback_armed_by_the_wiring_runs_once_after_that_frame_is_drawn(
    cx: &mut TestAppContext,
) {
    cx.update(gitmedussa::bind_graph_keys);
    let runs = Rc::new(Cell::new(0));
    let window_free = Rc::new(Cell::new(false));
    let (counter, free) = (runs.clone(), window_free.clone());
    common::open_now(cx, |cx| {
        open_main_window_with_options(
            StartState::Welcome,
            None,
            loader(),
            |_, _| {},
            move |window, cx| {
                gitmedussa::on_first_frame_presented(window, cx, move |cx| {
                    counter.set(counter.get() + 1);
                    free.set(window.update(cx, |_, _, _| ()).is_ok());
                });
            },
            cx,
        )
    });
    // The test platform draws a dirty window when an update's effects are flushed, so the frame
    // the wiring asked for is drawn inside the open's task.
    assert_eq!(runs.get(), 1, "the callback ran after the next draw");
    assert!(window_free.get(), "after that draw had finished");
    cx.run_until_parked();
    assert_eq!(runs.get(), 1, "later frames do not run it again");
}
