//! The branches, the tags and the stashes: what changes them.

use ramure_domain::git::model::refs::BranchRef;
use ramure_domain::git::ports::secondary::Branching;

use super::Repo;

impl Branching for Repo {
    fn switch(&self, branch: &str) -> Result<String, String> {
        self.say(&["switch", branch])
    }

    fn switch_tracking(&self, remote_branch: &str) -> Result<String, String> {
        self.say(&["switch", "--track", remote_branch])
    }

    fn detach(&self, sha: &str) -> Result<String, String> {
        self.say(&["switch", "--detach", sha])
    }

    fn fast_forward(&self, branch: &BranchRef) -> Result<String, String> {
        self.say(&["merge", "--ff-only", &branch.full()])
    }

    fn is_branch_name(&self, name: &str) -> bool {
        self.step(&["check-ref-format", "--branch", name]).is_ok()
    }

    fn create_branch(&self, name: &str, start: &str, switch: bool) -> Result<String, String> {
        if switch { self.say(&["switch", "-c", name, start]) } else { self.say(&["branch", name, start]) }
    }

    fn rename_branch(&self, name: &str, new_name: &str) -> Result<String, String> {
        self.say(&["branch", "-m", name, new_name])
    }

    fn delete_branch(&self, name: &str, force: bool) -> Result<String, String> {
        self.say(&["branch", if force { "-D" } else { "-d" }, name])
    }

    fn is_tag_name(&self, name: &str) -> bool {
        self.step(&["check-ref-format", &format!("refs/tags/{name}")]).is_ok()
    }

    fn create_tag(&self, name: &str, sha: &str, message: Option<&str>) -> Result<String, String> {
        match message {
            Some(message) => self.feed(&["tag", "-a", name, sha, "-F", "-"], message),
            None => self.say(&["tag", name, sha]),
        }
    }

    fn delete_tag(&self, name: &str) -> Result<String, String> {
        self.say(&["tag", "-d", name])
    }

    fn stash(&self, message: Option<&str>) -> Result<String, String> {
        match message {
            Some(message) => self.say(&["stash", "push", "-u", "-m", message]),
            None => self.say(&["stash", "push", "-u"]),
        }
    }

    fn apply_stash(&self, index: u32) -> Result<String, String> {
        self.say(&["stash", "apply", &stash(index)])
    }

    fn pop_stash(&self, index: u32) -> Result<String, String> {
        self.say(&["stash", "pop", &stash(index)])
    }

    fn drop_stash(&self, index: u32) -> Result<String, String> {
        self.say(&["stash", "drop", &stash(index)])
    }
}

fn stash(index: u32) -> String {
    format!("stash@{{{index}}}")
}

#[cfg(test)]
mod tests {
    use crate::secondary::git_cli::scratch::{Scratch, changing, reading, three_commits};
    use ramure_domain::git::model::refs::{RefOp, Relation};
    use ramure_domain::git::ports::primary::{ChangeRepository, ReadRepository};

    fn run(repo: &Scratch, op: &RefOp) -> Result<String, String> {
        changing().change_refs(&repo.at(), op).map(|done| done.data).map_err(|failed| failed.message)
    }

    #[test]
    fn local_changes_that_block_a_switch_are_listed() {
        let repo = three_commits("blockers");
        repo.git(&["branch", "before", "HEAD~1"]);
        repo.git(&["branch", "here"]);
        repo.commit("b.txt", "other\n", "four");

        let blockers = |name: &str| reading().switch_blockers(&repo.at(), name, false).unwrap().data;
        // Nothing changed: nothing prevents a switch.
        assert!(blockers("before").is_empty());

        // “b.txt” is changed, and it differs between HEAD and both branches: it blocks.
        repo.write("b.txt", "in progress\n");
        assert_eq!(blockers("here"), vec!["b.txt".to_string()]);
        assert!(run(&repo, &RefOp::Switch { name: "here".into() }).is_err());

        // “a.txt” is changed, but the same between HEAD and “here”: git carries it along.
        repo.git(&["checkout", "--", "b.txt"]);
        repo.write("a.txt", "1\n2\n3\nin progress\n");
        assert!(blockers("here").is_empty());
        assert_eq!(blockers("before"), vec!["a.txt".to_string()]);
        assert!(run(&repo, &RefOp::Switch { name: "here".into() }).is_ok());
    }

