//! Cleaning up the local branches whose work has landed in main (guidelines, 9.30): the deletion of
//! those the user checked, in one action. What each one holds that main does not is read before, by
//! the use case `audit_branches`.

use std::path::Path;

use serde::Serialize;

use super::undo::{DeletedBranch, branch_sha, current_branch};
use super::{CommandLog, Reply, blocking, check_name, step};

/// A branch the deletion left in place, and why.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    pub name: String,
    pub why: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cleaned {
    pub deleted: Vec<DeletedBranch>,
    pub kept: Vec<Kept>,
}

/// Deletes the branches, each one only if it is still at the commit the dialog read: one that has
/// moved since is kept.
pub fn delete(journal: &mut Vec<CommandLog>, repo: &Path, branches: &[DeletedBranch]) -> Result<Cleaned, String> {
    for branch in branches {
        check_name(&branch.name)?;
    }
    let current = current_branch(repo);
    let mut cleaned = Cleaned { deleted: Vec::new(), kept: Vec::new() };
    for branch in branches {
        let name = branch.name.as_str();
        let why = if branch_sha(repo, name).as_deref() != Some(branch.sha.as_str()) {
            Some(format!("{name} has moved since: kept."))
        } else if current.as_deref() == Some(name) {
            Some(format!("{name} is the current branch: kept."))
        } else {
            // Ramure has checked what `-d` cannot see after a squash merge: `-D` deletes it.
            step(journal, repo, &["branch", "-D", name]).err().map(|e| format!("{name}: {e}"))
        };
        match why {
            Some(why) => cleaned.kept.push(Kept { name: name.to_string(), why }),
            None => cleaned.deleted.push(branch.clone()),
        }
    }
    Ok(cleaned)
}

