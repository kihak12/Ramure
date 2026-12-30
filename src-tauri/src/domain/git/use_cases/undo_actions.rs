use std::sync::Arc;

use super::on_repository;
use crate::git::model::command_log::Reply;
use crate::git::model::operations::ResetMode;
use crate::git::model::undo::{DeletedBranch, FileSnap, Mark, Refusal, Step, Target, Undone, Why};
use crate::git::ports::primary::UndoActions;
use crate::git::ports::secondary::{Git, NotSwitched, Repository};

pub struct Undoing {
    pub git: Arc<dyn Git>,
}

impl UndoActions for Undoing {
    fn mark(&self, folder: &str, index: bool, changes: bool, name: Option<&str>) -> Reply<Mark> {
        on_repository(&*self.git, folder, |repo| {
            Ok(Mark {
                head: repo.current_commit(),
                branch: repo.current_branch(),
                index: if index { repo.keep_index() } else { None },
                snapshot: if changes { repo.keep_changes() } else { None },
                named: name.and_then(|name| repo.branch_commit(name)),
                upstream: name.and_then(|name| repo.upstream(name)),
            })
        })
    }

    fn keep_files(&self, folder: &str, tracked: &[String], untracked: &[String]) -> Reply<Vec<FileSnap>> {
        on_repository(&*self.git, folder, |repo| {
            let files = tracked.iter().map(|path| (path, true)).chain(untracked.iter().map(|path| (path, false)));
            files.map(|(path, tracked)| repo.keep_file(path, tracked)).collect()
        })
    }

    fn undo(&self, folder: &str, step: &Step) -> Reply<Undone> {
        on_repository(&*self.git, folder, |repo| undone(undo(repo, step)))
    }

    fn redo(&self, folder: &str, step: &Step) -> Reply<Undone> {
        on_repository(&*self.git, folder, |repo| undone(redo(repo, step)))
    }
}

/// Why a step stops.
enum Stop {
    Refused(Refusal),
    /// The message of git.
    Failed(String),
}

impl From<String> for Stop {
    fn from(message: String) -> Self {
        Stop::Failed(message)
    }
}

/// A refusal is an answer, not a failure.
fn undone(result: Result<(), Stop>) -> Result<Undone, String> {
    match result {
        Ok(()) => Ok(Undone { refused: None }),
        Err(Stop::Refused(refusal)) => Ok(Undone { refused: Some(refusal) }),
        Err(Stop::Failed(message)) => Err(message),
    }
}

fn refuse(why: Why, message: impl Into<String>) -> Result<(), Stop> {
    Err(Stop::Refused(Refusal { why, message: message.into() }))
}

const OVERWRITES: &str = "It would overwrite your uncommitted changes. Commit or stash them first.";

