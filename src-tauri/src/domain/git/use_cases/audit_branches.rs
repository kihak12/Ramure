//! What each local branch holds that main does not (guidelines, 9.30): what the user reads before
//! deleting those whose work has landed.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::git::model::audit::{Audit, Audited, relative};
use crate::git::model::command_log::CommandLog;
use crate::git::model::names::check_name;
use crate::git::model::refs::{Branch, BranchRef, default_remote};
use crate::git::ports::secondary::{Git, Repository, Tip};

/// Main, here or on the remote.
struct Base {
    branch: BranchRef,
    tip: Tip,
    /// The local branches merged into it.
    merged: HashSet<String>,
}

/// What every branch is compared with.
struct Context {
    bases: Vec<Base>,
    /// The local branch that is main, compared with the remote only.
    local_base: Option<String>,
    merges_aside: bool,
    remote: Option<String>,
    remote_branches: HashSet<String>,
    /// The branches checked out in the other worktrees, each with where, as seen from this one.
    worktrees: HashMap<String, String>,
}

/// What a thread read, and the commands it ran.
type Part = (Vec<CommandLog>, Result<Vec<Audited>, String>);

/// Main: the default branch that the remote names, or else main, or else master; here, on the
/// remote, or both.
fn find_main(repo: &dyn Repository, remote: Option<&str>) -> Vec<(BranchRef, Tip)> {
    let pick = |name: &str| -> Vec<(BranchRef, Tip)> {
        let there = remote.map(|remote| BranchRef::Remote(format!("{remote}/{name}")));
        let both = [Some(BranchRef::Local(name.into())), there];
        both.into_iter().flatten().filter_map(|branch| repo.tip(&branch).map(|tip| (branch, tip))).collect()
    };
    let named = remote.and_then(|remote| repo.default_branch(remote));
    let names = named.as_deref().into_iter().chain(["main", "master"]);
    names.map(pick).find(|found| !found.is_empty()).unwrap_or_default()
}

fn other_worktrees(repo: &dyn Repository) -> HashMap<String, String> {
    // Without them, the branches are read all the same.
    let trees = repo.worktrees().unwrap_or_default();
    let here = Path::new(&trees.here);
    trees.branches.iter().filter(|(_, at)| *at != trees.here).map(|(name, at)| (name.clone(), relative(here, Path::new(at)))).collect()
}

/// Reads one branch. `None`: neither merged, nor its changes in main, nor gone, so not shown,
/// unless `wanted`.
fn read_one(repo: &dyn Repository, cx: &Context, b: &Branch, wanted: bool) -> Result<Option<Audited>, String> {
    let is_main = cx.local_base.as_deref() == Some(b.name.as_str());
    // The local main is compared with the remote one only.
    let against: Vec<&Base> = cx.bases.iter().filter(|base| !is_main || matches!(base.branch, BranchRef::Remote(_))).collect();
    let merged = against.iter().any(|base| base.merged.contains(&b.name));
    // Merging it would leave the tree of main as it is: its changes are there.
    let content = !merged && cx.merges_aside && against.iter().any(|base| repo.merged_tree(&base.tip.sha, &b.sha).as_ref() == Some(&base.tip.tree));
    if !(merged || content || b.gone || wanted) {
        return Ok(None);
    }
    let (lost, last_lost) = if merged || content { (0, None) } else { repo.only_on(&b.name, &b.sha)? };
    let remote_branch = match (&b.upstream, b.gone) {
        (Some(upstream), false) => Some(upstream.clone()),
        (None, _) => cx.remote.as_ref().map(|r| format!("{r}/{}", b.name)).filter(|r| cx.remote_branches.contains(r)),
        (Some(_), true) => None,
    };
    Ok(Some(Audited {
        name: b.name.clone(),
        sha: b.sha.clone(),
        upstream: b.upstream.clone(),
        gone: b.gone,
        remote_branch,
        merged,
        content,
        fresh: against.iter().any(|base| base.tip.sha == b.sha) && !repo.has_moved(&b.name),
        lost,
        last_lost,
        worktree: cx.worktrees.get(&b.name).cloned(),
    }))
}

