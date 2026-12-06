//! The operation in progress (merge, rebase, cherry-pick, revert), from the state files in the
//! git dir. Nothing is run.

use std::path::Path;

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
pub(crate) fn operation_in(_git_dir: &Path) -> Option<Operation> {
    None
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
        let cases: [(&str, &[(&str, &str)], Option<Operation>); 9] = [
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
        let _ = std::fs::remove_dir_all(&dir);
    }
}
