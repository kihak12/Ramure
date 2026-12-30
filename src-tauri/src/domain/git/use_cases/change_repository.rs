use std::collections::HashSet;
use std::sync::Arc;

use super::operations::{change_history, guarded, resume};
use super::{change_refs, clean_up, on_repository, resolve_conflicts};
use crate::git::model::audit::Cleaned;
use crate::git::model::changes::Status;
use crate::git::model::command_log::Reply;
use crate::git::model::operations::{HistoryOp, Outcome, PullMode};
use crate::git::model::patch;
use crate::git::model::refs::RefOp;
use crate::git::model::undo::DeletedBranch;
use crate::git::ports::primary::ChangeRepository;
use crate::git::ports::secondary::{Git, Repository};
use crate::shared::ports::secondary::Clock;

pub struct Changing {
    pub git: Arc<dyn Git>,
    pub clock: Arc<dyn Clock>,
}

impl Changing {
    /// Changes the index of the repository of `folder`, then reads its status.
    fn index(&self, folder: &str, change: impl FnOnce(&dyn Repository) -> Result<(), String>) -> Reply<Status> {
        on_repository(&*self.git, folder, |repo| {
            change(repo)?;
            repo.status()
        })
    }
}

/// Runs `change` on the files; git takes no file at all for all of them, or for a mistake.
fn on_files(paths: &[String], change: impl FnOnce(&[String]) -> Result<(), String>) -> Result<(), String> {
    if paths.is_empty() { Ok(()) } else { change(paths) }
}

impl ChangeRepository for Changing {
    fn stage(&self, folder: &str, paths: &[String]) -> Reply<Status> {
        self.index(folder, |repo| on_files(paths, |paths| repo.stage(paths)))
    }

    fn unstage(&self, folder: &str, paths: &[String]) -> Reply<Status> {
        self.index(folder, |repo| on_files(paths, |paths| repo.unstage(paths)))
    }

    fn discard(&self, folder: &str, tracked: &[String], untracked: &[String]) -> Reply<Status> {
        self.index(folder, |repo| {
            on_files(tracked, |paths| repo.restore(paths))?;
            on_files(untracked, |paths| repo.delete_untracked(paths))
        })
    }

    fn apply_lines(&self, folder: &str, diff: &str, lines: &[usize], staged: bool) -> Reply<Status> {
        self.index(folder, |repo| {
            let selected: HashSet<usize> = lines.iter().copied().collect();
            repo.patch_index(&patch::partial_patch(diff, &selected, staged)?, staged)
        })
    }

    fn commit(&self, folder: &str, message: &str, amend: bool) -> Reply<()> {
        on_repository(&*self.git, folder, |repo| {
            let message = message.trim();
            if message.is_empty() {
                return Err("The commit message is empty. Write one, then commit again.".into());
            }
            repo.commit(message, amend)
        })
    }

    fn sync(&self, folder: &str, action: &str, pull_mode: Option<&str>) -> Reply<Outcome> {
        on_repository(&*self.git, folder, |repo| {
            let result = match action {
                "fetch" => repo.fetch(),
                "pull" => repo.pull(match pull_mode.unwrap_or("ff-only") {
                    "ff-only" => PullMode::FastForward,
                    "rebase" => PullMode::Rebase,
                    "merge" => PullMode::Merge,
                    other => return Err(format!("Unknown pull mode: “{other}”. Use ff-only, rebase or merge.")),
                }),
                "push" | "push-force" => {
                    let current = repo.status()?;
                    if current.branch.is_none() {
                        return Err("HEAD is detached: there is no branch to push. Switch to a branch first.".into());
                    }
                    // First publication of the branch: it is linked to its remote counterpart.
                    let publish_on = if current.upstream.is_none() { Some(change_refs::push_remote(repo)?) } else { None };
                    repo.push(action == "push-force", publish_on.as_deref())
                }
                other => return Err(format!("Unknown action: “{other}”.")),
            };
            // A pull in rebase or merge mode can stop on a conflict.
            guarded(repo, result)
        })
    }

