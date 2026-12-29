//! What can stop on a conflict, and how it goes on.

use crate::git::model::names::{check_name, check_sha};
use crate::git::model::operations::{HistoryOp, Operation, Outcome, ResetMode, Resume, backup_name};
use crate::git::ports::secondary::Repository;
use crate::shared::ports::secondary::Clock;

/// A failure that leaves an operation stopped is not an error: it is a conflict.
pub fn guarded(repo: &dyn Repository, result: Result<String, String>) -> Result<Outcome, String> {
    let stopped = repo.operation();
    match result {
        Err(message) if stopped.is_none() => Err(message),
        Ok(output) | Err(output) => Ok(Outcome { output, stopped }),
    }
}

/// Before rewriting the history, keeps the position of the branch among the backups of Ramure.
pub fn back_up(repo: &dyn Repository, clock: &dyn Clock) -> Result<(), String> {
    match repo.current_branch() {
        Some(branch) => repo.back_up(&backup_name(&branch, clock.now())),
        None => Ok(()), // detached HEAD: no branch moves
    }
}

pub fn change_history(repo: &dyn Repository, clock: &dyn Clock, op: &HistoryOp) -> Result<Outcome, String> {
    let result = match op {
        HistoryOp::Merge { target } => {
            check_name(target)?;
            repo.merge(target)
        }
        HistoryOp::Rebase { onto } => {
            check_name(onto)?;
            back_up(repo, clock)?;
            repo.rebase(onto)
        }
        HistoryOp::CherryPick { sha, mainline } => {
            check_sha(sha)?;
            repo.cherry_pick(sha, *mainline)
        }
        HistoryOp::Revert { sha, mainline } => {
            check_sha(sha)?;
            repo.revert(sha, *mainline)
        }
        HistoryOp::Reset { sha, mode } => {
            check_sha(sha)?;
            let mode = match mode.as_str() {
                "soft" => ResetMode::Soft,
                "mixed" => ResetMode::Mixed,
                "hard" => ResetMode::Hard,
                other => return Err(format!("Unknown reset mode: “{other}”. Use soft, mixed or hard.")),
            };
            back_up(repo, clock)?;
            repo.reset(sha, mode)
        }
    };
    guarded(repo, result)
}

pub fn resume(repo: &dyn Repository, action: &str) -> Result<Outcome, String> {
    let operation = repo.operation().ok_or("No operation is in progress in this repository.")?;
    let how = match action {
        "continue" => Resume::Continue,
        "skip" => Resume::Skip,
        "abort" => Resume::Abort,
        other => return Err(format!("Unknown action: “{other}”.")),
    };
    if (operation, how) == (Operation::Merge, Resume::Skip) {
        return Err("A merge cannot be skipped. Continue it or abort it.".into());
    }
    let result = repo.resume(operation, how);
    guarded(repo, result)
}

#[cfg(test)]
mod tests {
    use super::super::change_repository::tests::{SHOP, changing};
    use super::*;
    use crate::git::ports::primary::ChangeRepository;
    use crate::memory::git::{MemoryRepo, asked};

    const SHA: &str = "abcd1";

    fn on(branch: Option<&str>) -> MemoryRepo {
        MemoryRepo { branch: branch.map(String::from), ..MemoryRepo::default() }
    }

    fn reset(mode: &str) -> HistoryOp {
        HistoryOp::Reset { sha: SHA.into(), mode: mode.into() }
    }

    #[test]
    fn a_branch_is_backed_up_before_its_history_is_rewritten() {
        let run = |branch, op: &HistoryOp| changing(on(branch)).change_history(SHOP, op);
        let rebase = HistoryOp::Rebase { onto: "main".into() };
        // The clock of the tests is at its first millisecond.
        assert_eq!(asked(&run(Some("topic"), &rebase)), ["back_up topic-19700101-000000", "rebase main"]);
        assert_eq!(asked(&run(Some("topic"), &reset("hard"))), ["back_up topic-19700101-000000", "reset abcd1 Hard"]);
        // HEAD is detached: no branch moves.
        assert_eq!(asked(&run(None, &rebase)), ["rebase main"]);
        assert_eq!(asked(&run(None, &reset("soft"))), ["reset abcd1 Soft"]);
        // These only add commits.
        assert_eq!(asked(&run(Some("topic"), &HistoryOp::Merge { target: "main".into() })), ["merge main"]);
        assert_eq!(asked(&run(Some("topic"), &HistoryOp::CherryPick { sha: SHA.into(), mainline: true })), ["cherry_pick abcd1 true"]);
        assert_eq!(asked(&run(Some("topic"), &HistoryOp::Revert { sha: SHA.into(), mainline: false })), ["revert abcd1 false"]);
    }

