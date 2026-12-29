//! The branches, the tags and the stashes.

use crate::git::model::names::{check_name, check_sha, split_remote};
use crate::git::model::refs::{BranchRef, RefOp, default_remote};
use crate::git::ports::secondary::Repository;

/// The remote that a push names.
pub fn push_remote(repo: &dyn Repository) -> Result<String, String> {
    let remotes = repo.remotes()?;
    default_remote(&remotes).map(str::to_string).ok_or_else(|| "This repository has no remote. Add one with git remote add.".to_string())
}

pub fn change(repo: &dyn Repository, op: &RefOp) -> Result<String, String> {
    match op {
        RefOp::Switch { name } => {
            check_name(name)?;
            repo.switch(name)
        }
        RefOp::SwitchRemote { name } => switch_remote(repo, name),
        RefOp::Detach { sha } => {
            check_sha(sha)?;
            repo.detach(sha)
        }
        RefOp::BranchCreate { name, start, switch } => {
            check_name(name)?;
            check_name(start)?;
            if !repo.is_branch_name(name) {
                return Err(format!("“{name}” is not a valid branch name."));
            }
            repo.create_branch(name, start, *switch)
        }
        RefOp::BranchRename { name, new_name } => {
            check_name(name)?;
            check_name(new_name)?;
            repo.rename_branch(name, new_name)
        }
        RefOp::BranchDelete { name, force } => {
            check_name(name)?;
            repo.delete_branch(name, *force)
        }
        RefOp::RemoteBranchDelete { name } => {
            check_name(name)?;
            let (remote, branch) = split_remote(name)?;
            repo.delete_remote_branch(remote, branch)
        }
        RefOp::TagCreate { name, sha, message } => {
            check_name(name)?;
            check_sha(sha)?;
            if !repo.is_tag_name(name) {
                return Err(format!("“{name}” is not a valid tag name."));
            }
            repo.create_tag(name, sha, given(message))
        }
        RefOp::TagDelete { name } => {
            check_name(name)?;
            repo.delete_tag(name)
        }
        RefOp::TagPush { name } => {
            check_name(name)?;
            repo.push_tag(&push_remote(repo)?, name)
        }
        RefOp::TagDeleteRemote { name } => {
            check_name(name)?;
            repo.delete_remote_tag(&push_remote(repo)?, name)
        }
        RefOp::StashPush { message } => repo.stash(given(message)),
        RefOp::StashPop { index } => repo.pop_stash(*index),
        RefOp::StashApply { index } => repo.apply_stash(*index),
        RefOp::StashDrop { index } => repo.drop_stash(*index),
    }
}

/// The message of a tag or of a stash, which may have none.
fn given(message: &str) -> Option<&str> {
    Some(message.trim()).filter(|message| !message.is_empty())
}

fn switch_remote(repo: &dyn Repository, name: &str) -> Result<String, String> {
    check_name(name)?;
    let (_, local) = split_remote(name)?;
    let here = BranchRef::Local(local.into());
    if !repo.exists(&here) {
        return repo.switch_tracking(name);
    }
    let switched = repo.switch(local)?;
    // The local branch is behind the remote branch, with no commit of its own: move it
    // forward. If it has diverged, leave it alone: that is for the user to decide.
    let there = BranchRef::Remote(name.into());
    let (ahead, behind) = repo.apart(&here, &there)?;
    if ahead == 0 && behind > 0 { repo.fast_forward(&there) } else { Ok(switched) }
}

#[cfg(test)]
mod tests {
    use super::super::change_repository::tests::{SHOP, changing};
    use super::*;
    use crate::git::ports::primary::ChangeRepository;
    use crate::memory::git::{MemoryRepo, asked, branch, commit};

    /// c3 → c2 → c1, and `side` → c2; `main` and `origin/main` where they are asked for.
    fn shop(main: &str, there: &str) -> MemoryRepo {
        MemoryRepo {
            commits: vec![commit("side", &["c2"]), commit("c3", &["c2"]), commit("c2", &["c1"]), commit("c1", &[])],
            locals: vec![branch("main", main)],
            remotes: vec!["origin".into()],
            remote_branches: vec![("origin/main".into(), there.into()), ("origin/feat/x".into(), "c2".into())],
            ..MemoryRepo::default()
        }
    }

