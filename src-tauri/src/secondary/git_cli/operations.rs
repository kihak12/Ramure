//! Merge, rebase, cherry-pick, revert, reset, and what a conflict stopped.

use ramure_domain::git::model::operations::{Operation, ResetMode, Resume};
use ramure_domain::git::ports::secondary::Operations;

use super::{Repo, operation};

impl Operations for Repo {
    fn operation(&self) -> Option<Operation> {
        operation(&self.dir)
    }

    fn merge(&self, target: &str) -> Result<String, String> {
        self.say(&["merge", target])
    }

    fn rebase(&self, onto: &str) -> Result<String, String> {
        self.say(&["rebase", onto])
    }

    fn cherry_pick(&self, sha: &str, mainline: bool) -> Result<String, String> {
        if mainline { self.say(&["cherry-pick", "-m", "1", sha]) } else { self.say(&["cherry-pick", sha]) }
    }

    fn revert(&self, sha: &str, mainline: bool) -> Result<String, String> {
        if mainline { self.say(&["revert", "--no-edit", "-m", "1", sha]) } else { self.say(&["revert", "--no-edit", sha]) }
    }

    fn reset(&self, sha: &str, mode: ResetMode) -> Result<String, String> {
        self.say(&["reset", reset_flag(mode), sha])
    }

    fn resume(&self, operation: Operation, how: Resume) -> Result<String, String> {
        let flag = match how {
            // `git merge --continue` only exists since git 2.12; `git commit` does the same thing.
            Resume::Continue if operation == Operation::Merge => return self.say(&["commit", "--no-edit"]),
            Resume::Continue => "--continue",
            Resume::Skip => "--skip",
            Resume::Abort => "--abort",
        };
        self.say(&[operation.name(), flag])
    }

    fn back_up(&self, name: &str) -> Result<(), String> {
        self.step(&["update-ref", &backup_ref(name), "HEAD"]).map(drop)
    }
}

pub fn reset_flag(mode: ResetMode) -> &'static str {
    match mode {
        ResetMode::Soft => "--soft",
        ResetMode::Mixed => "--mixed",
        ResetMode::Hard => "--hard",
    }
}

/// `git reset --hard <that reference>` goes back to it.
fn backup_ref(name: &str) -> String {
    format!("refs/ramure/backup/{name}")
}

#[cfg(test)]
mod tests {
    use crate::secondary::git_cli::scratch::{changing, reading, three_commits};
    use ramure_domain::git::model::operations::{HistoryOp, Operation};
    use ramure_domain::git::ports::primary::{ChangeRepository, ReadRepository};

    #[test]
    fn conflicting_merge_is_resolved_or_aborted() {
        let repo = three_commits("merge");
        let git = changing();
        let status = || reading().status(&repo.at()).unwrap().data;
        let base = repo.git(&["rev-parse", "HEAD~1"]);

        // `topic` starts from “two” and changes the same line as “three”.
        repo.git(&["switch", "-q", "-c", "topic", &base]);
        repo.commit("a.txt", "1\n2\nTHREE\n", "three, differently");
        repo.git(&["switch", "-q", "main"]);

        let merge = HistoryOp::Merge { target: "topic".into() };
        let outcome = git.change_history(&repo.at(), &merge).unwrap().data;
        assert_eq!(outcome.stopped, Some(Operation::Merge));
        let s = status();
        assert_eq!(s.operation, Some(Operation::Merge));
        assert_eq!(s.unstaged[0].kind, "conflict");

        // Continuing without resolving: git refuses, the operation stays stopped.
        assert_eq!(git.resume(&repo.at(), "continue").unwrap().data.stopped, Some(Operation::Merge));
        assert!(git.resume(&repo.at(), "skip").is_err());
        assert_eq!(git.resume(&repo.at(), "abort").unwrap().data.stopped, None);
        assert_eq!(status().operation, None);

        // Second try: keep the version of `topic`, then finish.
        git.change_history(&repo.at(), &merge).unwrap();
        git.keep_side(&repo.at(), "a.txt", "theirs").unwrap();
        assert_eq!(git.resume(&repo.at(), "continue").unwrap().data.stopped, None);
        assert_eq!(std::fs::read_to_string(repo.0.join("a.txt")).unwrap(), "1\n2\nTHREE\n");
        assert_eq!(repo.git(&["rev-list", "--parents", "-n", "1", "HEAD"]).split(' ').count(), 3);
        assert!(git.resume(&repo.at(), "continue").is_err());
    }

    #[test]
    fn rebase_cherry_pick_revert_and_reset() {
        let repo = three_commits("history");
        let git = changing();
        let first = repo.git(&["rev-parse", "HEAD~2"]);
        let third = repo.git(&["rev-parse", "HEAD"]);

        // Branch started from the first commit, with a file of its own.
        repo.git(&["switch", "-q", "-c", "topic", &first]);
        repo.commit("b.txt", "b\n", "add b");
        let on_topic = repo.git(&["rev-parse", "HEAD"]);

        // Rebase without conflict: the branch starts again from `main`, and a backup exists.
        assert_eq!(git.change_history(&repo.at(), &HistoryOp::Rebase { onto: "main".into() }).unwrap().data.stopped, None);
        assert_eq!(repo.git(&["rev-parse", "HEAD~1"]), third);
        let backups = repo.git(&["for-each-ref", "--format=%(refname) %(objectname)", "refs/ramure/backup"]);
        assert!(backups.starts_with("refs/ramure/backup/topic-") && backups.ends_with(&on_topic));

        // Cherry-pick onto main, then revert.
        repo.git(&["switch", "-q", "main"]);
        let pick = HistoryOp::CherryPick { sha: on_topic.clone(), mainline: false };
        assert_eq!(git.change_history(&repo.at(), &pick).unwrap().data.stopped, None);
        assert!(repo.0.join("b.txt").exists());
        let picked = repo.git(&["rev-parse", "HEAD"]);
        assert_eq!(git.change_history(&repo.at(), &HistoryOp::Revert { sha: picked, mainline: false }).unwrap().data.stopped, None);
        assert!(!repo.0.join("b.txt").exists());

        // Reset: soft keeps the changes staged, hard throws them away.
        git.change_history(&repo.at(), &HistoryOp::Reset { sha: third.clone(), mode: "soft".into() }).unwrap();
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), third);
        git.change_history(&repo.at(), &HistoryOp::Reset { sha: first.clone(), mode: "hard".into() }).unwrap();
        assert_eq!(std::fs::read_to_string(repo.0.join("a.txt")).unwrap(), "1\n");
        assert!(git.change_history(&repo.at(), &HistoryOp::Reset { sha: first, mode: "harder".into() }).is_err());

        // The backups must not clutter the graph.
        let log = reading().history(&repo.at(), None).unwrap();
        assert!(log.commits.iter().all(|c| c.subject != "revert" && !c.refs.iter().any(|r| r.name.contains("ramure"))));
    }
}
