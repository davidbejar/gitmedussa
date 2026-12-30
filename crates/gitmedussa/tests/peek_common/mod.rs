//! A hand in place of the co-author reader: it records what the window asks (requests and
//! supersedes), hands out generations the way the reader does, and the test answers through the
//! sender it was given. Also tells when the reader was dropped (the tab closed).

#![allow(dead_code)]

use crate::visual::VisualTestContext;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{PeekPort, PeekStart, StartPeek};
use gitmedussa_core::{CoAuthor, CoAuthors, Generation, ObjectId, PeekAnswer, PeekEvent};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// What the window asked of the reader, in order.
#[derive(Default)]
pub struct PeekLog {
    counter: Cell<Generation>,
    /// Every request, with the generation handed out.
    pub requests: RefCell<Vec<(Generation, ObjectId)>>,
    /// Every supersede, with the generation handed out.
    pub supersedes: RefCell<Vec<Generation>>,
    /// How many readers were made, and how many of them were dropped.
    pub made: Cell<usize>,
    pub dropped: Cell<usize>,
}

impl PeekLog {
    fn next(&self) -> Generation {
        self.counter.set(self.counter.get() + 1);
        self.counter.get()
    }

    /// The commits asked for, in order.
    pub fn commits(&self) -> Vec<ObjectId> {
        self.requests.borrow().iter().map(|(_, c)| *c).collect()
    }

    /// The generation of the last request.
    pub fn last_generation(&self) -> Generation {
        self.requests.borrow().last().expect("a request").0
    }
}

struct Hand(Rc<PeekLog>);

impl PeekPort for Hand {
    fn request(&self, commit: ObjectId) -> Generation {
        let generation = self.0.next();
        self.0.requests.borrow_mut().push((generation, commit));
        generation
    }

    fn supersede(&self) -> Generation {
        let generation = self.0.next();
        self.0.supersedes.borrow_mut().push(generation);
        generation
    }
}

impl Drop for Hand {
    fn drop(&mut self) {
        self.0.dropped.set(self.0.dropped.get() + 1);
    }
}

/// The hand, and where to answer through.
pub struct Peek {
    pub log: Rc<PeekLog>,
    senders: Rc<RefCell<Vec<UnboundedSender<PeekEvent>>>>,
    pub start: StartPeek,
}

pub fn peek() -> Peek {
    let log = Rc::new(PeekLog::default());
    let senders: Rc<RefCell<Vec<UnboundedSender<PeekEvent>>>> = Rc::default();
    let (made_log, made_senders) = (Rc::clone(&log), Rc::clone(&senders));
    let start: StartPeek = Rc::new(move |start: PeekStart| {
        made_log.made.set(made_log.made.get() + 1);
        made_senders.borrow_mut().push(start.replies);
        Box::new(Hand(Rc::clone(&made_log)))
    });
    Peek {
        log,
        senders,
        start,
    }
}

impl Peek {
    /// Sends an answer for `generation`.
    pub fn answer(
        &self,
        cx: &mut VisualTestContext,
        generation: Generation,
        commit: ObjectId,
        answer: PeekAnswer,
    ) {
        let sender = self.senders.borrow().last().cloned().expect("a reader");
        sender
            .unbounded_send(PeekEvent {
                generation,
                commit,
                answer,
            })
            .unwrap();
        cx.run_until_parked();
    }

    /// Answers the last request with `names` as co-authors.
    pub fn answer_last(&self, cx: &mut VisualTestContext, names: &[&str]) {
        let (generation, commit) = self
            .log
            .requests
            .borrow()
            .last()
            .copied()
            .expect("a request");
        self.answer(cx, generation, commit, co_authors(names));
    }
}

/// An answer that names `names` as co-authors.
pub fn co_authors(names: &[&str]) -> PeekAnswer {
    PeekAnswer::CoAuthors(CoAuthors::Known(
        names
            .iter()
            .map(|name| CoAuthor {
                name: (*name).to_string(),
                email: None,
            })
            .collect(),
    ))
}