/// Takes the repository back to where it was before the action. Every check comes first: a step
/// that is refused has changed nothing.
fn undo(repo: &dyn Repository, step: &Step) -> Result<(), Stop> {
    match step {
        Step::Move { branch, before, after } => {
            check_branch_is_at(repo, branch, after)?;
            check_not_pushed(repo, branch, after, before)?;
            repo.move_branch(before, ResetMode::Soft)?;
        }
        Step::ResetMixed { branch, before, after, index } => {
            check_branch_is_at(repo, branch, after)?;
            if !repo.nothing_staged() {
                return refuse(Why::Changes, "The staged changes have changed since. Nothing was changed.");
            }
            check_not_pushed(repo, branch, after, before)?;
            repo.move_branch(before, ResetMode::Soft)?;
            repo.restore_index(index)?;
        }
        Step::ResetHard { branch, before, after, snapshot } => {
            check_branch_is_at(repo, branch, after)?;
            if !repo.is_clean() {
                return refuse(Why::Changes, OVERWRITES);
            }
            check_not_pushed(repo, branch, after, before)?;
            repo.move_branch(before, ResetMode::Hard)?;
            if let Some(changes) = snapshot {
                repo.restore_changes(changes)?;
            }
        }
        Step::Switch { from, to } => {
            check_head_is_at(repo, to)?;
            go_to(repo, from)?;
        }
        Step::BranchCreate { name, sha, from } => {
            check_same_commit(repo, name, sha)?;
            if let Some(from) = from {
                if repo.current_branch().as_ref() != Some(name) {
                    return refuse(Why::Moved, format!("You are no longer on {name}. Nothing was changed."));
                }
                go_to(repo, from)?;
            }
            repo.remove_branch(name)?;
        }
        Step::BranchDelete { name, sha, upstream } => {
            let branch = DeletedBranch { name: name.clone(), sha: sha.clone(), upstream: upstream.clone() };
            bring_back(repo, &[branch])?;
        }
        Step::BranchesDelete { branches } => bring_back(repo, branches)?,
        Step::BranchRename { from, to } => rename(repo, to, from)?,
        Step::Discard { files } => {
            // Each one is as the discard left it: a tracked file as in the index, another one gone.
            let as_left = |file: &&FileSnap| if file.tracked { repo.is_unchanged(&file.path) } else { !repo.is_there(&file.path) };
            if let Some(file) = files.iter().find(|file| !as_left(file)) {
                return refuse(Why::Changes, format!("{} has changed since: undoing would overwrite it. Nothing was changed.", file.path));
            }
            for file in files {
                repo.restore_file(file)?;
            }
        }
    }
    Ok(())
}

/// Runs the action again, from where it was undone. The checks come first here too, but for one: only
/// git knows whether it can switch to a new branch, once this one is made. When it cannot, the
/// branch goes away again.
fn redo(repo: &dyn Repository, step: &Step) -> Result<(), Stop> {
    match step {
        Step::Move { branch, before, after } => {
            check_branch_is_at(repo, branch, before)?;
            repo.move_branch(after, ResetMode::Soft)?;
        }
        Step::ResetMixed { branch, before, after, .. } => {
            check_branch_is_at(repo, branch, before)?;
            repo.move_branch(after, ResetMode::Mixed)?;
        }
        Step::ResetHard { branch, before, after, snapshot } => {
            check_branch_is_at(repo, branch, before)?;
            // The changes that it deletes must be those that the undo brought back.
            let same = match (snapshot, repo.keep_changes()) {
                (None, None) => true,
                (Some(kept), Some(now)) => repo.same_changes(kept, &now),
                _ => false,
            };
            if !same {
                return refuse(Why::Changes, "Your uncommitted changes have changed since: redoing the reset would delete them. Commit or stash them first.");
            }
            repo.move_branch(after, ResetMode::Hard)?;
        }
        Step::Switch { from, to } => {
            check_head_is_at(repo, from)?;
            go_to(repo, to)?;
        }
        Step::BranchCreate { name, sha, from } => {
            check_is_free(repo, name)?;
            if let Some(from) = from {
                check_head_is_at(repo, from)?;
            }
            repo.restore_branch(name, sha)?;
            if from.is_some() {
                let created = Target { branch: Some(name.clone()), sha: sha.clone() };
                go_to(repo, &created).inspect_err(|_| {
                    // If this fails too, why the switch did is what matters.
                    let _ = repo.remove_branch(name);
                })?;
            }
        }
        Step::BranchDelete { name, sha, upstream } => {
            let branch = DeletedBranch { name: name.clone(), sha: sha.clone(), upstream: upstream.clone() };
            delete_again(repo, &[branch])?;
        }
        Step::BranchesDelete { branches } => delete_again(repo, branches)?,
        Step::BranchRename { from, to } => rename(repo, from, to)?,
        Step::Discard { files } => {
            // Each one is as the undo gave it back.
            let as_given = |file: &&FileSnap| match &file.blob {
                Some(content) => repo.content_name(&file.path).as_ref() == Some(content),
                None => !repo.is_there(&file.path),
            };
            if let Some(file) = files.iter().find(|file| !as_given(file)) {
                return refuse(Why::Changes, format!("{} has changed since: discarding again would lose it. Nothing was changed.", file.path));
            }
            let paths = |tracked: bool| files.iter().filter(|file| file.tracked == tracked).map(|file| file.path.clone()).collect::<Vec<_>>();
            let (tracked, untracked) = (paths(true), paths(false));
            if !tracked.is_empty() {
                repo.restore(&tracked)?;
            }
            if !untracked.is_empty() {
                repo.delete_untracked(&untracked)?;
            }
        }
    }
    Ok(())
}

