use std::sync::Arc;

use super::on_repository;
use super::operations::{back_up, guarded};
use crate::git::model::command_log::Reply;
use crate::git::model::names::check_sha;
use crate::git::model::operations::Outcome;
use crate::git::model::rewriting::{PlanCommit, RebasePlan, Replay, Reworded, TodoItem, replays};
use crate::git::ports::primary::RewriteHistory;
use crate::git::ports::secondary::{Git, Repository};
use crate::shared::ports::secondary::Clock;

pub struct Rewriting {
    pub git: Arc<dyn Git>,
    pub clock: Arc<dyn Clock>,
}

impl RewriteHistory for Rewriting {
    fn rebase_plan(&self, folder: &str, sha: &str) -> Reply<RebasePlan> {
        on_repository(&*self.git, folder, |repo| plan(repo, sha))
    }

    fn rebase(&self, folder: &str, base: Option<&str>, todo: &[TodoItem]) -> Reply<Outcome> {
        on_repository(&*self.git, folder, |repo| {
            base.map_or(Ok(()), check_sha)?;
            replay(repo, &*self.clock, base, &replays(todo)?)
        })
    }

    fn reword(&self, folder: &str, sha: &str, message: &str) -> Reply<Reworded> {
        on_repository(&*self.git, folder, |repo| reword(repo, &*self.clock, sha, message))
    }
}

fn plan(repo: &dyn Repository, sha: &str) -> Result<RebasePlan, String> {
    check_sha(sha)?;
    if !repo.is_on_current_branch(sha) {
        return Err("This commit is not on the current branch. Switch to a branch that contains it.".into());
    }
    let base = repo.parents(sha)?.into_iter().next();
    let commits = repo.written_after(base.as_deref())?;
    if commits.iter().any(|commit| commit.is_merge) {
        return Err("The range contains a merge commit, which an interactive rebase would flatten. Choose a more recent commit.".into());
    }
    let commits = commits.into_iter().map(|commit| PlanCommit::of(commit.sha, &commit.message)).collect();
    Ok(RebasePlan { base, commits, pushed: repo.is_on_a_remote(sha)? })
}

fn replay(repo: &dyn Repository, clock: &dyn Clock, onto: Option<&str>, commits: &[(String, Replay)]) -> Result<Outcome, String> {
    back_up(repo, clock)?;
    guarded(repo, repo.replay(onto, commits))
}

/// Refused while an operation is stopped, for a commit that is not on the current branch, when a
/// merge commit lies on the way, and, for an older commit than HEAD, when tracked files have
/// uncommitted changes or HEAD is detached. The interface says these before the click; they are
/// checked here again.
fn reword(repo: &dyn Repository, clock: &dyn Clock, sha: &str, message: &str) -> Result<Reworded, String> {
    check_sha(sha)?;
    let message = message.trim();
    if message.is_empty() {
        return Err("Write a commit message.".into());
    }
    if let Some(operation) = repo.operation() {
        return Err(format!("A {} is in progress. Continue or abort it before rewording.", operation.name()));
    }
    let target = repo.commit_named(sha)?;
    if !repo.is_on_current_branch(&target) {
        return Err("This commit is not on the current branch. Switch to a branch that contains it to reword it.".into());
    }
    let head = repo.before_head(0)?;
    let pushed = repo.is_on_a_remote(&target)?;
    if target == head {
        repo.reword_last(message)?;
        return Ok(Reworded { sha: repo.before_head(0)?, replayed: 0, pushed });
    }

    let parents = repo.parents(&target)?;
    if parents.len() > 1 {
        return Err("This commit is a merge: only the last commit can be reworded when it is a merge.".into());
    }
    if repo.has_merge_after(&target)? {
        return Err("A merge commit lies between this commit and HEAD: rewording would flatten it. Choose a more recent commit.".into());
    }
    if repo.is_detached() {
        return Err("HEAD is detached: there is no branch to save before replaying. Switch to a branch to reword an older commit.".into());
    }
    if repo.has_changes()? {
        return Err("Uncommitted changes are in the way: replaying commits needs a clean working directory. Stash or commit them first.".into());
    }
    let after = repo.commits_after(&target)?;
    let replayed = after.len();
    let mut commits = vec![(target, Replay::Reword(message.into()))];
    commits.extend(after.into_iter().map(|sha| (sha, Replay::Pick)));
    let outcome = replay(repo, clock, parents.first().map(String::as_str), &commits)?;
    if outcome.stopped.is_some() {
        return Err(format!(
            "The rewording stopped while replaying the commits: resolve the conflicts, then continue the rebase.\n{}",
            outcome.output
        ));
    }
    Ok(Reworded { sha: repo.before_head(replayed)?, replayed, pushed })
}

