//! What an undo keeps, checks and gives back. What it keeps is in the objects of git: a tree for the
//! index, a commit for the changes in progress (`git stash create`), a blob for a file.

use std::fs;

use ramure_domain::git::model::operations::ResetMode;
use ramure_domain::git::model::undo::{FileSnap, Target};
use ramure_domain::git::ports::secondary::{NotSwitched, Restoring};

use super::operations::reset_flag;
use super::run::{Opts, exec, quiet, run, text};
use super::Repo;

impl Repo {
    /// Whether the command succeeds, its output aside.
    fn succeeds(&self, args: &[&str]) -> bool {
        exec(&self.dir, args, Opts::default()).is_ok_and(|out| out.status.success())
    }

    /// The tree of a commit.
    fn tree(&self, commit: &str) -> Option<String> {
        quiet(&self.dir, &["rev-parse", "--verify", "-q", &format!("{commit}^{{tree}}")])
    }
}

impl Restoring for Repo {
    fn keep_index(&self) -> Option<String> {
        quiet(&self.dir, &["write-tree"])
    }

    fn keep_changes(&self) -> Option<String> {
        quiet(&self.dir, &["stash", "create"])
    }

    fn keep_file(&self, path: &str, tracked: bool) -> Result<FileSnap, String> {
        let file = self.dir.join(path);
        let blob = if file.is_file() { Some(text(&run(&self.dir, &["hash-object", "-w", "--", path])?)) } else { None };
        Ok(FileSnap { path: path.into(), blob, exec: executable(&file), tracked })
    }

    fn nothing_staged(&self) -> bool {
        self.keep_index() == self.tree("HEAD")
    }

    fn is_clean(&self) -> bool {
        self.succeeds(&["diff", "--quiet"]) && self.succeeds(&["diff", "--cached", "--quiet"])
    }

    /// Such a commit holds the files, and its second parent holds the index.
    fn same_changes(&self, kept: &str, other: &str) -> bool {
        self.tree(kept) == self.tree(other) && self.tree(&format!("{kept}^2")) == self.tree(&format!("{other}^2"))
    }

    fn is_unchanged(&self, path: &str) -> bool {
        self.succeeds(&["diff", "--quiet", "--", path])
    }

    fn is_there(&self, path: &str) -> bool {
        self.dir.join(path).exists()
    }

    fn content_name(&self, path: &str) -> Option<String> {
        if self.dir.join(path).is_file() { quiet(&self.dir, &["hash-object", "--", path]) } else { None }
    }

    fn move_branch(&self, sha: &str, mode: ResetMode) -> Result<(), String> {
        self.step(&["reset", "-q", reset_flag(mode), sha]).map(drop)
    }

    fn restore_index(&self, kept: &str) -> Result<(), String> {
        self.step(&["read-tree", kept]).map(drop)
    }

    fn restore_changes(&self, kept: &str) -> Result<(), String> {
        self.step(&["stash", "apply", "-q", "--index", kept]).map(drop)
    }

    fn restore_file(&self, file: &FileSnap) -> Result<(), String> {
        let path = self.dir.join(&file.path);
        let Some(blob) = &file.blob else {
            let _ = fs::remove_file(&path);
            return Ok(());
        };
        let content = run(&self.dir, &["cat-file", "blob", blob])?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        fs::write(&path, content).map_err(|e| format!("{} could not be written: {e}.", file.path))?;
        set_executable(&path, file.exec);
        Ok(())
    }

    fn go_to(&self, target: &Target) -> Result<(), NotSwitched> {
        let switched = match &target.branch {
            Some(branch) => self.step(&["switch", branch]),
            None => self.step(&["switch", "--detach", &target.sha]),
        };
        switched.map(drop).map_err(|message| {
            let changes = message.contains("would be overwritten") || message.contains("Please commit your changes");
            if changes { NotSwitched::Changes } else { NotSwitched::Failed(message) }
        })
    }

    fn restore_branch(&self, name: &str, sha: &str) -> Result<(), String> {
        self.step(&["branch", "-q", name, sha]).map(drop)
    }

    fn remove_branch(&self, name: &str) -> Result<(), String> {
        self.step(&["branch", "-q", "-D", name]).map(drop)
    }