    #[test]
    fn switching_to_a_remote_branch_brings_the_local_one_forward() {
        let switch = |repo: MemoryRepo, name: &str| changing(repo).change_refs(SHOP, &RefOp::SwitchRemote { name: name.into() });
        // No local branch of that name: it is created.
        assert_eq!(asked(&switch(shop("c3", "c3"), "origin/feat/x")), ["switch_tracking origin/feat/x"]);
        // Behind, with nothing of its own: it goes to the commit of the remote branch.
        let apart = "apart refs/heads/main refs/remotes/origin/main";
        assert_eq!(asked(&switch(shop("c2", "c3"), "origin/main")), ["switch main", apart, "fast_forward refs/remotes/origin/main"]);
        // Up to date, ahead, or diverged: it is left alone.
        for (here, there) in [("c3", "c3"), ("c3", "c2"), ("side", "c3")] {
            let switched = switch(shop(here, there), "origin/main");
            assert_eq!(asked(&switched), ["switch main", apart], "{here} and {there}");
            assert_eq!(switched.unwrap().data, "switch main", "the answer is that of the switch");
        }
        // A switch that git refuses goes no further.
        let refused = switch(MemoryRepo { refuses: vec![("switch", "would be overwritten")], ..shop("c2", "c3") }, "origin/main");
        assert_eq!(asked(&refused), ["switch main"]);
        assert!(asked(&switch(shop("c3", "c3"), "main")).is_empty(), "a remote branch names its remote");
    }

    #[test]
    fn a_name_that_git_refuses_creates_nothing() {
        let create = RefOp::BranchCreate { name: "a..b".into(), start: "main".into(), switch: true };
        let refused = changing(MemoryRepo { refuses: vec![("is_branch_name", "")], ..shop("c3", "c3") }).change_refs(SHOP, &create);
        assert_eq!(asked(&refused), ["is_branch_name a..b"]);
        assert_eq!(refused.unwrap_err().message, "“a..b” is not a valid branch name.");
        assert_eq!(asked(&changing(shop("c3", "c3")).change_refs(SHOP, &create))[1], "create_branch a..b main true");

        let create = RefOp::TagCreate { name: "v 1".into(), sha: "abcd1".into(), message: String::new() };
        let refused = changing(MemoryRepo { refuses: vec![("is_tag_name", "")], ..shop("c3", "c3") }).change_refs(SHOP, &create);
        assert_eq!(asked(&refused), ["is_tag_name v 1"]);
        assert_eq!(refused.unwrap_err().message, "“v 1” is not a valid tag name.");
    }

    #[test]
    fn what_could_pass_for_an_option_never_reaches_git() {
        let bad = || "-f".to_string();
        let fine = || "topic".to_string();
        let git = changing(shop("c3", "c3"));
        for op in [
            RefOp::Switch { name: bad() },
            RefOp::SwitchRemote { name: "-f/main".into() },
            RefOp::Detach { sha: bad() },
            RefOp::BranchCreate { name: bad(), start: fine(), switch: false },
            RefOp::BranchCreate { name: fine(), start: bad(), switch: false },
            RefOp::BranchRename { name: bad(), new_name: fine() },
            RefOp::BranchRename { name: fine(), new_name: bad() },
            RefOp::BranchDelete { name: bad(), force: true },
            RefOp::RemoteBranchDelete { name: "-f/main".into() },
            RefOp::RemoteBranchDelete { name: fine() },
            RefOp::TagCreate { name: bad(), sha: "abcd1".into(), message: String::new() },
            RefOp::TagCreate { name: fine(), sha: bad(), message: String::new() },
            RefOp::TagDelete { name: bad() },
            RefOp::TagPush { name: bad() },
            RefOp::TagDeleteRemote { name: bad() },
        ] {
            let refused = git.change_refs(SHOP, &op);
            assert!(asked(&refused).is_empty() && refused.is_err(), "{op:?}");
        }
    }

    #[test]
    fn a_blank_message_is_no_message() {
        let git = changing(shop("c3", "c3"));
        let tag = |message: &str| git.change_refs(SHOP, &RefOp::TagCreate { name: "v1".into(), sha: "abcd1".into(), message: message.into() });
        assert_eq!(asked(&tag(" \n"))[1], "create_tag v1 abcd1 None");
        assert_eq!(asked(&tag(" First "))[1], "create_tag v1 abcd1 Some(\"First\")");
        let stash = |message: &str| git.change_refs(SHOP, &RefOp::StashPush { message: message.into() });
        assert_eq!(asked(&stash("  ")), ["stash None"]);
        assert_eq!(asked(&stash(" wip ")), ["stash Some(\"wip\")"]);
    }

    #[test]
    fn a_tag_goes_to_the_default_remote() {
        let push = || RefOp::TagPush { name: "v1".into() };
        let git = changing(MemoryRepo { remotes: vec!["fork".into(), "origin".into()], ..shop("c3", "c3") });
        assert_eq!(asked(&git.change_refs(SHOP, &push())), ["remotes", "push_tag origin v1"]);
        assert_eq!(asked(&git.change_refs(SHOP, &RefOp::TagDeleteRemote { name: "v1".into() })), ["remotes", "delete_remote_tag origin v1"]);
        let nowhere = changing(MemoryRepo { remotes: vec![], ..shop("c3", "c3") }).change_refs(SHOP, &push());
        assert!(nowhere.unwrap_err().message.starts_with("This repository has no remote."));
        // A remote branch says its own.
        let delete = RefOp::RemoteBranchDelete { name: "fork/feat/x".into() };
        assert_eq!(asked(&git.change_refs(SHOP, &delete)), ["delete_remote_branch fork feat/x"]);
    }
}
