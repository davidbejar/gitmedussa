//! The co-author reader of a repository's tab and the one arbiter in front of it.
//!
//! The peek reader ([`gitmedussa_core::PeekReader`]) has one slot and the newest request wins. Two
//! parts of the window ask it: the graph's tooltip (the commit under the pointer) and the details
//! panel (the commit selected). Left to themselves a hover would silently cancel the panel's
//! read, so both go through [`Peeks`], which holds what each wants, sends one request at a time,
//! routes the answer by commit and sends again for whoever was left waiting. It lives on the
//! foreground thread, in the repository's scope, and ends with it.

use gitmedussa_core::{Generation, ObjectId, PeekAnswer, PeekEvent, PeekReader};

/// What the window asks of the co-author reader of a repository: [`PeekReader`] in the
/// application, a hand in the tests.
pub trait PeekPort {
    /// [`PeekReader::request`]: asks for the co-authors of `commit`; returns at once.
    fn request(&self, commit: ObjectId) -> Generation;
    /// [`PeekReader::supersede`]: nothing asked before is wanted any more.
    fn supersede(&self) -> Generation;
}

impl PeekPort for PeekReader {
    fn request(&self, commit: ObjectId) -> Generation {
        PeekReader::request(self, commit)
    }

    fn supersede(&self) -> Generation {
        PeekReader::supersede(self)
    }
}

/// Who asks the reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asker {
    /// The graph's tooltip: the commit under the pointer.
    Hover,
    /// The details panel: the commit that is selected.
    Panel,
}

/// An answer, and who it is for.
pub type Routed = (Asker, ObjectId, PeekAnswer);

/// What each part wants, and the request in flight. See the module documentation.
pub struct Peeks {
    port: Box<dyn PeekPort>,
    hover: Option<ObjectId>,
    panel: Option<ObjectId>,
    /// The request sent and not answered yet.
    flight: Option<(Generation, ObjectId)>,
}

impl Peeks {
    /// An arbiter in front of `port`, with nothing wanted.
    pub fn new(port: Box<dyn PeekPort>) -> Peeks {
        Peeks {
            port,
            hover: None,
            panel: None,
            flight: None,
        }
    }

    /// `who` wants the co-authors of `commit` (`None`: wants nothing).
    pub fn want(&mut self, who: Asker, commit: Option<ObjectId>) {
        match who {
            Asker::Hover => self.hover = commit,
            Asker::Panel => self.panel = commit,
        }
        self.pump();
    }

    /// The reader answered. Returns who the answer is for; an answer that is not for the request
    /// in flight is stale and is for nobody.
    pub fn on_event(&mut self, event: PeekEvent) -> Vec<Routed> {
        if self.flight.map(|(generation, _)| generation) != Some(event.generation) {
            return Vec::new();
        }
        self.flight = None;
        let mut routed = Vec::new();
        for who in [Asker::Panel, Asker::Hover] {
            let want = match who {
                Asker::Hover => &mut self.hover,
                Asker::Panel => &mut self.panel,
            };
            if *want == Some(event.commit) {
                *want = None;
                routed.push((who, event.commit, event.answer.clone()));
            }
        }
        self.pump();
        routed
    }

    /// Sends the next request when none is in flight that someone still wants. The read in
    /// flight is replaced only when nobody wants its commit any more; with nothing wanted at all
    /// the reader is told to forget it.
    fn pump(&mut self) {
        if let Some((_, commit)) = self.flight {
            if self.hover == Some(commit) || self.panel == Some(commit) {
                return;
            }
        }
        match self.hover.or(self.panel) {
            Some(commit) => {
                let generation = self.port.request(commit);
                self.flight = Some((generation, commit));
            }
            None => {
                if self.flight.take().is_some() {
                    self.port.supersede();
                }
            }
        }
    }

    /// The commit `who` wants, if any.
    #[cfg(test)]
    pub fn wanted(&self, who: Asker) -> Option<ObjectId> {
        match who {
            Asker::Hover => self.hover,
            Asker::Panel => self.panel,
        }
    }