    /// git refuses to link a branch to a remote branch that is gone: its configuration is then
    /// written as git had it, so that the branch shows gone again.
    fn follow(&self, name: &str, upstream: &str) {
        if quiet(&self.dir, &["rev-parse", "--verify", "-q", &format!("refs/remotes/{upstream}")]).is_some() {
            let _ = self.step(&["branch", "-q", &format!("--set-upstream-to={upstream}"), name]);
            return;
        }
        let remotes = quiet(&self.dir, &["remote"]).unwrap_or_default();
        let Some((remote, branch)) = on_remote(&remotes, upstream) else { return };
        let _ = self.step(&["config", &format!("branch.{name}.remote"), remote]);
        let _ = self.step(&["config", &format!("branch.{name}.merge"), &format!("refs/heads/{branch}")]);
    }
}

/// The remote of `upstream`, one of these `remotes`, and the name it gives the branch. It is the
/// longest one that fits: the name of a remote can hold a slash too.
fn on_remote<'a>(remotes: &'a str, upstream: &'a str) -> Option<(&'a str, &'a str)> {
    let split = |remote: &'a str| Some((remote, upstream.strip_prefix(remote)?.strip_prefix('/')?));
    remotes.lines().filter_map(split).filter(|(_, branch)| !branch.is_empty()).max_by_key(|(remote, _)| remote.len())
}

#[cfg(unix)]
fn executable(file: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(file).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn executable(_: &std::path::Path) -> bool {
    false
}

#[cfg(unix)]
fn set_executable(path: &std::path::Path, on: bool) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = fs::metadata(path) {
        let mut perms = meta.permissions();
        let mode = perms.mode();
        perms.set_mode(if on { mode | 0o111 } else { mode & !0o111 });
        let _ = fs::set_permissions(path, perms);
    }
}

#[cfg(not(unix))]
fn set_executable(_: &std::path::Path, _: bool) {}

#[cfg(test)]
mod tests {
    use ramure_domain::git::model::undo::{DeletedBranch, Mark, Step, Undone, Why};
    use ramure_domain::git::ports::primary::UndoActions;

    use super::*;
    use crate::secondary::git_cli::scratch::{Scratch, strings, undoing};

    #[test]
    fn the_remote_of_a_branch_is_the_longest_that_fits() {
        assert_eq!(on_remote("origin\nada\nada/shop", "ada/shop/feat/x"), Some(("ada/shop", "feat/x")));
        assert_eq!(on_remote("origin\nada\nada/shop", "ada/shopping"), Some(("ada", "shopping")));
        assert_eq!(on_remote("origin", "origin/"), None);
        assert_eq!(on_remote("origin", "fork/main"), None);
    }

    fn sha(repo: &Scratch, rev: &str) -> String {
        repo.git(&["rev-parse", rev]).trim().to_string()
    }

    fn commit(repo: &Scratch, file: &str, content: &str, message: &str) -> String {
        repo.write(file, content);
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", message]);
        sha(repo, "HEAD")
    }

    fn undo(repo: &Scratch, step: &Step) -> Undone {
        undoing().undo(&repo.at(), step).unwrap().data
    }

    fn redo(repo: &Scratch, step: &Step) -> Undone {
        undoing().redo(&repo.at(), step).unwrap().data
    }

    fn mark(repo: &Scratch, index: bool, changes: bool, name: Option<&str>) -> Mark {
        undoing().mark(&repo.at(), index, changes, name).unwrap().data
    }

    fn current(repo: &Scratch) -> String {
        repo.git(&["symbolic-ref", "--short", "HEAD"])
    }

    fn at(repo: &Scratch, branch: &str) -> Option<String> {
        mark(repo, false, false, Some(branch)).named
    }

    fn is_clean(repo: &Scratch) -> bool {
        repo.git(&["status", "--porcelain", "--untracked-files=no"]).is_empty()
    }