/// `branch` is the current one, and at `sha`.
fn check_branch_is_at(repo: &dyn Repository, branch: &str, sha: &str) -> Result<(), Stop> {
    if repo.current_branch().as_deref() != Some(branch) {
        return refuse(Why::Moved, format!("You are no longer on {branch}. Nothing was changed."));
    }
    if repo.current_commit().as_deref() != Some(sha) {
        return refuse(Why::Moved, format!("{branch} has moved since. Nothing was changed."));
    }
    Ok(())
}

/// Moving `branch` from `from` back to `to` takes off it no commit that its remote branch has.
fn check_not_pushed(repo: &dyn Repository, branch: &str, from: &str, to: &str) -> Result<(), Stop> {
    if repo.holds(to, from) {
        return Ok(());
    }
    match repo.upstream(branch) {
        Some(upstream) if repo.holds(&upstream, from) => {
            refuse(Why::Pushed, format!("It is already pushed to {upstream}: undoing it would need a force push."))
        }
        _ => Ok(()),
    }
}

fn check_head_is_at(repo: &dyn Repository, target: &Target) -> Result<(), Stop> {
    let branch = repo.current_branch();
    // On a branch, it may have moved: switching away from it loses nothing.
    let there = branch == target.branch && (branch.is_some() || repo.current_commit().unwrap_or_default() == target.sha);
    if there { Ok(()) } else { refuse(Why::Moved, "HEAD has moved since. Nothing was changed.") }
}

fn check_same_commit(repo: &dyn Repository, name: &str, sha: &str) -> Result<(), Stop> {
    if repo.branch_commit(name).as_deref() == Some(sha) {
        return Ok(());
    }
    refuse(Why::Moved, format!("{name} has moved since. Nothing was changed."))
}

fn check_is_free(repo: &dyn Repository, name: &str) -> Result<(), Stop> {
    if repo.branch_commit(name).is_none() {
        return Ok(());
    }
    refuse(Why::Moved, format!("A branch named {name} exists again. Nothing was changed."))
}

fn go_to(repo: &dyn Repository, target: &Target) -> Result<(), Stop> {
    match repo.go_to(target) {
        Ok(()) => Ok(()),
        Err(NotSwitched::Changes) => refuse(Why::Changes, OVERWRITES),
        Err(NotSwitched::Failed(message)) => Err(Stop::Failed(message)),
    }
}

/// Brings deleted branches back, all of them or none.
fn bring_back(repo: &dyn Repository, branches: &[DeletedBranch]) -> Result<(), Stop> {
    for branch in branches {
        check_is_free(repo, &branch.name)?;
    }
    for branch in branches {
        repo.restore_branch(&branch.name, &branch.sha)?;
        if let Some(upstream) = &branch.upstream {
            repo.follow(&branch.name, upstream);
        }
    }
    Ok(())
}

/// Deletes these branches again, all of them or none.
fn delete_again(repo: &dyn Repository, branches: &[DeletedBranch]) -> Result<(), Stop> {
    let current = repo.current_branch();
    for DeletedBranch { name, sha, .. } in branches {
        check_same_commit(repo, name, sha)?;
        if current.as_ref() == Some(name) {
            return refuse(Why::Moved, format!("You are on {name}: it cannot be deleted. Nothing was changed."));
        }
    }
    for branch in branches {
        repo.remove_branch(&branch.name)?;
    }
    Ok(())
}