    /// True while a request has been sent and not answered.
    #[cfg(test)]
    pub fn in_flight(&self) -> bool {
        self.flight.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::CoAuthors;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Log {
        requests: RefCell<Vec<(Generation, ObjectId)>>,
        supersedes: RefCell<Vec<Generation>>,
        next: RefCell<Generation>,
    }

    struct Hand(Rc<Log>);

    impl PeekPort for Hand {
        fn request(&self, commit: ObjectId) -> Generation {
            *self.0.next.borrow_mut() += 1;
            let generation = *self.0.next.borrow();
            self.0.requests.borrow_mut().push((generation, commit));
            generation
        }

        fn supersede(&self) -> Generation {
            *self.0.next.borrow_mut() += 1;
            let generation = *self.0.next.borrow();
            self.0.supersedes.borrow_mut().push(generation);
            generation
        }
    }

    fn id(n: u8) -> ObjectId {
        ObjectId::from_bytes([n; 20])
    }

    fn rig() -> (Peeks, Rc<Log>) {
        let log = Rc::new(Log::default());
        (Peeks::new(Box::new(Hand(Rc::clone(&log)))), log)
    }

    fn answer(generation: Generation, commit: ObjectId) -> PeekEvent {
        PeekEvent {
            generation,
            commit,
            answer: PeekAnswer::CoAuthors(CoAuthors::Known(Vec::new())),
        }
    }

    #[test]
    fn a_want_sends_one_request_and_the_same_want_again_sends_none() {
        let (mut peeks, log) = rig();
        peeks.want(Asker::Hover, Some(id(1)));
        peeks.want(Asker::Hover, Some(id(1)));
        assert_eq!(log.requests.borrow().as_slice(), &[(1, id(1))]);
        assert!(peeks.in_flight());
    }

    #[test]
    fn the_answer_goes_to_who_asked_and_clears_the_want() {
        let (mut peeks, _log) = rig();
        peeks.want(Asker::Hover, Some(id(1)));
        let routed = peeks.on_event(answer(1, id(1)));
        assert_eq!(routed.len(), 1);
        assert_eq!((routed[0].0, routed[0].1), (Asker::Hover, id(1)));
        assert_eq!(peeks.wanted(Asker::Hover), None);
        assert!(!peeks.in_flight());
    }

    #[test]
    fn a_stale_answer_is_for_nobody() {
        let (mut peeks, _log) = rig();
        peeks.want(Asker::Hover, Some(id(1)));
        peeks.want(Asker::Hover, Some(id(2)));
        assert!(peeks.on_event(answer(1, id(1))).is_empty());
        assert_eq!(peeks.wanted(Asker::Hover), Some(id(2)));
    }

    #[test]
    fn a_new_hover_replaces_the_read_of_the_one_before() {
        let (mut peeks, log) = rig();
        peeks.want(Asker::Hover, Some(id(1)));
        peeks.want(Asker::Hover, Some(id(2)));
        assert_eq!(log.requests.borrow().as_slice(), &[(1, id(1)), (2, id(2))]);
    }

    #[test]
    fn a_hover_does_not_cancel_the_panels_read_and_both_are_answered() {
        let (mut peeks, log) = rig();
        peeks.want(Asker::Panel, Some(id(1)));
        peeks.want(Asker::Hover, Some(id(2)));
        assert_eq!(
            log.requests.borrow().as_slice(),
            &[(1, id(1))],
            "the panel's read is left to finish"
        );
        let routed = peeks.on_event(answer(1, id(1)));
        assert_eq!((routed[0].0, routed[0].1), (Asker::Panel, id(1)));
        assert_eq!(log.requests.borrow().last(), Some(&(2, id(2))));
        let routed = peeks.on_event(answer(2, id(2)));
        assert_eq!((routed[0].0, routed[0].1), (Asker::Hover, id(2)));
    }

    #[test]
    fn a_panel_want_while_a_hover_read_runs_waits_for_it_and_is_then_asked() {
        let (mut peeks, log) = rig();
        peeks.want(Asker::Hover, Some(id(2)));
        peeks.want(Asker::Panel, Some(id(1)));
        assert_eq!(log.requests.borrow().len(), 1);
        peeks.on_event(answer(1, id(2)));
        assert_eq!(log.requests.borrow().last(), Some(&(2, id(1))));
    }

    #[test]
    fn one_answer_serves_both_when_they_want_the_same_commit() {
        let (mut peeks, log) = rig();
        peeks.want(Asker::Panel, Some(id(1)));
        peeks.want(Asker::Hover, Some(id(1)));
        assert_eq!(log.requests.borrow().len(), 1);
        let routed = peeks.on_event(answer(1, id(1)));
        assert_eq!(routed.len(), 2);
        assert!(!peeks.in_flight());
    }

    #[test]
    fn the_pointer_leaving_supersedes_when_nothing_else_is_wanted() {
        let (mut peeks, log) = rig();
        peeks.want(Asker::Hover, Some(id(1)));
        peeks.want(Asker::Hover, None);
        assert_eq!(log.supersedes.borrow().len(), 1);
        assert!(!peeks.in_flight());
        assert!(
            peeks.on_event(answer(1, id(1))).is_empty(),
            "a late answer goes nowhere"
        );
    }

    #[test]
    fn the_pointer_leaving_does_not_supersede_the_panels_read() {
        let (mut peeks, log) = rig();
        peeks.want(Asker::Panel, Some(id(1)));
        peeks.want(Asker::Hover, Some(id(2)));
        peeks.want(Asker::Hover, None);
        assert!(log.supersedes.borrow().is_empty());
        let routed = peeks.on_event(answer(1, id(1)));
        assert_eq!(routed.len(), 1);
        assert_eq!(log.requests.borrow().len(), 1, "nothing is left to ask");
    }

    #[test]
    fn an_absent_answer_is_routed_too() {
        let (mut peeks, _log) = rig();
        peeks.want(Asker::Hover, Some(id(1)));
        let routed = peeks.on_event(PeekEvent {
            generation: 1,
            commit: id(1),
            answer: PeekAnswer::Absent,
        });
        assert_eq!(routed[0].2, PeekAnswer::Absent);
    }

    #[test]
    fn an_answer_for_a_commit_nobody_wants_any_more_is_dropped() {
        let (mut peeks, _log) = rig();
        peeks.want(Asker::Panel, Some(id(1)));
        peeks.want(Asker::Panel, None);
        assert!(peeks.on_event(answer(1, id(1))).is_empty());
    }
}