#[tauri::command]
pub async fn git_branches_delete(repo: String, branches: Vec<DeletedBranch>) -> Reply<Cleaned> {
    blocking(move |j| delete(j, Path::new(&repo), &branches)).await
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::frozen;
    use crate::secondary::git_cli::scratch::{Scratch, reading};
    use ramure_domain::git::model::audit::{Audit, Audited};
    use ramure_domain::git::ports::primary::ReadRepository;

    fn commit(repo: &Scratch, file: &str, content: &str, message: &str) {
        repo.write(file, content);
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", message]);
    }

    /// A remote and a clone whose branches are in every state a clean-up meets.
    pub fn shop(label: &str) -> (Scratch, Scratch) {
        let origin = Scratch::new(&format!("{label}-origin"));
        origin.git(&["config", "receive.denyCurrentBranch", "ignore"]);
        commit(&origin, "README.md", "# Shop\n", "Initial commit");
        let repo = Scratch::new(label);
        repo.git(&["remote", "add", "origin", origin.0.to_str().unwrap()]);
        repo.git(&["fetch", "-q", "origin"]);
        repo.git(&["reset", "-q", "--hard", "origin/main"]);
        repo.git(&["branch", "-q", "--set-upstream-to=origin/main"]);
        let push = |name: &str| repo.git(&["push", "-q", "-u", "origin", name]);
        let gone = |name: &str| {
            origin.git(&["branch", "-q", "-D", name]);
        };

        // Merged, then its remote branch deleted.
        repo.git(&["switch", "-q", "-c", "feature/login"]);
        commit(&repo, "login.txt", "login\n", "Add the login page");
        push("feature/login");
        repo.git(&["switch", "-q", "main"]);
        repo.git(&["merge", "-q", "--no-ff", "feature/login", "-m", "Merge feature/login"]);
        gone("feature/login");
        // Squash-merged, then its remote branch deleted.
        repo.git(&["switch", "-q", "-c", "feature/search"]);
        commit(&repo, "search.txt", "search\n", "Add the search box");
        commit(&repo, "search.txt", "search\nfilters\n", "Add search filters");
        push("feature/search");
        repo.git(&["switch", "-q", "main"]);
        repo.git(&["merge", "-q", "--squash", "feature/search"]);
        repo.git(&["commit", "-q", "-m", "Add search (#12)"]);
        gone("feature/search");
        // Merged, its remote branch still there.
        repo.git(&["switch", "-q", "-c", "fix/typo"]);
        commit(&repo, "README.md", "# Shop\ntypo fixed\n", "Fix a typo");
        push("fix/typo");
        repo.git(&["switch", "-q", "main"]);
        repo.git(&["merge", "-q", "--ff-only", "fix/typo"]);
        repo.git(&["push", "-q", "origin", "main"]);
        // Never pushed, merged.
        repo.git(&["branch", "-q", "old/spike", "HEAD~1"]);
        // Just created at the tip of main.
        repo.git(&["branch", "-q", "new/idea"]);
        // In progress.
        repo.git(&["switch", "-q", "-c", "feature/cart"]);
        commit(&repo, "cart.txt", "cart\n", "Start the cart");
        push("feature/cart");
        // In progress, never pushed.
        repo.git(&["switch", "-q", "-c", "experiment", "main"]);
        commit(&repo, "idea.txt", "idea\n", "Try an idea");
        // Gone, with commits that nothing else holds.
        repo.git(&["switch", "-q", "-c", "feature/export", "main"]);
        commit(&repo, "export.txt", "export\n", "Add the export");
        push("feature/export");
        commit(&repo, "export.txt", "export\ncsv\n", "Export to CSV");
        gone("feature/export");
        // Gone, its commits still on another branch.
        repo.git(&["switch", "-q", "-c", "feature/copy", "feature/cart"]);
        push("feature/copy");
        gone("feature/copy");
        repo.git(&["switch", "-q", "main"]);
        repo.git(&["fetch", "-q", "--prune", "origin"]);
        (origin, repo)
    }

    fn read(repo: &Scratch, only: Option<&str>) -> Result<Audit, String> {
        reading().audit(&repo.at(), only).map(|done| done.data).map_err(|failed| failed.message)
    }

    fn find<'a>(audit: &'a Audit, name: &str) -> Option<&'a Audited> {
        audit.branches.iter().find(|b| b.name == name)
    }

    #[test]
    fn branches_are_read_against_main_here_and_on_the_remote() {
        let (_origin, repo) = shop("cleanup-audit");
        let wt = Scratch::new("cleanup-audit-wt");
        let elsewhere = wt.0.join("hotfix");
        repo.git(&["worktree", "add", "-q", "-b", "hotfix/x", elsewhere.to_str().unwrap(), "main~1"]);
        let audit = read(&repo, None).unwrap();
        assert_eq!(audit.base.as_deref(), Some("main"));
        assert_eq!(audit.remote_base.as_deref(), Some("origin/main"));
        let names: Vec<&str> = audit.branches.iter().map(|b| b.name.as_str()).collect();
        // Not listed: main, the current branch, and the branches still in progress.
        assert!(!names.contains(&"main") && !names.contains(&"feature/cart") && !names.contains(&"experiment"), "{names:?}");

        let login = find(&audit, "feature/login").unwrap();
        assert!(login.merged && login.gone && login.remote_branch.is_none());
        assert_eq!(login.upstream.as_deref(), Some("origin/feature/login"));
        let search = find(&audit, "feature/search").unwrap();
        assert!(!search.merged && search.content && search.gone, "{search:?}");
        let typo = find(&audit, "fix/typo").unwrap();
        assert!(typo.merged && !typo.gone && typo.remote_branch.as_deref() == Some("origin/fix/typo"));
        // At the tip of main too, merged by a fast-forward: it moved since it was created.
        assert!(!typo.fresh, "{typo:?}");
        let spike = find(&audit, "old/spike").unwrap();
        assert!(spike.merged && spike.remote_branch.is_none() && spike.upstream.is_none() && !spike.fresh);
        let idea = find(&audit, "new/idea").unwrap();
        assert!(idea.merged && idea.fresh);
        let export = find(&audit, "feature/export").unwrap();
        assert!(!export.merged && !export.content && export.gone);
        assert_eq!((export.lost, export.last_lost.as_deref()), (2, Some("Export to CSV")));
        let copy = find(&audit, "feature/copy").unwrap();
        assert!(!copy.merged && !copy.content && copy.gone && copy.lost == 0);
        let hotfix = find(&audit, "hotfix/x").unwrap();
        let worktree = hotfix.worktree.as_deref().unwrap();
        assert!(worktree.starts_with("../") && worktree.ends_with("/hotfix"), "{worktree}");

        // A single branch is read whatever it holds.
        let one = read(&repo, Some("feature/cart")).unwrap();
        assert_eq!(one.branches.len(), 1);
        let cart = &one.branches[0];
        assert!(!cart.merged && !cart.content && !cart.gone && cart.lost == 0, "{cart:?}");
        let one = read(&repo, Some("experiment")).unwrap();
        let experiment = &one.branches[0];
        assert_eq!((experiment.lost, experiment.last_lost.as_deref()), (1, Some("Try an idea")));
        assert!(read(&repo, Some("nothing")).is_err());
    }

    #[test]
    fn a_local_main_behind_the_remote_hides_nothing() {
        let (origin, repo) = shop("cleanup-behind");
        // The branch is merged on the server only: the local main has not pulled it.
        repo.git(&["switch", "-q", "-c", "feature/pay"]);
        commit(&repo, "pay.txt", "pay\n", "Add the payment");
        repo.git(&["push", "-q", "-u", "origin", "feature/pay"]);
        repo.git(&["switch", "-q", "main"]);
        // The pushes moved main on the remote, not its files: they are brought in line first.
        origin.git(&["reset", "-q", "--hard"]);
        origin.git(&["merge", "-q", "--no-ff", "feature/pay", "-m", "Merge feature/pay"]);
        origin.git(&["branch", "-q", "-D", "feature/pay"]);
        repo.git(&["fetch", "-q", "--prune", "origin"]);
        let audit = read(&repo, None).unwrap();
        let pay = find(&audit, "feature/pay").unwrap();
        assert!(pay.merged && pay.gone, "{pay:?}");
    }

    #[test]
    fn checked_branches_are_deleted_unless_they_moved() {
        let (_origin, repo) = shop("cleanup-delete");
        let audit = read(&repo, None).unwrap();
        let pick = |name: &str| {
            let b = find(&audit, name).unwrap();
            DeletedBranch { name: b.name.clone(), sha: b.sha.clone(), upstream: b.upstream.clone() }
        };
        let doomed = vec![pick("feature/login"), pick("feature/search"), pick("old/spike")];
        // old/spike moves after the dialog read it.
        repo.git(&["branch", "-q", "-f", "old/spike", "main"]);
        let mut journal = Vec::new();
        let cleaned = delete(&mut journal, &repo.0, &doomed).unwrap();
        let deleted: Vec<&str> = cleaned.deleted.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(deleted, ["feature/login", "feature/search"]);
        assert_eq!(cleaned.kept.len(), 1);
        assert_eq!(cleaned.kept[0].why, "old/spike has moved since: kept.");
        assert_eq!(journal.iter().filter(|c| c.command.starts_with("git branch -D")).count(), 2);
        assert!(branch_sha(&repo.0, "feature/login").is_none() && branch_sha(&repo.0, "old/spike").is_some());
    }

    #[test]
    fn the_json_is_frozen() {
        let kept = || Kept { name: "topic".into(), why: "topic has moved since: kept.".into() };
        frozen::sent("git", "Kept", &[kept()]);
        let deleted = vec![DeletedBranch { name: "old/spike".into(), sha: "1de100d".into(), upstream: None }];
        frozen::sent("git", "Cleaned", &[Cleaned { deleted, kept: vec![kept()] }]);
    }
}