    #[test]
    fn switching_to_a_remote_branch_updates_the_local_one() {
        let repo = three_commits("tracking");
        let third = repo.git(&["rev-parse", "HEAD"]);
        let second = repo.git(&["rev-parse", "HEAD~1"]);
        let origin = |sha: &str| repo.git(&["update-ref", "refs/remotes/origin/main", sha]);
        let switch = RefOp::SwitchRemote { name: "origin/main".into() };
        let relation = |remote: &str| reading().relation(&repo.at(), remote).unwrap().data;

        // No local branch of that name: nothing to compare.
        repo.git(&["update-ref", "refs/remotes/origin/other", &third]);
        assert_eq!(relation("origin/other"), Relation { local: None, ahead: 0, behind: 0 });

        // Local branch one commit behind: the switch moves it forward to the remote branch.
        origin(&third);
        repo.git(&["reset", "-q", "--hard", &second]);
        repo.git(&["switch", "-q", "-c", "elsewhere"]);
        let late = Relation { local: Some("main".into()), ahead: 0, behind: 1 };
        assert_eq!(relation("origin/main"), late);
        run(&repo, &switch).unwrap();
        assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "main");
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), third);

        // Local branch ahead: the switch leaves it alone.
        origin(&second);
        assert_eq!(relation("origin/main"), Relation { local: Some("main".into()), ahead: 1, behind: 0 });
        run(&repo, &switch).unwrap();
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), third);

        // Diverged branches: the switch happens, but the user chooses how to bring them together.
        repo.git(&["switch", "-q", "--detach", &second]);
        repo.commit("b.txt", "remote\n", "remote");
        origin(&repo.git(&["rev-parse", "HEAD"]));
        assert_eq!(relation("origin/main"), Relation { local: Some("main".into()), ahead: 1, behind: 1 });
        run(&repo, &switch).unwrap();
        assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "main");
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), third);
    }

    #[test]
    fn branches_tags_and_stashes() {
        let repo = three_commits("refs");
        let head = repo.git(&["rev-parse", "HEAD"]);
        let git = reading();
        let status = || git.status(&repo.at()).unwrap().data;

        let create = RefOp::BranchCreate { name: "topic".into(), start: head.clone(), switch: true };
        run(&repo, &create).unwrap();
        run(&repo, &RefOp::BranchRename { name: "topic".into(), new_name: "topic/2".into() }).unwrap();
        let bad = RefOp::BranchCreate { name: "a..b".into(), start: head.clone(), switch: false };
        assert!(run(&repo, &bad).is_err());
        assert!(run(&repo, &RefOp::Switch { name: "--orphan".into() }).is_err());

        run(&repo, &RefOp::TagCreate { name: "v1".into(), sha: head.clone(), message: String::new() }).unwrap();
        let annotated = RefOp::TagCreate { name: "v2".into(), sha: head.clone(), message: "version 2".into() };
        run(&repo, &annotated).unwrap();

        repo.write("a.txt", "changed\n");
        repo.write("new.txt", "x\n");
        run(&repo, &RefOp::StashPush { message: "in progress".into() }).unwrap();
        assert!(status().unstaged.is_empty());

        let all = git.refs(&repo.at()).unwrap().data;
        let names: Vec<_> = all.branches.iter().map(|b| (b.name.as_str(), b.current)).collect();
        assert_eq!(names, vec![("main", false), ("topic/2", true)]);
        assert_eq!(all.tags.len(), 2);
        assert!(all.tags.iter().all(|t| t.sha == head));
        assert_eq!(all.stashes.len(), 1);
        assert!(all.stashes[0].message.ends_with("in progress"));
        assert!(git.stash_diff(&repo.at(), 0).unwrap().data.text.contains("+changed"));

        run(&repo, &RefOp::StashPop { index: 0 }).unwrap();
        assert_eq!(status().unstaged.len(), 2);
        run(&repo, &RefOp::StashPush { message: String::new() }).unwrap();
        run(&repo, &RefOp::StashDrop { index: 0 }).unwrap();

        run(&repo, &RefOp::Switch { name: "main".into() }).unwrap();
        run(&repo, &RefOp::BranchDelete { name: "topic/2".into(), force: false }).unwrap();
        run(&repo, &RefOp::TagDelete { name: "v1".into() }).unwrap();
        let all = git.refs(&repo.at()).unwrap().data;
        assert_eq!(all.branches.len(), 1);
        assert_eq!(all.tags.len(), 1);
        assert!(all.stashes.is_empty());
    }
}