/// `beside`: receives the commands of the threads that read the branches, after those of `repo`.
pub fn audit(git: &dyn Git, folder: &str, repo: &dyn Repository, only: Option<&str>, beside: &mut Vec<CommandLog>) -> Result<Audit, String> {
    if let Some(name) = only {
        check_name(name)?;
    }
    let (locals, remote_branches) = repo.branches()?;
    let remotes = repo.remotes()?;
    let remote = default_remote(&remotes).map(str::to_string);
    let main = find_main(repo, remote.as_deref());
    if main.is_empty() {
        return Err("No main branch to compare with: there is no main nor master, and the remote names no default branch.".into());
    }
    let bases = main
        .into_iter()
        .map(|(branch, tip)| repo.merged_into(&branch).map(|merged| Base { branch, tip, merged }))
        .collect::<Result<Vec<_>, _>>()?;
    let name_of = |here: bool| bases.iter().map(|base| &base.branch).find(|b| matches!(b, BranchRef::Local(_)) == here).map(|b| b.name().to_string());
    let (local_base, remote_base) = (name_of(true), name_of(false));
    let worktrees = other_worktrees(repo);
    let cx = Context { bases, local_base, merges_aside: repo.merges_aside(), remote, remote_branches, worktrees };
    let candidates: Vec<&Branch> = locals
        .iter()
        .filter(|b| match only {
            Some(name) => b.name == name,
            None => !b.current && cx.local_base.as_deref() != Some(b.name.as_str()),
        })
        .collect();
    if let Some(name) = only
        && candidates.is_empty()
    {
        return Err(format!("There is no branch {name} any more."));
    }
    // Each branch costs a merge and a walk of the history: the branches are read side by side.
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8);
    let size = candidates.len().div_ceil(workers).max(1);
    let parts: Vec<Part> = std::thread::scope(|scope| {
        let cx = &cx;
        let handles: Vec<_> = candidates
            .chunks(size)
            .map(|part| {
                scope.spawn(move || {
                    let repo = git.open(folder);
                    let read = part.iter().filter_map(|b| read_one(&*repo, cx, b, only.is_some()).transpose()).collect();
                    (repo.commands(), read)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| (Vec::new(), Err("Reading the branches stopped.".into())))).collect()
    });
    let mut branches = Vec::new();
    for (commands, read) in parts {
        beside.extend(commands);
        branches.extend(read?);
    }
    Ok(Audit { base: cx.local_base, remote_base, branches })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::git::{MemoryGit, MemoryRepo, branch, commit};

    fn read(repo: MemoryRepo, only: Option<&str>) -> (Result<Audit, String>, Vec<String>) {
        let git = MemoryGit::of(repo);
        let (repo, mut beside) = (git.open("/home/ada/shop"), Vec::new());
        let audit = audit(&*git, "/home/ada/shop", &*repo, only, &mut beside);
        let commands = repo.commands().into_iter().chain(beside).map(|log| log.command);
        (audit, commands.collect())
    }

    fn names(audit: &Audit) -> Vec<&str> {
        audit.branches.iter().map(|b| b.name.as_str()).collect()
    }

    fn find<'a>(audit: &'a Audit, name: &str) -> &'a Audited {
        audit.branches.iter().find(|b| b.name == name).unwrap_or_else(|| panic!("{name} is not in {:?}", names(audit)))
    }

    fn follows(upstream: &str, gone: bool, branch: Branch) -> Branch {
        Branch { upstream: Some(upstream.into()), gone, ..branch }
    }

    /// `main` is at m2, here and on the remote. Each other branch starts from m1.
    fn shop(locals: Vec<Branch>) -> MemoryRepo {
        let main = Branch { current: true, ..follows("origin/main", false, branch("main", "m2")) };
        MemoryRepo {
            root: Some("/home/ada/shop".into()),
            commits: vec![commit("b2", &["b1"]), commit("b1", &["m1"]), commit("a1", &["m1"]), commit("m2", &["m1"]), commit("m1", &[])],
            branch: Some("main".into()),
            locals: [vec![main], locals].concat(),
            remotes: vec!["origin".into()],
            remote_branches: vec![("origin/main".into(), "m2".into())],
            ..MemoryRepo::default()
        }
    }

    #[test]
    fn a_branch_is_listed_when_its_work_is_in_main_or_its_remote_branch_gone() {
        let mut repo = shop(vec![
            branch("merged", "m1"),
            branch("new", "m2"),
            branch("forwarded", "m2"),
            follows("origin/squashed", true, branch("squashed", "a1")),
            follows("origin/lost", true, branch("lost", "b2")),
        ]);
        repo.moved = vec!["forwarded".into()];
        repo.landed = vec![("m2".into(), "a1".into())];
        // `merged` was pushed without following its remote branch.
        repo.remote_branches.push(("origin/merged".into(), "m1".into()));
        let audit = read(repo, None).0.unwrap();
        assert_eq!((audit.base.as_deref(), audit.remote_base.as_deref()), (Some("main"), Some("origin/main")));
        assert_eq!(names(&audit), ["merged", "new", "forwarded", "squashed", "lost"]);

        let merged = find(&audit, "merged");
        assert!(merged.merged && !merged.content && !merged.fresh && merged.lost == 0);
        assert_eq!(merged.remote_branch.as_deref(), Some("origin/merged"));
        // Both are where main is: only the one that never moved holds no work yet.
        assert!(find(&audit, "new").fresh && !find(&audit, "forwarded").fresh);
        let squashed = find(&audit, "squashed");
        assert!(!squashed.merged && squashed.content && squashed.gone && squashed.remote_branch.is_none() && squashed.lost == 0);
        let lost = find(&audit, "lost");
        assert!(!lost.merged && !lost.content);
        assert_eq!((lost.lost, lost.last_lost.as_deref()), (2, Some("Subject of b2")));
    }

    #[test]
    fn a_branch_in_progress_is_read_only_when_it_is_asked_for() {
        let repo = || shop(vec![branch("topic", "b2"), branch("copy", "b1")]);
        assert!(read(repo(), None).0.unwrap().branches.is_empty());
        let one = read(repo(), Some("topic")).0.unwrap();
        assert_eq!(names(&one), ["topic"]);
        // The other branch holds b1.
        assert_eq!((one.branches[0].lost, one.branches[0].last_lost.as_deref()), (1, Some("Subject of b2")));
        assert_eq!(read(repo(), Some("missing")).0.unwrap_err(), "There is no branch missing any more.");
    }

    #[test]
    fn main_is_the_branch_that_the_remote_names_or_main_or_master() {
        let bases = |names: &[&str], default: Option<&str>| {
            let mut repo = shop(vec![]);
            repo.locals = names.iter().map(|name| branch(name, "m2")).collect();
            repo.remote_branches.clear();
            repo.default_branch = default.map(String::from);
            read(repo, None).0.map(|audit| audit.base.unwrap())
        };
        assert_eq!(bases(&["master", "main", "develop"], Some("develop")).unwrap(), "develop");
        // The one it names is not here: a clone of one branch, for instance.
        assert_eq!(bases(&["master", "main"], Some("develop")).unwrap(), "main");
        assert_eq!(bases(&["master", "develop"], None).unwrap(), "master");
        assert!(bases(&["develop"], None).unwrap_err().starts_with("No main branch to compare with"));
    }

    #[test]
    fn the_local_main_is_compared_with_the_remote_one_only() {
        let mut repo = shop(vec![]);
        repo.commits.insert(0, commit("m3", &["m2"]));
        repo.locals[0].sha = "m3".into();
        let audit = read(repo, Some("main")).0.unwrap();
        // It is merged into itself, which says nothing.
        assert!(!audit.branches[0].merged);
        assert_eq!((audit.branches[0].lost, audit.branches[0].last_lost.as_deref()), (0, None), "HEAD holds its commit");
    }

    #[test]
    fn without_a_merge_aside_a_squashed_branch_is_not_recognized() {
        let mut repo = shop(vec![follows("origin/squashed", true, branch("squashed", "a1"))]);
        repo.landed = vec![("m2".into(), "a1".into())];
        repo.old_git = true;
        let (audit, commands) = read(repo, None);
        assert!(!audit.unwrap().branches[0].content);
        assert!(!commands.iter().any(|c| c.starts_with("merged_tree")), "{commands:?}");
    }

    #[test]
    fn a_branch_of_another_worktree_says_where() {
        let mut repo = shop(vec![branch("hotfix", "m1")]);
        repo.worktrees = vec![("main".into(), "/home/ada/shop".into()), ("hotfix".into(), "/home/ada/shop-hotfix".into())];
        let audit = read(repo.clone(), None).0.unwrap();
        assert_eq!(find(&audit, "hotfix").worktree.as_deref(), Some("../shop-hotfix"));
        assert_eq!(read(repo, Some("main")).0.unwrap().branches[0].worktree, None);
    }

    /// They are read side by side, by up to eight threads.
    #[test]
    fn the_branches_and_the_command_log_keep_the_order_of_git() {
        let expected: Vec<String> = (10..50).map(|n| format!("b{n}")).collect();
        let repo = shop(expected.iter().map(|name| branch(name, "m2")).collect());
        let (audit, commands) = read(repo, None);
        assert_eq!(names(&audit.unwrap()), expected);
        let first = ["branches", "remotes", "merged_into refs/heads/main", "merged_into refs/remotes/origin/main", "worktrees"];
        assert_eq!(commands[..5], first);
        assert_eq!(commands[5..], expected.iter().map(|name| format!("has_moved {name}")).collect::<Vec<_>>());
    }
}