fn rename(repo: &dyn Repository, now: &str, then: &str) -> Result<(), Stop> {
    if repo.branch_commit(now).is_none() || repo.branch_commit(then).is_some() {
        return refuse(Why::Moved, format!("The branches have changed since: {now} is gone, or {then} exists. Nothing was changed."));
    }
    repo.rename_branch(now, then)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::change_repository::tests::SHOP;
    use super::*;
    use crate::git::model::changes::{FileChange, Status};
    use crate::git::model::refs::Branch;
    use crate::memory::git::{MemoryGit, MemoryRepo, asked, branch, commit};

    /// `main` holds three commits, and is the current branch. Its remote branch has the first one.
    fn shop() -> MemoryRepo {
        MemoryRepo {
            commits: vec![commit("c3", &["b2"]), commit("b2", &["a1"]), commit("a1", &[])],
            branch: Some("main".into()),
            locals: vec![Branch { upstream: Some("origin/main".into()), ..branch("main", "b2") }],
            remote_branches: vec![("origin/main".into(), "a1".into())],
            ..MemoryRepo::default()
        }
    }

    /// The same one, with `main` at another commit.
    fn main_at(sha: &str) -> MemoryRepo {
        let mut repo = shop();
        repo.locals[0].sha = sha.into();
        repo
    }

    /// The same one, with other branches.
    fn with(others: &[(&str, &str)]) -> MemoryRepo {
        let mut repo = shop();
        repo.locals.extend(others.iter().map(|(name, sha)| branch(name, sha)));
        repo
    }

    fn on(name: &str, repo: MemoryRepo) -> MemoryRepo {
        MemoryRepo { branch: Some(name.into()), ..repo }
    }

    fn detached(sha: &str) -> MemoryRepo {
        MemoryRepo { branch: None, detached: Some(sha.into()), ..shop() }
    }

    /// All the commits of `main` are on the remote.
    fn pushed(repo: MemoryRepo) -> MemoryRepo {
        MemoryRepo { remote_branches: vec![("origin/main".into(), "c3".into())], ..repo }
    }

    fn change(path: &str, kind: &'static str) -> FileChange {
        FileChange { path: path.into(), old_path: None, kind, lines: None, versions: None }
    }

    fn staged(repo: MemoryRepo) -> MemoryRepo {
        MemoryRepo { status: Status { staged: vec![change("a.rs", "modified")], ..Status::default() }, ..repo }
    }

    fn edited(path: &str, repo: MemoryRepo) -> MemoryRepo {
        MemoryRepo { status: Status { unstaged: vec![change(path, "modified")], ..Status::default() }, ..repo }
    }

    // The actions: each one went from `a1` to `b2`, or the reverse for a reset.

    fn committed() -> Step {
        Step::Move { branch: "main".into(), before: "a1".into(), after: "b2".into() }
    }

    fn mixed() -> Step {
        Step::ResetMixed { branch: "main".into(), before: "b2".into(), after: "a1".into(), index: "tree".into() }
    }

    fn hard(changes: Option<&str>) -> Step {
        Step::ResetHard { branch: "main".into(), before: "b2".into(), after: "a1".into(), snapshot: changes.map(String::from) }
    }

    fn head(branch: Option<&str>, sha: &str) -> Target {
        Target { branch: branch.map(String::from), sha: sha.into() }
    }

    fn switched() -> Step {
        Step::Switch { from: head(Some("topic"), "a1"), to: head(Some("main"), "b2") }
    }

    fn detached_at(sha: &str) -> Step {
        Step::Switch { from: head(Some("main"), "b2"), to: head(None, sha) }
    }

    fn created(from: Option<Target>) -> Step {
        Step::BranchCreate { name: "topic".into(), sha: "a1".into(), from }
    }

    fn deleted() -> Step {
        Step::BranchDelete { name: "topic".into(), sha: "a1".into(), upstream: Some("origin/topic".into()) }
    }

    fn cleaned() -> Step {
        let branch = |name: &str, upstream: Option<&str>| DeletedBranch { name: name.into(), sha: "a1".into(), upstream: upstream.map(String::from) };
        Step::BranchesDelete { branches: vec![branch("topic", None), branch("spike", Some("origin/spike"))] }
    }

    fn renamed() -> Step {
        Step::BranchRename { from: "topic".into(), to: "subject".into() }
    }

    /// `a.rs` had changes, `new.rs` was not tracked, and `gone.rs` had been deleted.
    fn discarded() -> Step {
        let file = |path: &str, content: Option<&str>, tracked| FileSnap { path: path.into(), blob: content.map(String::from), exec: false, tracked };
        Step::Discard { files: vec![file("a.rs", Some("edited"), true), file("new.rs", Some("new"), false), file("gone.rs", None, true)] }
    }

    /// The files as this undo gives them back.
    fn with_files(files: &[(&'static str, &'static str)]) -> MemoryRepo {
        MemoryRepo { files: files.to_vec(), ..shop() }
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Way {
        Undo,
        Redo,
    }
    use Way::{Redo, Undo};

    fn run(way: Way, repo: MemoryRepo, step: &Step) -> Reply<Undone> {
        let undoing = Undoing { git: MemoryGit::of(repo) };
        if way == Undo { undoing.undo(SHOP, step) } else { undoing.redo(SHOP, step) }
    }

    #[test]
    fn an_action_is_undone_and_redone() {
        let main = || head(Some("main"), "b2");
        for (way, repo, step, steps) in [
            (Undo, main_at("b2"), committed(), vec!["move_branch a1 Soft"]),
            (Redo, main_at("a1"), committed(), vec!["move_branch b2 Soft"]),
            (Undo, main_at("a1"), mixed(), vec!["move_branch b2 Soft", "restore_index tree"]),
            (Redo, main_at("b2"), mixed(), vec!["move_branch a1 Mixed"]),
            (Undo, main_at("a1"), hard(None), vec!["move_branch b2 Hard"]),
            (Redo, main_at("b2"), hard(None), vec!["move_branch a1 Hard"]),
            (Undo, main_at("a1"), hard(Some("wip")), vec!["move_branch b2 Hard", "restore_changes wip"]),
            (Redo, MemoryRepo { in_progress: Some("wip"), ..main_at("b2") }, hard(Some("wip")), vec!["move_branch a1 Hard"]),
            (Undo, shop(), switched(), vec!["go_to topic"]),
            (Redo, on("topic", with(&[("topic", "a1")])), switched(), vec!["go_to main"]),
            (Undo, detached("a1"), detached_at("a1"), vec!["go_to main"]),
            (Redo, shop(), detached_at("a1"), vec!["go_to a1"]),
            (Undo, with(&[("topic", "a1")]), created(None), vec!["remove_branch topic"]),
            (Redo, shop(), created(None), vec!["restore_branch topic a1"]),
            (Undo, on("topic", with(&[("topic", "a1")])), created(Some(main())), vec!["go_to main", "remove_branch topic"]),
            (Redo, shop(), created(Some(main())), vec!["restore_branch topic a1", "go_to topic"]),
            (Undo, shop(), deleted(), vec!["restore_branch topic a1", "follow topic origin/topic"]),
            (Redo, with(&[("topic", "a1")]), deleted(), vec!["remove_branch topic"]),
            (Undo, shop(), cleaned(), vec!["restore_branch topic a1", "restore_branch spike a1", "follow spike origin/spike"]),
            (Redo, with(&[("topic", "a1"), ("spike", "a1")]), cleaned(), vec!["remove_branch topic", "remove_branch spike"]),
            (Undo, with(&[("subject", "a1")]), renamed(), vec!["rename_branch subject topic"]),
            (Redo, with(&[("topic", "a1")]), renamed(), vec!["rename_branch topic subject"]),
            (Undo, shop(), discarded(), vec![r#"restore_file a.rs Some("edited")"#, r#"restore_file new.rs Some("new")"#, "restore_file gone.rs None"]),
            (Redo, with_files(&[("a.rs", "edited"), ("new.rs", "new")]), discarded(), vec!["restore a.rs gone.rs", "delete_untracked new.rs"]),
        ] {
            let done = run(way, repo, &step);
            assert_eq!(asked(&done), steps, "{way:?} {step:?}");
            assert_eq!(done.unwrap().data.refused, None);
        }
    }

    /// Every way for an undo or a redo to be refused, in the order of the actions.
    #[test]
    fn a_repository_that_changed_since_refuses_and_stays_as_it_is() {
        use Why::{Changes, Moved, Pushed};
        let topic = || with(&[("topic", "a1")]);
        let main = || Some(head(Some("main"), "b2"));
        let in_the_way = |repo: MemoryRepo| MemoryRepo { in_the_way: true, ..repo };
        let wip = |name: &'static str| MemoryRepo { in_progress: Some(name), ..main_at("b2") };
        let left_main = "You are no longer on main. Nothing was changed.";
        let main_moved = "main has moved since. Nothing was changed.";
        let head_moved = "HEAD has moved since. Nothing was changed.";
        let topic_moved = "topic has moved since. Nothing was changed.";
        let topic_exists = "A branch named topic exists again. Nothing was changed.";
        let is_pushed = "It is already pushed to origin/main: undoing it would need a force push.";
        let wip_changed = "Your uncommitted changes have changed since: redoing the reset would delete them. Commit or stash them first.";
        let subject_or_topic = "The branches have changed since: subject is gone, or topic exists. Nothing was changed.";
        let topic_or_subject = "The branches have changed since: topic is gone, or subject exists. Nothing was changed.";
        let refusals = [
            // A commit, an amend, a rewording, a soft reset.
            (Undo, on("topic", topic()), committed(), Moved, left_main),
            (Undo, detached("b2"), committed(), Moved, left_main),
            (Undo, main_at("c3"), committed(), Moved, main_moved),
            (Undo, pushed(main_at("b2")), committed(), Pushed, is_pushed),
            (Redo, on("topic", topic()), committed(), Moved, left_main),
            (Redo, main_at("c3"), committed(), Moved, main_moved),
            // A mixed reset.
            (Undo, on("topic", topic()), mixed(), Moved, left_main),
            (Undo, main_at("c3"), mixed(), Moved, main_moved),
            (Undo, staged(main_at("a1")), mixed(), Changes, "The staged changes have changed since. Nothing was changed."),
            (Redo, on("topic", topic()), mixed(), Moved, left_main),
            (Redo, main_at("c3"), mixed(), Moved, main_moved),
            // A hard reset.
            (Undo, on("topic", topic()), hard(None), Moved, left_main),
            (Undo, main_at("c3"), hard(None), Moved, main_moved),
            (Undo, staged(main_at("a1")), hard(None), Changes, OVERWRITES),
            (Undo, edited("a.rs", main_at("a1")), hard(None), Changes, OVERWRITES),
            (Redo, on("topic", topic()), hard(None), Moved, left_main),
            (Redo, main_at("c3"), hard(None), Moved, main_moved),
            (Redo, wip("other"), hard(Some("wip")), Changes, wip_changed),
            (Redo, wip("other"), hard(None), Changes, wip_changed),
            (Redo, main_at("b2"), hard(Some("wip")), Changes, wip_changed),
            // A switch.
            (Undo, on("topic", topic()), switched(), Moved, head_moved),
            (Undo, detached("b2"), switched(), Moved, head_moved),
            (Undo, detached("b2"), detached_at("a1"), Moved, head_moved),
            (Undo, in_the_way(shop()), switched(), Changes, OVERWRITES),
            (Redo, shop(), switched(), Moved, head_moved),
            (Redo, in_the_way(on("topic", topic())), switched(), Changes, OVERWRITES),
            // A new branch, switched to or not.
            (Undo, shop(), created(None), Moved, topic_moved),
            (Undo, with(&[("topic", "b2")]), created(None), Moved, topic_moved),
            (Undo, topic(), created(main()), Moved, "You are no longer on topic. Nothing was changed."),
            (Undo, in_the_way(on("topic", topic())), created(main()), Changes, OVERWRITES),
            (Redo, topic(), created(None), Moved, topic_exists),
            (Redo, detached("b2"), created(main()), Moved, head_moved),
            // A deleted branch.
            (Undo, topic(), deleted(), Moved, topic_exists),
            (Redo, shop(), deleted(), Moved, topic_moved),
            (Redo, with(&[("topic", "b2")]), deleted(), Moved, topic_moved),
            (Redo, on("topic", topic()), deleted(), Moved, "You are on topic: it cannot be deleted. Nothing was changed."),
            // Several ones: the other stays there too.
            (Undo, with(&[("spike", "a1")]), cleaned(), Moved, "A branch named spike exists again. Nothing was changed."),
            (Redo, topic(), cleaned(), Moved, "spike has moved since. Nothing was changed."),
            (Redo, on("spike", with(&[("topic", "a1"), ("spike", "a1")])), cleaned(), Moved, "You are on spike: it cannot be deleted. Nothing was changed."),
            // A renamed branch.
            (Undo, shop(), renamed(), Moved, subject_or_topic),
            (Undo, with(&[("topic", "a1"), ("subject", "a1")]), renamed(), Moved, subject_or_topic),
            (Redo, shop(), renamed(), Moved, topic_or_subject),
            (Redo, with(&[("topic", "a1"), ("subject", "a1")]), renamed(), Moved, topic_or_subject),
            // Discarded changes.
            (Undo, edited("a.rs", shop()), discarded(), Changes, "a.rs has changed since: undoing would overwrite it. Nothing was changed."),
            (Undo, with_files(&[("new.rs", "other")]), discarded(), Changes, "new.rs has changed since: undoing would overwrite it. Nothing was changed."),
            (Redo, with_files(&[("a.rs", "other"), ("new.rs", "new")]), discarded(), Changes, "a.rs has changed since: discarding again would lose it. Nothing was changed."),
            (Redo, with_files(&[("a.rs", "edited")]), discarded(), Changes, "new.rs has changed since: discarding again would lose it. Nothing was changed."),
            (Redo, with_files(&[("a.rs", "edited"), ("new.rs", "new"), ("gone.rs", "back")]), discarded(), Changes, "gone.rs has changed since: discarding again would lose it. Nothing was changed."),
        ];
        for (way, repo, step, why, message) in refusals {
            let refused = run(way, repo, &step);
            assert!(asked(&refused).is_empty(), "{way:?} {step:?}: {message}");
            assert_eq!(refused.unwrap().data.refused, Some(Refusal { why, message: message.into() }), "{way:?} {step:?}");
        }
    }

    #[test]
    fn a_new_branch_goes_away_when_it_cannot_be_switched_to() {
        let created = created(Some(head(Some("main"), "b2")));
        let refused = run(Redo, MemoryRepo { in_the_way: true, ..shop() }, &created);
        assert_eq!(asked(&refused), ["restore_branch topic a1", "remove_branch topic"]);
        assert_eq!(refused.unwrap().data.refused, Some(Refusal { why: Why::Changes, message: OVERWRITES.into() }));
        // A failure of git too, and its message is the one that is said.
        let refuses = vec![("go_to", "fatal: index.lock exists"), ("remove_branch", "error: checked out")];
        let failed = run(Redo, MemoryRepo { refuses, ..shop() }, &created);
        assert_eq!(asked(&failed), ["restore_branch topic a1", "go_to topic", "remove_branch topic"]);
        assert_eq!(failed.unwrap_err().message, "fatal: index.lock exists");
    }

    #[test]
    fn only_what_the_remote_has_cannot_be_taken_back() {
        let reset_back = Step::Move { branch: "main".into(), before: "c3".into(), after: "a1".into() };
        let undone = |repo: MemoryRepo, step: &Step| run(Undo, repo, step).unwrap().data.refused.map(|refusal| refusal.why);
        // The branch goes forward: it loses none of its commits, pushed or not.
        assert_eq!(undone(pushed(main_at("a1")), &reset_back), None);
        // The other resets too go through this check, when the commit was not on the way back.
        let aside = |repo: MemoryRepo| {
            let mut repo = pushed(repo);
            repo.commits.push(commit("d4", &["a1"]));
            repo.remote_branches[0].1 = "d4".into();
            repo
        };
        let elsewhere = |step: Step| match step {
            Step::ResetMixed { branch, before, index, .. } => Step::ResetMixed { branch, before, after: "d4".into(), index },
            Step::ResetHard { branch, before, snapshot, .. } => Step::ResetHard { branch, before, after: "d4".into(), snapshot },
            step => step,
        };
        for step in [mixed(), hard(None)] {
            let refused = run(Undo, aside(main_at("d4")), &elsewhere(step));
            assert!(asked(&refused).is_empty());
            assert_eq!(refused.unwrap().data.refused.unwrap().why, Why::Pushed);
        }
        // A remote branch that is gone, or none, has nothing to lose.
        assert_eq!(undone(MemoryRepo { remote_branches: vec![], ..main_at("b2") }, &committed()), None);
        let mut alone = pushed(main_at("b2"));
        alone.locals[0].upstream = None;
        assert_eq!(undone(alone, &committed()), None);
    }

    #[test]
    fn a_failure_of_git_is_not_a_refusal() {
        let failing = |what, repo: MemoryRepo| MemoryRepo { refuses: vec![(what, "fatal: index.lock exists")], ..repo };
        for (repo, step) in [(failing("move_branch", main_at("b2")), committed()), (failing("go_to", shop()), switched())] {
            assert_eq!(run(Undo, repo, &step).unwrap_err().message, "fatal: index.lock exists");
        }
        // A branch is back even when git does not let it follow its remote one again.
        assert_eq!(run(Undo, failing("follow", shop()), &deleted()).unwrap().data.refused, None);
    }

    #[test]
    fn a_mark_holds_what_is_asked_for() {
        let undoing = |repo| Undoing { git: MemoryGit::of(repo) };
        let repo = || MemoryRepo { in_progress: Some("wip"), ..shop() };
        let (at, on) = (Some("b2".to_string()), Some("main".to_string()));
        let bare = Mark { head: at.clone(), branch: on.clone(), ..Mark::default() };
        let marked = undoing(repo()).mark(SHOP, false, false, None);
        assert!(asked(&marked).is_empty(), "the command log leaves it out");
        assert_eq!(marked.unwrap().data, bare);
        let all = Mark { index: Some("tree of b2".into()), snapshot: Some("wip".into()), named: at, upstream: Some("origin/main".into()), ..bare };
        assert_eq!(undoing(repo()).mark(SHOP, true, true, Some("main")).unwrap().data, all);
        assert_eq!(undoing(repo()).mark(SHOP, false, false, Some("topic")).unwrap().data.named, None);
    }

    #[test]
    fn the_files_of_a_discard_are_kept_as_they_are() {
        let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        let undoing = Undoing { git: MemoryGit::of(with_files(&[("a.rs", "edited"), ("new.rs", "new")])) };
        let kept = undoing.keep_files(SHOP, &names(&["a.rs", "gone.rs"]), &names(&["new.rs"])).unwrap().data;
        let read: Vec<_> = kept.iter().map(|file| (file.path.as_str(), file.blob.as_deref(), file.tracked)).collect();
        assert_eq!(read, [("a.rs", Some("edited"), true), ("gone.rs", None, true), ("new.rs", Some("new"), false)]);
    }
}