    #[test]
    fn a_commit_is_undone_into_the_staged_changes_and_redone() {
        let repo = Scratch::new("undo-commit");
        let first = commit(&repo, "a.txt", "one\n", "first");
        let second = commit(&repo, "a.txt", "two\n", "second");
        let step = Step::Move { branch: "main".into(), before: first.clone(), after: second.clone() };
        assert_eq!(undo(&repo, &step).refused, None);
        assert_eq!(sha(&repo, "HEAD"), first);
        // The changes of the commit are staged, not lost.
        assert_eq!(repo.git(&["diff", "--cached", "--name-only"]).trim(), "a.txt");
        assert_eq!(redo(&repo, &step).refused, None);
        assert_eq!(sha(&repo, "HEAD"), second);
        assert!(is_clean(&repo));
    }

    #[test]
    fn a_branch_that_moved_refuses_and_changes_nothing() {
        let repo = Scratch::new("undo-moved");
        let first = commit(&repo, "a.txt", "one\n", "first");
        let second = commit(&repo, "a.txt", "two\n", "second");
        let third = commit(&repo, "a.txt", "three\n", "third");
        let step = Step::Move { branch: "main".into(), before: first, after: second };
        let refused = undo(&repo, &step).refused.unwrap();
        assert_eq!(refused.why, Why::Moved);
        assert_eq!(sha(&repo, "HEAD"), third);
    }

    #[test]
    fn a_pushed_commit_is_refused() {
        let origin = Scratch::new("undo-origin");
        origin.git(&["config", "receive.denyCurrentBranch", "ignore"]);
        commit(&origin, "a.txt", "one\n", "first");
        let clone = Scratch::new("undo-pushed");
        clone.git(&["remote", "add", "origin", origin.0.to_str().unwrap()]);
        clone.git(&["fetch", "-q", "origin"]);
        clone.git(&["reset", "-q", "--hard", "origin/main"]);
        clone.git(&["branch", "-q", "--set-upstream-to=origin/main"]);
        let first = sha(&clone, "HEAD");
        let second = commit(&clone, "a.txt", "two\n", "second");
        clone.git(&["push", "-q", "origin", "main"]);
        clone.git(&["fetch", "-q", "origin"]);
        let step = Step::Move { branch: "main".into(), before: first, after: second.clone() };
        let refused = undo(&clone, &step).refused.unwrap();
        assert_eq!(refused.why, Why::Pushed);
        assert!(refused.message.contains("origin/main"));
        assert_eq!(sha(&clone, "HEAD"), second);
    }

    #[test]
    fn a_hard_reset_gives_the_changes_back() {
        let repo = Scratch::new("undo-hard");
        let first = commit(&repo, "a.txt", "one\n", "first");
        let second = commit(&repo, "a.txt", "two\n", "second");
        repo.write("a.txt", "two, edited\n");
        repo.write("b.txt", "new\n");
        repo.git(&["add", "b.txt"]);
        let before = mark(&repo, false, true, None);
        repo.git(&["reset", "-q", "--hard", &first]);
        let step = Step::ResetHard { branch: "main".into(), before: second.clone(), after: first.clone(), snapshot: before.snapshot.clone() };
        assert_eq!(undo(&repo, &step).refused, None);
        assert_eq!(sha(&repo, "HEAD"), second);
        assert_eq!(std::fs::read_to_string(repo.0.join("a.txt")).unwrap(), "two, edited\n");
        assert_eq!(repo.git(&["diff", "--cached", "--name-only"]).trim(), "b.txt");
        // Other changes than those brought back, in the files or in the index alone, are not deleted.
        repo.write("a.txt", "two, edited again\n");
        assert_eq!(redo(&repo, &step).refused.unwrap().why, Why::Changes);
        repo.write("a.txt", "two, edited\n");
        repo.git(&["add", "a.txt"]);
        assert_eq!(redo(&repo, &step).refused.unwrap().why, Why::Changes);
        repo.git(&["restore", "--staged", "a.txt"]);
        // Redone: the same changes, untouched, go again.
        assert_eq!(redo(&repo, &step).refused, None);
        assert_eq!(sha(&repo, "HEAD"), first);
        assert!(is_clean(&repo));
    }