    #[test]
    fn nothing_is_rewritten_without_its_backup() {
        let git = changing(MemoryRepo { refuses: vec![("back_up", "fatal: cannot lock ref")], ..on(Some("topic")) });
        let refused = git.change_history(SHOP, &reset("hard"));
        assert_eq!(asked(&refused), ["back_up topic-19700101-000000"]);
        assert_eq!(refused.unwrap_err().message, "fatal: cannot lock ref");
    }

    #[test]
    fn what_makes_no_sense_never_reaches_git() {
        let git = changing(on(Some("topic")));
        for op in [
            HistoryOp::Merge { target: "--abort".into() },
            HistoryOp::Rebase { onto: "-i".into() },
            HistoryOp::CherryPick { sha: "main".into(), mainline: false },
            HistoryOp::Revert { sha: "-n".into(), mainline: false },
            HistoryOp::Reset { sha: "HEAD~1".into(), mode: "hard".into() },
            reset("harder"),
        ] {
            let refused = git.change_history(SHOP, &op);
            assert!(asked(&refused).is_empty() && refused.is_err(), "{op:?}");
        }
    }

    #[test]
    fn a_conflict_stops_an_operation_and_anything_else_fails_it() {
        let merge = HistoryOp::Merge { target: "topic".into() };
        let conflict = || MemoryRepo { refuses: vec![("merge", "CONFLICT (content)")], ..on(Some("main")) };
        let stopped = changing(MemoryRepo { operation: Some(Operation::Merge), ..conflict() }).change_history(SHOP, &merge);
        assert!(!asked(&stopped).is_empty());
        assert_eq!(stopped.unwrap().data, Outcome { output: "CONFLICT (content)".into(), stopped: Some(Operation::Merge) });
        assert_eq!(changing(conflict()).change_history(SHOP, &merge).unwrap_err().message, "CONFLICT (content)");
        let done = changing(on(Some("main"))).change_history(SHOP, &merge).unwrap().data;
        assert_eq!(done, Outcome { output: "merge topic".into(), stopped: None });
    }

    #[test]
    fn a_stopped_operation_goes_on_or_is_aborted() {
        let stopped = |operation| MemoryRepo { operation: Some(operation), ..on(Some("main")) };
        for (action, how) in [("continue", "Continue"), ("skip", "Skip"), ("abort", "Abort")] {
            let resumed = changing(stopped(Operation::Rebase)).resume(SHOP, action);
            assert_eq!(asked(&resumed), [format!("resume Rebase {how}")]);
            assert_eq!(resumed.unwrap().data.stopped, None);
        }
        // A conflict is left: git refuses, and the operation stays there.
        let still = changing(MemoryRepo { refuses: vec![("resume", "error: unmerged")], ..stopped(Operation::Merge) }).resume(SHOP, "continue");
        assert_eq!(still.unwrap().data, Outcome { output: "error: unmerged".into(), stopped: Some(Operation::Merge) });

        let refused = |repo: MemoryRepo, action: &str| {
            let reply = changing(repo).resume(SHOP, action);
            assert!(asked(&reply).is_empty());
            reply.unwrap_err().message
        };
        assert_eq!(refused(on(Some("main")), "abort"), "No operation is in progress in this repository.");
        assert_eq!(refused(stopped(Operation::Merge), "skip"), "A merge cannot be skipped. Continue it or abort it.");
        assert_eq!(refused(stopped(Operation::Merge), "quit"), "Unknown action: “quit”.");
    }
}