#[cfg(test)]
mod tests {
    use super::super::change_repository::tests::SHOP;
    use super::*;
    use crate::git::model::changes::{FileChange, Status};
    use crate::git::model::operations::Operation;
    use crate::memory::git::{MemoryGit, MemoryRepo, asked, branch, commit};
    use crate::memory::shared::Counter;

    fn rewriting(repo: MemoryRepo) -> Rewriting {
        Rewriting { git: MemoryGit::of(repo), clock: Arc::new(Counter::default()) }
    }

    /// `main` holds four commits; its remote branch has the first two.
    fn shop() -> MemoryRepo {
        MemoryRepo {
            commits: vec![commit("ddd4", &["ccc3"]), commit("ccc3", &["bbb2"]), commit("bbb2", &["aaa1"]), commit("aaa1", &[])],
            branch: Some("main".into()),
            locals: vec![branch("main", "ddd4")],
            remote_branches: vec![("origin/main".into(), "bbb2".into())],
            ..MemoryRepo::default()
        }
    }

    /// `ccc3` merges `side` in.
    fn merged() -> MemoryRepo {
        let commits = vec![commit("ddd4", &["ccc3"]), commit("ccc3", &["bbb2", "eee5"]), commit("eee5", &["aaa1"]), commit("bbb2", &["aaa1"]), commit("aaa1", &[])];
        MemoryRepo { commits, ..shop() }
    }

    fn item(action: &str, sha: &str) -> TodoItem {
        TodoItem { action: action.into(), sha: sha.into(), message: None }
    }

    /// What an operation changed.
    fn changed<T>(reply: &Reply<T>) -> Vec<&str> {
        let commands = reply.as_ref().map_or_else(|failed| &failed.commands, |done| &done.commands);
        commands.iter().filter(|log| !log.read).map(|log| log.command.as_str()).collect()
    }

    #[test]
    fn a_plan_goes_from_the_commit_to_the_last_one() {
        let plan = |sha: &str| rewriting(shop()).rebase_plan(SHOP, sha).unwrap().data;
        let shas = |plan: &RebasePlan| plan.commits.iter().map(|commit| commit.sha.clone()).collect::<Vec<_>>();
        let recent = plan("ccc3");
        assert_eq!((recent.base.as_deref(), recent.pushed), (Some("bbb2"), false));
        assert_eq!(shas(&recent), ["ccc3", "ddd4"]);
        assert_eq!(recent.commits[0].subject, "Subject of ccc3");
        // The remote has the second one: a force push will be needed. The first one has no parent.
        assert!(plan("bbb2").pushed);
        let all = plan("aaa1");
        assert_eq!((all.base.as_deref(), all.commits.len()), (None, 4));
    }

    #[test]
    fn a_plan_is_refused_when_a_rebase_would_lose_something() {
        let refused = |repo: MemoryRepo, sha: &str| rewriting(repo).rebase_plan(SHOP, sha).unwrap_err().message;
        let elsewhere = MemoryRepo { locals: vec![branch("main", "bbb2")], ..shop() };
        assert_eq!(refused(elsewhere, "ccc3"), "This commit is not on the current branch. Switch to a branch that contains it.");
        assert!(refused(merged(), "bbb2").starts_with("The range contains a merge commit"));
        assert!(refused(merged(), "ccc3").starts_with("The range contains a merge commit"));
        assert!(refused(shop(), "HEAD~2").contains("Invalid commit SHA"));
        assert_eq!(rewriting(merged()).rebase_plan(SHOP, "ddd4").unwrap().data.commits.len(), 1, "the merge is before");
    }

