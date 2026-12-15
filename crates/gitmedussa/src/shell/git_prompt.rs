//! The question "Git is not answering. Keep waiting or stop?" and the status bar note for a
//! refresh that was stopped.
//!
//! The question is a strip above the centre, in the style of the commit-graph hint: modest, in
//! the window, never a system dialog, and nothing blocks behind it. It is shown while the core's
//! watchdog says some run of the user's is silent, and it goes by itself when that stops being
//! true (Git answered, the run ended, or the user answered).

use super::messages::git_command_words;
use crate::theme;
use gitmedussa_core::SilenceEvent;
use gpui::{
    div, px, App, ClickEvent, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window,
};

/// The question the strip asks.
pub const NOT_ANSWERING: &str = "Git is not answering. Keep waiting or stop?";

/// The button that goes on waiting.
pub const KEEP_WAITING: &str = "Keep waiting";

/// The button that stops the silent commands.
pub const STOP: &str = "Stop";

/// The status bar note after a refresh was stopped for not answering.
pub const REFRESH_STOPPED_NOTE: &str = "Git did not answer. Refresh stopped.";

/// The command of the co-author reader behind the graph's tooltip (see [`GitSilence::apply`]).
pub const HOVER_READ_COMMAND: &str = "git cat-file --batch";

/// What the window knows about the silence of Git: the commands being asked about and the note.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GitSilence {
    asking: Vec<String>,
    note: Option<SharedString>,
}

impl GitSilence {
    /// Takes in what the watchdog said. True when something to draw changed.
    pub fn apply(&mut self, event: SilenceEvent) -> bool {
        match event {
            SilenceEvent::Silent { commands } if commands != self.asking => {
                self.asking = commands;
                true
            }
            SilenceEvent::Silent { .. } => false,
            // The co-author reader of the graph's tooltip is a refresh to the watchdog, so that
            // it is stopped without asking the user; it is no refresh to the user, and a hover
            // that finds Git silent says nothing. The event carries only the command, so the
            // stop of any other refresh read of this exact command is not noted either. There
            // are two: the re-read of an uncommitted file's diff in the centre and the same read
            // in the history view. Each shows the error in its own diff ("Git did not answer in
            // time, so the refresh was stopped (`git cat-file --batch`)"), see
            // `diff::outcome` (`a_diff_stopped_during_a_refresh_says_so_in_the_diff`).
            SilenceEvent::RefreshStopped { command } if command == HOVER_READ_COMMAND => false,
            SilenceEvent::RefreshStopped { .. } => {
                let changed = self.note.is_none();
                self.note = Some(SharedString::new_static(REFRESH_STOPPED_NOTE));
                changed
            }
        }
    }

    /// The commands the user is asked about, in words (`git log`); empty when nobody is asked.
    pub fn asking(&self) -> &[String] {
        &self.asking
    }

    /// The status bar note, if any.
    pub fn note(&self) -> Option<&SharedString> {
        self.note.as_ref()
    }

    /// Takes the note away. True when there was one.
    pub fn clear_note(&mut self) -> bool {
        self.note.take().is_some()
    }

    /// The user answered: the question is gone at once, without waiting for the watchdog's word.
    pub fn answered(&mut self) -> bool {
        !std::mem::take(&mut self.asking).is_empty()
    }
}

/// The strip. `on_keep` and `on_stop` run when its buttons are clicked.
pub fn git_prompt(
    commands: &[String],
    on_keep: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_stop: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let which: SharedString = git_command_words(commands).into();
    div()
        .debug_selector(|| "git-prompt".into())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.))
        .px(px(12.))
        .py(px(8.))
        .bg(theme::toolbar())
        .border_b_1()
        .border_color(theme::border())
        .text_size(px(12.5))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .debug_selector(|| "git-prompt-text".into())
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(NOT_ANSWERING),
                )
                .child(
                    div()
                        .debug_selector(|| "git-prompt-commands".into())
                        .truncate()
                        .text_color(theme::muted())
                        .text_size(px(11.5))
                        .child(which),
                ),
        )
        .child(button("git-prompt-keep", KEEP_WAITING, false, on_keep))
        .child(button("git-prompt-stop", STOP, true, on_stop))
}

fn button(
    id: &'static str,
    label: &'static str,
    strong: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .flex()
        .items_center()
        .flex_none()
        .h(px(28.))
        .px(px(12.))
        .rounded(px(7.))
        .border_1()
        .border_color(if strong {
            theme::accent()
        } else {
            theme::border()
        })
        .text_color(if strong {
            theme::accent()
        } else {
            theme::text()
        })
        .text_size(px(12.5))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(|style| style.bg(theme::chip()))
        .on_click(on_click)
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn silent(commands: &[&str]) -> SilenceEvent {
        SilenceEvent::Silent {
            commands: commands.iter().map(|c| c.to_string()).collect(),
        }
    }

    #[test]
    fn the_question_follows_the_commands_that_are_silent() {
        let mut silence = GitSilence::default();
        assert!(silence.apply(silent(&["git log", "git for-each-ref"])));
        assert_eq!(silence.asking(), ["git log", "git for-each-ref"]);
        assert!(
            !silence.apply(silent(&["git log", "git for-each-ref"])),
            "nothing new"
        );
        assert!(silence.apply(silent(&["git log"])));
        assert!(
            silence.apply(silent(&[])),
            "Git answered: the question goes"
        );
        assert!(silence.asking().is_empty());
        assert!(!silence.apply(silent(&[])));
    }

    #[test]
    fn a_stopped_refresh_leaves_a_note_that_stays_until_it_is_cleared() {
        let mut silence = GitSilence::default();
        assert!(silence.apply(SilenceEvent::RefreshStopped {
            command: "git status".into()
        }));
        assert_eq!(
            silence.note().map(|n| n.as_ref()),
            Some(REFRESH_STOPPED_NOTE)
        );
        assert!(
            silence.apply(silent(&["git log"])),
            "a question does not take it away"
        );
        assert_eq!(
            silence.note().map(|n| n.as_ref()),
            Some(REFRESH_STOPPED_NOTE)
        );
        assert!(silence.clear_note());
        assert!(!silence.clear_note());
    }

    /// The co-author reader of the graph's tooltip runs `git cat-file --batch` as a refresh does,
    /// so that a `git` gone silent under a hover is stopped without asking. Hovering is no
    /// refresh: the stop must not leave "Git did not answer. Refresh stopped." in the status bar.
    #[test]
    fn a_stopped_hover_read_leaves_no_note() {
        let mut silence = GitSilence::default();
        assert!(!silence.apply(SilenceEvent::RefreshStopped {
            command: HOVER_READ_COMMAND.into()
        }));
        assert!(silence.note().is_none());
        assert!(
            silence.apply(SilenceEvent::RefreshStopped {
                command: "git status".into()
            }),
            "a refresh's own stop still does"
        );
    }

    #[test]
    fn answering_takes_the_question_away_at_once() {
        let mut silence = GitSilence::default();
        silence.apply(silent(&["git log"]));
        assert!(silence.answered());
        assert!(silence.asking().is_empty());
        assert!(!silence.answered());
    }

    #[test]
    fn the_words_are_the_maintainers() {
        assert_eq!(NOT_ANSWERING, "Git is not answering. Keep waiting or stop?");
        assert_eq!(REFRESH_STOPPED_NOTE, "Git did not answer. Refresh stopped.");
    }
}
