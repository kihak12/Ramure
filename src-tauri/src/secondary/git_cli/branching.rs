//! Branches, tags and stashes: what changes them.

use std::path::Path;

use serde::Deserialize;

use super::{
    BranchRef, CommandLog, Opts, Reply, apart, blocking, check_name, check_sha, default_remote, exists, remotes, report,
    split_remote, step, step_with,
};

/// The remote that a push names.
pub fn push_remote(journal: &mut Vec<CommandLog>, repo: &Path) -> Result<String, String> {
    let remotes = remotes(journal, repo)?;
    default_remote(&remotes).map(str::to_string).ok_or_else(|| "This repository has no remote. Add one with git remote add.".to_string())
}

// --- Branches, tags and stashes -----------------------------------------------------------

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(tag = "op", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum RefOp {
    Switch { name: String },
    /// Switches to the local branch that tracks `name` (`origin/x`), creating it if needed.
    SwitchRemote { name: String },
    Detach { sha: String },
    BranchCreate { name: String, start: String, switch: bool },
    BranchRename { name: String, new_name: String },
    BranchDelete { name: String, force: bool },
    RemoteBranchDelete { name: String },
    TagCreate { name: String, sha: String, message: String },
    TagDelete { name: String },
    TagPush { name: String },
    TagDeleteRemote { name: String },
    StashPush { message: String },
    StashPop { index: u32 },
    StashApply { index: u32 },
    StashDrop { index: u32 },
}

pub fn ref_op(journal: &mut Vec<CommandLog>, repo: &Path, op: &RefOp) -> Result<String, String> {
    let git = |journal: &mut Vec<CommandLog>, args: &[&str]| -> Result<String, String> {
        step_with(journal, repo, args, Opts::default()).map(|out| report(&out))
    };
    match op {
        RefOp::Switch { name } => {
            check_name(name)?;
            git(journal, &["switch", name])
        }
        RefOp::SwitchRemote { name } => {
            check_name(name)?;
            let (_, local) = split_remote(name)?;
            let here = BranchRef::Local(local.into());
            if !exists(repo, &here) {
                return git(journal, &["switch", "--track", name]);
            }
            let switched = git(journal, &["switch", local])?;
            // The local branch is behind the remote branch, with no commit of its own: move it
            // forward. If it has diverged, leave it alone: that is for the user to decide.
            let there = BranchRef::Remote(name.clone());
            let (ahead, behind) = apart(journal, repo, &here, &there)?;
            if ahead == 0 && behind > 0 {
                return git(journal, &["merge", "--ff-only", &there.full()]);
            }
            Ok(switched)
        }
        RefOp::Detach { sha } => {
            check_sha(sha)?;
            git(journal, &["switch", "--detach", sha])
        }
        RefOp::BranchCreate { name, start, switch } => {
            check_name(name)?;
            check_name(start)?;
            step(journal, repo, &["check-ref-format", "--branch", name])
                .map_err(|_| format!("“{name}” is not a valid branch name."))?;
            if *switch {
                git(journal, &["switch", "-c", name, start])
            } else {
                git(journal, &["branch", name, start])
            }
        }
        RefOp::BranchRename { name, new_name } => {
            check_name(name)?;
            check_name(new_name)?;
            git(journal, &["branch", "-m", name, new_name])
        }
        RefOp::BranchDelete { name, force } => {
            check_name(name)?;
            git(journal, &["branch", if *force { "-D" } else { "-d" }, name])
        }
        RefOp::RemoteBranchDelete { name } => {
            check_name(name)?;
            let (remote, branch) = split_remote(name)?;
            git(journal, &["push", remote, "--delete", branch])
        }
        RefOp::TagCreate { name, sha, message } => {
            check_name(name)?;
            check_sha(sha)?;
            step(journal, repo, &["check-ref-format", &format!("refs/tags/{name}")])
                .map_err(|_| format!("“{name}” is not a valid tag name."))?;
            let message = message.trim();
            if message.is_empty() {
                git(journal, &["tag", name, sha])
            } else {
                // Annotated tag: the message goes through the standard input.
                let opts = Opts { input: Some(message.as_bytes()), ..Opts::default() };
                step_with(journal, repo, &["tag", "-a", name, sha, "-F", "-"], opts).map(|out| report(&out))
            }
        }
        RefOp::TagDelete { name } => {
            check_name(name)?;
            git(journal, &["tag", "-d", name])
        }
        RefOp::TagPush { name } => {
            check_name(name)?;
            let remote = push_remote(journal, repo)?;
            git(journal, &["push", &remote, &format!("refs/tags/{name}")])
        }
        RefOp::TagDeleteRemote { name } => {
            check_name(name)?;
            let remote = push_remote(journal, repo)?;
            git(journal, &["push", &remote, "--delete", &format!("refs/tags/{name}")])
        }
        RefOp::StashPush { message } => {
            let message = message.trim();
            if message.is_empty() {
                git(journal, &["stash", "push", "-u"])
            } else {
                git(journal, &["stash", "push", "-u", "-m", message])
            }
        }
        RefOp::StashPop { index } => git(journal, &["stash", "pop", &format!("stash@{{{index}}}")]),
        RefOp::StashApply { index } => git(journal, &["stash", "apply", &format!("stash@{{{index}}}")]),
        RefOp::StashDrop { index } => git(journal, &["stash", "drop", &format!("stash@{{{index}}}")]),
    }
}

#[tauri::command]
pub async fn git_ref_op(repo: String, op: RefOp) -> Reply<String> {
    blocking(move |j| ref_op(j, Path::new(&repo), &op)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::ops::tests::three_commits;
    use crate::git::status;
    use crate::git::work::{commit, stage};
    use crate::secondary::git_cli::scratch::reading;
    use ramure_domain::git::model::refs::Relation;
    use ramure_domain::git::ports::primary::ReadRepository;

    #[test]
    fn local_changes_that_block_a_switch_are_listed() {
        let repo = three_commits("blockers");
        let dir = repo.0.as_path();
        let mut j = Vec::new();
        repo.git(&["branch", "before", "HEAD~1"]);
        repo.git(&["branch", "here"]);
        repo.write("b.txt", "other\n");
        stage(&mut j, dir, &["b.txt".into()]).unwrap();
        commit(&mut j, dir, "four", false).unwrap();

        let blockers = |name: &str| reading().switch_blockers(&repo.at(), name, false).unwrap().data;
        // Nothing changed: nothing prevents a switch.
        assert!(blockers("before").is_empty());

        // “b.txt” is changed, and it differs between HEAD and both branches: it blocks.
        repo.write("b.txt", "in progress\n");
        assert_eq!(blockers("here"), vec!["b.txt".to_string()]);
        assert!(ref_op(&mut j, dir, &RefOp::Switch { name: "here".into() }).is_err());

        // “a.txt” is changed, but the same between HEAD and “here”: git carries it along.
        repo.git(&["checkout", "--", "b.txt"]);
        repo.write("a.txt", "1\n2\n3\nin progress\n");
        assert!(blockers("here").is_empty());
        assert_eq!(blockers("before"), vec!["a.txt".to_string()]);
        assert!(ref_op(&mut j, dir, &RefOp::Switch { name: "here".into() }).is_ok());
    }

    #[test]
    fn switching_to_a_remote_branch_updates_the_local_one() {
        let repo = three_commits("tracking");
        let dir = repo.0.as_path();
        let mut j = Vec::new();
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
        ref_op(&mut j, dir, &switch).unwrap();
        assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "main");
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), third);

        // Local branch ahead: the switch leaves it alone.
        origin(&second);
        assert_eq!(relation("origin/main"), Relation { local: Some("main".into()), ahead: 1, behind: 0 });
        ref_op(&mut j, dir, &switch).unwrap();
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), third);

        // Diverged branches: the switch happens, but the user chooses how to bring them together.
        repo.git(&["switch", "-q", "--detach", &second]);
        repo.write("b.txt", "remote\n");
        stage(&mut j, dir, &["b.txt".into()]).unwrap();
        commit(&mut j, dir, "remote", false).unwrap();
        origin(&repo.git(&["rev-parse", "HEAD"]));
        assert_eq!(relation("origin/main"), Relation { local: Some("main".into()), ahead: 1, behind: 1 });
        ref_op(&mut j, dir, &switch).unwrap();
        assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "main");
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), third);
    }

    #[test]
    fn branches_tags_and_stashes() {
        let repo = three_commits("refs");
        let dir = repo.0.as_path();
        let mut j = Vec::new();
        let head = repo.git(&["rev-parse", "HEAD"]);
        let git = reading();

        let create = RefOp::BranchCreate { name: "topic".into(), start: head.clone(), switch: true };
        ref_op(&mut j, dir, &create).unwrap();
        ref_op(&mut j, dir, &RefOp::BranchRename { name: "topic".into(), new_name: "topic/2".into() }).unwrap();
        let bad = RefOp::BranchCreate { name: "a..b".into(), start: head.clone(), switch: false };
        assert!(ref_op(&mut j, dir, &bad).is_err());
        assert!(ref_op(&mut j, dir, &RefOp::Switch { name: "--orphan".into() }).is_err());

        ref_op(&mut j, dir, &RefOp::TagCreate { name: "v1".into(), sha: head.clone(), message: String::new() }).unwrap();
        let annotated = RefOp::TagCreate { name: "v2".into(), sha: head.clone(), message: "version 2".into() };
        ref_op(&mut j, dir, &annotated).unwrap();

        repo.write("a.txt", "changed\n");
        repo.write("new.txt", "x\n");
        ref_op(&mut j, dir, &RefOp::StashPush { message: "in progress".into() }).unwrap();
        assert!(status(&mut j, dir).unwrap().unstaged.is_empty());

        let all = git.refs(&repo.at()).unwrap().data;
        let names: Vec<_> = all.branches.iter().map(|b| (b.name.as_str(), b.current)).collect();
        assert_eq!(names, vec![("main", false), ("topic/2", true)]);
        assert_eq!(all.tags.len(), 2);
        assert!(all.tags.iter().all(|t| t.sha == head));
        assert_eq!(all.stashes.len(), 1);
        assert!(all.stashes[0].message.ends_with("in progress"));
        assert!(git.stash_diff(&repo.at(), 0).unwrap().data.text.contains("+changed"));

        ref_op(&mut j, dir, &RefOp::StashPop { index: 0 }).unwrap();
        assert_eq!(status(&mut j, dir).unwrap().unstaged.len(), 2);
        ref_op(&mut j, dir, &RefOp::StashPush { message: String::new() }).unwrap();
        ref_op(&mut j, dir, &RefOp::StashDrop { index: 0 }).unwrap();

        ref_op(&mut j, dir, &RefOp::Switch { name: "main".into() }).unwrap();
        ref_op(&mut j, dir, &RefOp::BranchDelete { name: "topic/2".into(), force: false }).unwrap();
        ref_op(&mut j, dir, &RefOp::TagDelete { name: "v1".into() }).unwrap();
        let all = git.refs(&repo.at()).unwrap().data;
        assert_eq!(all.branches.len(), 1);
        assert_eq!(all.tags.len(), 1);
        assert!(all.stashes.is_empty());
    }
}