    #[test]
    fn a_rebase_replays_what_is_kept_after_a_backup() {
        let todo = [item("pick", "ddd4"), item("drop", "ccc3"), item("fixup", "bbb2")];
        let done = rewriting(shop()).rebase(SHOP, Some("aaa1"), &todo);
        assert_eq!(asked(&done), ["back_up main-19700101-000000", r#"replay Some("aaa1") [("ddd4", Pick), ("bbb2", Fixup)]"#]);
        assert_eq!(done.unwrap().data.stopped, None);
        // Detached, no branch moves.
        let detached = MemoryRepo { branch: None, detached: Some("ddd4".into()), ..shop() };
        assert_eq!(asked(&rewriting(detached).rebase(SHOP, None, &[item("pick", "ddd4")])), [r#"replay None [("ddd4", Pick)]"#]);

        let conflict = MemoryRepo { refuses: vec![("replay", "CONFLICT (content)")], ..shop() };
        let failed = rewriting(conflict.clone()).rebase(SHOP, None, &todo);
        assert_eq!(failed.unwrap_err().message, "CONFLICT (content)");
        let stopped = rewriting(MemoryRepo { stops: Some(Operation::Rebase), ..conflict }).rebase(SHOP, None, &todo);
        assert_eq!(stopped.unwrap().data, Outcome { output: "CONFLICT (content)".into(), stopped: Some(Operation::Rebase) });
    }

    #[test]
    fn a_list_that_makes_no_sense_never_reaches_git() {
        for (base, todo) in [(Some("main"), item("pick", "ddd4")), (None, item("squash", "ddd4")), (None, item("drop", "ddd4"))] {
            let refused = rewriting(shop()).rebase(SHOP, base, &[todo]);
            assert!(asked(&refused).is_empty() && refused.is_err());
        }
    }

    #[test]
    fn the_last_commit_is_reworded_alone_and_an_older_one_with_those_after_it() {
        let last = rewriting(shop()).reword(SHOP, "ddd4", " Said better\n");
        assert_eq!(changed(&last), ["reword_last Said better"], "no commit is replayed: no backup is needed");
        assert_eq!(last.unwrap().data, Reworded { sha: "ddd4".into(), replayed: 0, pushed: false });

        let older = rewriting(shop()).reword(SHOP, "bbb2", "Said better");
        let replay = r#"replay Some("aaa1") [("bbb2", Reword("Said better")), ("ccc3", Pick), ("ddd4", Pick)]"#;
        assert_eq!(changed(&older), ["back_up main-19700101-000000", replay]);
        // The repository in memory stays the same: the commit is where it was, two before HEAD.
        assert_eq!(older.unwrap().data, Reworded { sha: "bbb2".into(), replayed: 2, pushed: true });
        let first = rewriting(shop()).reword(SHOP, "aaa1", "First");
        assert!(changed(&first)[1].starts_with("replay None [(\"aaa1\", Reword(\"First\"))"), "it has no parent to replay onto");
    }

    #[test]
    fn a_rewording_is_refused_before_anything_changes() {
        let detached = || MemoryRepo { branch: None, detached: Some("ddd4".into()), ..shop() };
        let modified = FileChange { path: "a.rs".into(), old_path: None, kind: "modified", lines: None, versions: None };
        let changes = || MemoryRepo { status: Status { unstaged: vec![modified.clone()], ..Status::default() }, ..shop() };
        let rebasing = MemoryRepo { operation: Some(Operation::Rebase), ..shop() };
        let behind = MemoryRepo { locals: vec![branch("main", "bbb2")], ..shop() };
        for (repo, sha, message, why) in [
            (shop(), "main", "Better", "Invalid commit SHA"),
            (shop(), "ddd4", " \n", "Write a commit message."),
            (rebasing, "ddd4", "Better", "A rebase is in progress. Continue or abort it before rewording."),
            (behind, "ccc3", "Better", "This commit is not on the current branch."),
            (merged(), "ccc3", "Better", "This commit is a merge: only the last commit can be reworded when it is a merge."),
            (merged(), "bbb2", "Better", "A merge commit lies between this commit and HEAD"),
            (detached(), "ccc3", "Better", "HEAD is detached"),
            (changes(), "ccc3", "Better", "Uncommitted changes are in the way"),
        ] {
            let refused = rewriting(repo).reword(SHOP, sha, message);
            assert!(changed(&refused).is_empty(), "{why}");
            let message = refused.unwrap_err().message;
            assert!(message.starts_with(why), "{message}");
        }
        // The last commit alone needs neither a branch nor a clean working directory.
        assert!(rewriting(detached()).reword(SHOP, "ddd4", "Better").is_ok());
        assert!(rewriting(changes()).reword(SHOP, "ddd4", "Better").is_ok());
    }

    #[test]
    fn a_rewording_stopped_by_a_conflict_says_how_to_go_on() {
        let git = rewriting(MemoryRepo { stops: Some(Operation::Rebase), refuses: vec![("replay", "CONFLICT (content)")], ..shop() });
        let message = git.reword(SHOP, "ccc3", "Better").unwrap_err().message;
        assert!(message.starts_with("The rewording stopped while replaying") && message.ends_with("\nCONFLICT (content)"), "{message}");
    }
}
