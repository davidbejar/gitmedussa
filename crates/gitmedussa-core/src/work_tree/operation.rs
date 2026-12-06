//! The operation in progress (merge, rebase, cherry-pick, revert), from the state files in the
//! git dir. Nothing is run.

use std::path::Path;

use super::disk::open_regular;

/// A multi-step operation that stopped half-way, as `git status` reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// `git merge` stopped (`MERGE_HEAD`).
    Merge,
    /// `git rebase` stopped (`rebase-merge/`, or `rebase-apply/` without `applying`).
    Rebase,
    /// `git am` stopped (`rebase-apply/applying`).
    ApplyMailbox,
    /// `git cherry-pick` stopped (`CHERRY_PICK_HEAD`, or a sequencer whose next step is a pick).
    CherryPick,
    /// `git revert` stopped (`REVERT_HEAD`, or a sequencer whose next step is a revert).
    Revert,
}

/// The operation in progress in the checkout whose git dir is `git_dir` (for a linked worktree,
/// `.git/worktrees/<name>`, where its own state lives).
///
/// The order is `wt_status_get_state` in Git's `wt-status.c` (v2.31.0): a merge first, then a
/// rebase or `am`, then a cherry-pick, then a revert, then the sequencer's next command (a
/// multi-commit pick or revert stopped between commits has no `CHERRY_PICK_HEAD`). Only files
/// are read. With the reftable ref format (Git 2.45 and newer) `CHERRY_PICK_HEAD` and
/// `REVERT_HEAD` are not files; such a pick or revert is then found only through the sequencer.
pub(crate) fn operation_in(git_dir: &Path) -> Option<Operation> {
    if git_dir.join("MERGE_HEAD").is_file() {
        return Some(Operation::Merge);
    }
    let apply = git_dir.join("rebase-apply");
    if apply.is_dir() {
        return Some(if apply.join("applying").exists() {
            Operation::ApplyMailbox
        } else {
            Operation::Rebase
        });
    }
    if git_dir.join("rebase-merge").is_dir() {
        return Some(Operation::Rebase);
    }
    if git_dir.join("CHERRY_PICK_HEAD").is_file() {
        return Some(Operation::CherryPick);
    }
    if git_dir.join("REVERT_HEAD").is_file() {
        return Some(Operation::Revert);
    }
    sequencer_next(git_dir)
}

/// The first command of `sequencer/todo`, as `sequencer_get_last_command` (`sequencer.c`,
/// v2.31.0) reads it: after leading spaces, tabs and line ends, `pick` (or `p`) or `revert`,
/// followed by a space or a tab. At most the first 4 KiB are read, and only from a regular file
/// opened without blocking: a named pipe put there would otherwise hang the status.
fn sequencer_next(git_dir: &Path) -> Option<Operation> {
    use std::io::Read;
    let file = open_regular(&git_dir.join("sequencer").join("todo")).ok()?;
    let mut head = Vec::new();
    file.take(4096).read_to_end(&mut head).ok()?;
    let start = head
        .iter()
        .position(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))?;
    let rest = &head[start..];
    let end = rest.iter().position(|b| matches!(b, b' ' | b'\t'))?;
    match &rest[..end] {
        b"pick" | b"p" => Some(Operation::CherryPick),
        b"revert" => Some(Operation::Revert),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git_dir(label: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gitmedussa-operation-{}-{label}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(dir: &Path, name: &str, content: &str) {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    #[test]
    fn each_state_file_names_its_operation() {
        type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], Option<Operation>);
        let cases: [Case; 9] = [
            ("none", &[], None),
            ("merge", &[("MERGE_HEAD", "x\n")], Some(Operation::Merge)),
            (
                "rebase-merge",
                &[("rebase-merge/head-name", "x\n")],
                Some(Operation::Rebase),
            ),
            (
                "rebase-apply",
                &[("rebase-apply/next", "1\n")],
                Some(Operation::Rebase),
            ),
            (
                "am",
                &[("rebase-apply/next", "1\n"), ("rebase-apply/applying", "")],
                Some(Operation::ApplyMailbox),
            ),
            (
                "pick",
                &[("CHERRY_PICK_HEAD", "x\n")],
                Some(Operation::CherryPick),
            ),
            ("revert", &[("REVERT_HEAD", "x\n")], Some(Operation::Revert)),
            (
                "sequencer-pick",
                &[("sequencer/todo", "pick 1234 subject\nrevert 5678 other\n")],
                Some(Operation::CherryPick),
            ),
            (
                "sequencer-revert",
                &[("sequencer/todo", "revert 1234 subject\n")],
                Some(Operation::Revert),
            ),
        ];
        for (label, files, want) in cases {
            let dir = git_dir(label);
            for (name, content) in files {
                touch(&dir, name, content);
            }
            assert_eq!(operation_in(&dir), want, "{label}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn a_merge_wins_over_a_rebase_and_a_rebase_over_a_pick() {
        let dir = git_dir("order");
        touch(&dir, "CHERRY_PICK_HEAD", "x\n");
        touch(&dir, "rebase-merge/head-name", "x\n");
        assert_eq!(operation_in(&dir), Some(Operation::Rebase));
        touch(&dir, "MERGE_HEAD", "x\n");
        assert_eq!(operation_in(&dir), Some(Operation::Merge));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_empty_or_unknown_sequencer_is_no_operation() {
        let dir = git_dir("sequencer-empty");
        touch(&dir, "sequencer/todo", "");
        assert_eq!(operation_in(&dir), None);
        touch(&dir, "sequencer/todo", "exec make\n");
        assert_eq!(operation_in(&dir), None);
        touch(&dir, "sequencer/todo", "pick\n");
        assert_eq!(
            operation_in(&dir),
            None,
            "a command needs a space or tab after it"
        );
        touch(&dir, "sequencer/todo", "\n\n  p 1234 subject\n");
        assert_eq!(operation_in(&dir), Some(Operation::CherryPick));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_named_pipe_as_the_sequencer_file_never_blocks() {
        let dir = git_dir("sequencer-fifo");
        std::fs::create_dir_all(dir.join("sequencer")).unwrap();
        let made = std::process::Command::new("mkfifo")
            .arg(dir.join("sequencer").join("todo"))
            .status()
            .unwrap();
        assert!(made.success());
        let (tx, rx) = std::sync::mpsc::channel();
        let looked_at = dir.clone();
        std::thread::spawn(move || {
            let _ = tx.send(operation_in(&looked_at));
        });
        let got = rx.recv_timeout(std::time::Duration::from_secs(10));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(got.expect("reading the named pipe blocked"), None);
    }
}