    #[test]
    fn a_mixed_reset_gives_the_index_back() {
        let repo = Scratch::new("undo-mixed");
        let first = commit(&repo, "a.txt", "one\n", "first");
        let second = commit(&repo, "a.txt", "two\n", "second");
        repo.write("b.txt", "staged\n");
        repo.git(&["add", "b.txt"]);
        let before = mark(&repo, true, false, None);
        repo.git(&["reset", "-q", "--mixed", &first]);
        let step = Step::ResetMixed { branch: "main".into(), before: second.clone(), after: first, index: before.index.unwrap() };
        // Something staged since would be lost.
        repo.git(&["add", "b.txt"]);
        assert_eq!(undo(&repo, &step).refused.unwrap().why, Why::Changes);
        repo.git(&["reset", "-q"]);
        assert_eq!(undo(&repo, &step).refused, None);
        assert_eq!(sha(&repo, "HEAD"), second);
        assert_eq!(repo.git(&["diff", "--cached", "--name-only"]).trim(), "b.txt");
    }

    #[test]
    fn switches_and_branches_go_back_and_forth() {
        let repo = Scratch::new("undo-branches");
        let first = commit(&repo, "a.txt", "one\n", "first");
        repo.git(&["switch", "-q", "-c", "feature"]);
        let step = Step::BranchCreate { name: "feature".into(), sha: first.clone(), from: Some(Target { branch: Some("main".into()), sha: first.clone() }) };
        assert_eq!(undo(&repo, &step).refused, None);
        assert_eq!(current(&repo), "main");
        assert_eq!(at(&repo, "feature"), None);
        assert_eq!(redo(&repo, &step).refused, None);
        assert_eq!(current(&repo), "feature");

        repo.git(&["switch", "-q", "main"]);
        let switch = Step::Switch { from: Target { branch: Some("feature".into()), sha: first.clone() }, to: Target { branch: Some("main".into()), sha: first.clone() } };
        assert_eq!(undo(&repo, &switch).refused, None);
        assert_eq!(current(&repo), "feature");
        repo.git(&["switch", "-q", "main"]);

        repo.git(&["branch", "-q", "-m", "feature", "topic"]);
        let rename = Step::BranchRename { from: "feature".into(), to: "topic".into() };
        assert_eq!(undo(&repo, &rename).refused, None);
        assert!(at(&repo, "feature").is_some());

        repo.git(&["branch", "-q", "-D", "feature"]);
        let delete = Step::BranchDelete { name: "feature".into(), sha: first.clone(), upstream: None };
        assert_eq!(undo(&repo, &delete).refused, None);
        assert_eq!(at(&repo, "feature").as_deref(), Some(first.as_str()));
        assert_eq!(redo(&repo, &delete).refused, None);
        assert_eq!(at(&repo, "feature"), None);
    }

    #[test]
    fn a_switch_that_would_overwrite_changes_is_refused() {
        let repo = Scratch::new("undo-in-the-way");
        let first = commit(&repo, "a.txt", "one\n", "first");
        let second = commit(&repo, "a.txt", "two\n", "second");
        repo.git(&["switch", "-q", "--detach", &first]);
        let step = Step::Switch { from: Target { branch: Some("main".into()), sha: second }, to: Target { branch: None, sha: first.clone() } };
        repo.write("a.txt", "in progress\n");
        assert_eq!(undo(&repo, &step).refused.unwrap().why, Why::Changes);
        assert_eq!((sha(&repo, "HEAD"), fs::read_to_string(repo.0.join("a.txt")).unwrap()), (first, "in progress\n".into()));
        // Any other reason is a failure, in the words of git.
        repo.git(&["restore", "a.txt"]);
        fs::write(repo.0.join(".git/index.lock"), "").unwrap();
        assert!(undoing().undo(&repo.at(), &step).unwrap_err().message.contains("index.lock"));
    }

    #[test]
    fn a_new_branch_is_not_left_behind_when_changes_prevent_the_switch() {
        let repo = Scratch::new("undo-create-refused");
        let first = commit(&repo, "a.txt", "one\n", "first");
        let second = commit(&repo, "a.txt", "two\n", "second");
        repo.git(&["switch", "-q", "-c", "topic", &first]);
        let step = Step::BranchCreate { name: "topic".into(), sha: first.clone(), from: Some(Target { branch: Some("main".into()), sha: second }) };
        assert_eq!(undo(&repo, &step).refused, None);
        repo.write("a.txt", "in progress\n");
        assert_eq!(redo(&repo, &step).refused.unwrap().why, Why::Changes);
        assert_eq!((current(&repo).as_str(), at(&repo, "topic")), ("main", None));
        assert_eq!(fs::read_to_string(repo.0.join("a.txt")).unwrap(), "in progress\n");
        // Once the changes are out of the way, the same redo works.
        repo.git(&["restore", "a.txt"]);
        assert_eq!(redo(&repo, &step).refused, None);
        assert_eq!((current(&repo).as_str(), at(&repo, "topic")), ("topic", Some(first)));
    }