    fn change_refs(&self, folder: &str, op: &RefOp) -> Reply<String> {
        on_repository(&*self.git, folder, |repo| change_refs::change(repo, op))
    }

    fn delete_branches(&self, folder: &str, branches: &[DeletedBranch]) -> Reply<Cleaned> {
        on_repository(&*self.git, folder, |repo| clean_up::delete(repo, branches))
    }

    fn change_history(&self, folder: &str, op: &HistoryOp) -> Reply<Outcome> {
        on_repository(&*self.git, folder, |repo| change_history(repo, &*self.clock, op))
    }

    fn resume(&self, folder: &str, action: &str) -> Reply<Outcome> {
        on_repository(&*self.git, folder, |repo| resume(repo, action))
    }

    fn keep_side(&self, folder: &str, path: &str, side: &str) -> Reply<Status> {
        self.index(folder, |repo| resolve_conflicts::keep_side(repo, path, side))
    }

    fn write_resolution(&self, folder: &str, path: &str, content: &str, versions: &str) -> Reply<Status> {
        self.index(folder, |repo| resolve_conflicts::write(repo, path, content, versions))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::git::model::operations::Operation;
    use crate::memory::git::{MemoryGit, MemoryRepo, asked};
    use crate::memory::shared::Counter;

    pub const SHOP: &str = "/home/ada/shop";

    pub fn changing(repo: MemoryRepo) -> Changing {
        Changing { git: MemoryGit::of(repo), clock: Arc::new(Counter::default()) }
    }

    /// On `main`, which follows `origin/main`.
    fn followed() -> MemoryRepo {
        let status = Status { branch: Some("main".into()), upstream: Some("origin/main".into()), ..Status::default() };
        MemoryRepo { status, remotes: vec!["fork".into(), "origin".into()], ..MemoryRepo::default() }
    }

    fn paths(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn the_status_is_read_after_the_index_has_changed() {
        let git = changing(MemoryRepo::default());
        assert_eq!(asked(&git.stage(SHOP, &paths(&["a.rs", "b.rs"]))), ["stage a.rs b.rs", "status"]);
        assert_eq!(asked(&git.unstage(SHOP, &paths(&["a.rs"]))), ["unstage a.rs", "status"]);
        // No file is not every file: git is not asked.
        assert_eq!(asked(&git.stage(SHOP, &[])), ["status"]);
        assert_eq!(asked(&git.unstage(SHOP, &[])), ["status"]);

        let git = changing(MemoryRepo { refuses: vec![("stage", "fatal: pathspec 'a.rs' did not match any files")], ..MemoryRepo::default() });
        let refused = git.stage(SHOP, &paths(&["a.rs"]));
        assert_eq!(asked(&refused), ["stage a.rs"], "nothing has changed: the status is not read again");
        assert!(refused.unwrap_err().message.contains("did not match"));
    }

    #[test]
    fn a_discard_restores_what_git_knows_and_deletes_the_rest() {
        let git = changing(MemoryRepo::default());
        let discard = |tracked: &[&str], untracked: &[&str]| git.discard(SHOP, &paths(tracked), &paths(untracked));
        assert_eq!(asked(&discard(&["a.rs"], &["new.rs"])), ["restore a.rs", "delete_untracked new.rs", "status"]);
        assert_eq!(asked(&discard(&["a.rs"], &[])), ["restore a.rs", "status"]);
        assert_eq!(asked(&discard(&[], &["new.rs"])), ["delete_untracked new.rs", "status"]);
        // A restore that failed deletes nothing.
        let git = changing(MemoryRepo { refuses: vec![("restore", "error")], ..MemoryRepo::default() });
        assert_eq!(asked(&git.discard(SHOP, &paths(&["a.rs"]), &paths(&["new.rs"]))), ["restore a.rs"]);
    }

    #[test]
    fn only_the_chosen_lines_go_to_the_index() {
        let git = changing(MemoryRepo::default());
        let diff = "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,2 +1,2 @@\n-one\n+ONE\n two\n";
        let staged = git.apply_lines(SHOP, diff, &[5], false);
        assert_eq!(asked(&staged)[0], "patch_index false diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,2 +1,3 @@\n one\n+ONE\n two\n");
        assert!(asked(&git.apply_lines(SHOP, diff, &[5], true))[0].starts_with("patch_index true "));
        // No line, or not a diff: git is not asked.
        assert!(asked(&git.apply_lines(SHOP, diff, &[], false)).is_empty());
        assert!(asked(&git.apply_lines(SHOP, "", &[0], false)).is_empty());
    }

    #[test]
    fn a_commit_has_a_message() {
        let git = changing(MemoryRepo::default());
        assert_eq!(asked(&git.commit(SHOP, "  Add a page\n", false)), ["commit false Add a page"]);
        assert_eq!(asked(&git.commit(SHOP, "Add a page", true)), ["commit true Add a page"]);
        let refused = git.commit(SHOP, " \n ", true);
        assert!(asked(&refused).is_empty());
        assert_eq!(refused.unwrap_err().message, "The commit message is empty. Write one, then commit again.");
    }

    #[test]
    fn a_pull_only_goes_forward_unless_told_otherwise() {
        let git = changing(followed());
        let pull = |mode| git.sync(SHOP, "pull", mode);
        assert_eq!(asked(&pull(None)), ["pull FastForward"]);
        assert_eq!(asked(&pull(Some("ff-only"))), ["pull FastForward"]);
        assert_eq!(asked(&pull(Some("rebase"))), ["pull Rebase"]);
        assert_eq!(asked(&pull(Some("merge"))), ["pull Merge"]);
        let unknown = pull(Some("squash"));
        assert!(asked(&unknown).is_empty() && unknown.unwrap_err().message.contains("“squash”"));
        assert_eq!(asked(&git.sync(SHOP, "fetch", None)), ["fetch"]);
        let unknown = git.sync(SHOP, "mirror", None);
        assert!(asked(&unknown).is_empty() && unknown.unwrap_err().message.contains("“mirror”"));
    }

    #[test]
    fn a_pull_that_meets_a_conflict_is_stopped_not_failed() {
        let conflict = || MemoryRepo { refuses: vec![("pull", "CONFLICT (content)")], ..followed() };
        let stopped = changing(MemoryRepo { operation: Some(Operation::Rebase), ..conflict() }).sync(SHOP, "pull", Some("rebase"));
        assert_eq!(stopped.unwrap().data, Outcome { output: "CONFLICT (content)".into(), stopped: Some(Operation::Rebase) });
        // Nothing is left in progress: the pull failed for another reason.
        assert_eq!(changing(conflict()).sync(SHOP, "pull", None).unwrap_err().message, "CONFLICT (content)");
    }

    #[test]
    fn a_first_push_publishes_the_branch() {
        let git = changing(followed());
        assert_eq!(asked(&git.sync(SHOP, "push", None)), ["status", "push false None"]);
        assert_eq!(asked(&git.sync(SHOP, "push-force", None)), ["status", "push true None"]);

        let new = || MemoryRepo { status: Status { branch: Some("topic".into()), ..Status::default() }, ..followed() };
        assert_eq!(asked(&changing(new()).sync(SHOP, "push", None)), ["status", "remotes", "push false Some(\"origin\")"]);
        let nowhere = changing(MemoryRepo { remotes: vec![], ..new() }).sync(SHOP, "push", None);
        assert_eq!(asked(&nowhere), ["status", "remotes"]);
        assert_eq!(nowhere.unwrap_err().message, "This repository has no remote. Add one with git remote add.");

        let detached = changing(MemoryRepo { status: Status::default(), ..followed() }).sync(SHOP, "push", None);
        assert_eq!(asked(&detached), ["status"]);
        assert!(detached.unwrap_err().message.starts_with("HEAD is detached"));
    }
}