    #[test]
    fn deleted_branches_come_back_linked_to_their_remote_branch_even_gone() {
        let origin = Scratch::new("undo-many-origin");
        origin.git(&["config", "receive.denyCurrentBranch", "ignore"]);
        let first = commit(&origin, "a.txt", "one\n", "first");
        origin.git(&["branch", "-q", "kept"]);
        origin.git(&["branch", "-q", "gone"]);
        let clone = Scratch::new("undo-many");
        clone.git(&["remote", "add", "origin", origin.0.to_str().unwrap()]);
        clone.git(&["fetch", "-q", "origin"]);
        clone.git(&["reset", "-q", "--hard", "origin/main"]);
        for name in ["kept", "gone"] {
            clone.git(&["branch", "-q", "--track", name, &format!("origin/{name}")]);
        }
        clone.git(&["branch", "-q", "local"]);
        origin.git(&["branch", "-q", "-D", "gone"]);
        clone.git(&["fetch", "-q", "--prune", "origin"]);
        let marked = mark(&clone, false, false, Some("gone"));
        assert_eq!(marked.upstream.as_deref(), Some("origin/gone"));

        let branches: Vec<DeletedBranch> = ["kept", "gone", "local"]
            .iter()
            .map(|name| DeletedBranch { name: name.to_string(), sha: first.clone(), upstream: mark(&clone, false, false, Some(name)).upstream })
            .collect();
        clone.git(&["branch", "-q", "-D", "kept", "gone", "local"]);
        let step = Step::BranchesDelete { branches };
        assert_eq!(undo(&clone, &step).refused, None);
        let track = clone.git(&["for-each-ref", "--format=%(refname:short) %(upstream:short) %(upstream:track)", "refs/heads"]);
        assert!(track.contains("gone origin/gone [gone]"), "{track}");
        assert!(track.contains("kept origin/kept"), "{track}");
        assert!(track.lines().any(|l| l.trim() == "local"), "{track}");

        assert_eq!(redo(&clone, &step).refused, None);
        assert_eq!(clone.git(&["for-each-ref", "--format=%(refname:short)", "refs/heads"]).trim(), "main");
        // A branch made again under one of the names: the undo refuses, all of it.
        clone.git(&["branch", "-q", "gone"]);
        assert_eq!(undo(&clone, &step).refused.unwrap().why, Why::Moved);
        assert_eq!(at(&clone, "kept"), None);
    }

    #[test]
    fn a_discard_is_undone_from_its_snapshot() {
        let repo = Scratch::new("undo-discard");
        commit(&repo, "a.txt", "one\n", "first");
        repo.write("a.txt", "edited\n");
        repo.write("new.txt", "untracked\n");
        let files = undoing().keep_files(&repo.at(), &strings(&["a.txt"]), &strings(&["new.txt"])).unwrap().data;
        repo.git(&["restore", "--worktree", "--", "a.txt"]);
        repo.git(&["clean", "-f", "-q", "--", "new.txt"]);
        let step = Step::Discard { files };
        assert_eq!(undo(&repo, &step).refused, None);
        assert_eq!(std::fs::read_to_string(repo.0.join("a.txt")).unwrap(), "edited\n");
        assert_eq!(std::fs::read_to_string(repo.0.join("new.txt")).unwrap(), "untracked\n");
        assert_eq!(redo(&repo, &step).refused, None);
        assert_eq!(std::fs::read_to_string(repo.0.join("a.txt")).unwrap(), "one\n");
        assert!(!repo.0.join("new.txt").exists());
        // A file edited again since the discard is not overwritten.
        repo.write("a.txt", "edited again\n");
        let refused = undo(&repo, &step).refused.unwrap();
        assert_eq!(refused.why, Why::Changes);
        assert_eq!(std::fs::read_to_string(repo.0.join("a.txt")).unwrap(), "edited again\n");
    }
}
