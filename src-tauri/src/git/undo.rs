//! Undo and redo of the last git actions of a repository (guidelines, 9.28). The interface keeps
//! the history; each step holds what it needs to go back and forth: the commits a branch moved
//! between, a snapshot of the files. Before doing anything, a step checks that the repository is
//! still as the action left it; otherwise it changes nothing and says why.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{CommandLog, Done, Failed, Opts, blocking, exec, run, step, text};

/// The state of a repository around an action.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mark {
    /// The commit of HEAD; none on a branch with no commit yet.
    pub head: Option<String>,
    /// The current branch; none when HEAD is detached.
    pub branch: Option<String>,
    /// The tree of the index, when asked for.
    pub index: Option<String>,
    /// A commit holding the changes of the index and of the files (`git stash create`), when asked
    /// for and there are some.
    pub snapshot: Option<String>,
    /// The commit of the branch asked for, if it exists.
    pub named: Option<String>,
    /// Its upstream, if it has one.
    pub upstream: Option<String>,
}

/// A file as it was before a discard.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSnap {
    pub path: String,
    /// Its content, written in the objects of git; none when the file did not exist.
    pub blob: Option<String>,
    pub exec: bool,
    /// Whether git tracks it: a discard restores a tracked file, and deletes an untracked one.
    pub tracked: bool,
}

/// Where HEAD is: on a branch, or detached on a commit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub branch: Option<String>,
    pub sha: String,
}

/// A branch deleted, as it was: what brings it back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletedBranch {
    pub name: String,
    pub sha: String,
    /// The remote branch it tracked, even gone.
    pub upstream: Option<String>,
}

/// An action that can be undone, and redone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Step {
    /// The branch moved, the index and the files left as they were: a commit, an amend, a reword,
    /// a soft reset.
    Move { branch: String, before: String, after: String },
    /// A mixed reset: the branch moved and the index followed it.
    ResetMixed { branch: String, before: String, after: String, index: String },
    /// A hard reset: the branch moved, and the index and the files followed it.
    ResetHard { branch: String, before: String, after: String, snapshot: Option<String> },
    Switch { from: Target, to: Target },
    /// A branch created, switched to when `from` is set.
    BranchCreate { name: String, sha: String, from: Option<Target> },
    BranchDelete { name: String, sha: String, upstream: Option<String> },
    /// The branches deleted by a clean-up (guidelines, 9.30), in one go.
    BranchesDelete { branches: Vec<DeletedBranch> },
    BranchRename { from: String, to: String },
    Discard { files: Vec<FileSnap> },
}

/// Why a step was not run.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// The repository changed since the action: the history no longer applies.
    Moved,
    /// The commit to take back is on the remote: undoing it would need a force push.
    Pushed,
    /// Local changes would be overwritten.
    Changes,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Refusal {
    pub why: Why,
    pub message: String,
}

/// The outcome of a step: run, or refused with nothing changed.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Undone {
    pub refused: Option<Refusal>,
}

pub(super) fn quiet(repo: &Path, args: &[&str]) -> Option<String> {
    run(repo, args).ok().map(|out| text(&out).trim().to_string()).filter(|s| !s.is_empty())
}

/// Whether the command succeeds, its output aside.
fn holds(repo: &Path, args: &[&str]) -> bool {
    exec(repo, args, Opts::default()).is_ok_and(|out| out.status.success())
}

fn head(repo: &Path) -> Option<String> {
    quiet(repo, &["rev-parse", "--verify", "-q", "HEAD"])
}

pub(super) fn current_branch(repo: &Path) -> Option<String> {
    quiet(repo, &["symbolic-ref", "--short", "-q", "HEAD"])
}

pub(super) fn branch_sha(repo: &Path, name: &str) -> Option<String> {
    quiet(repo, &["rev-parse", "--verify", "-q", &format!("refs/heads/{name}^{{commit}}")])
}

fn tree_of(repo: &Path, rev: &str) -> Option<String> {
    quiet(repo, &["rev-parse", "--verify", "-q", &format!("{rev}^{{tree}}")])
}

/// No change in the index nor in the tracked files.
fn clean(repo: &Path) -> bool {
    holds(repo, &["diff", "--quiet"]) && holds(repo, &["diff", "--cached", "--quiet"])
}

/// The state around an action. `index`: the tree of the index; `snapshot`: the changes, kept in a
/// commit of their own; `name`: a branch whose commit and upstream are read.
pub fn mark(repo: &Path, index: bool, snapshot: bool, name: Option<&str>) -> Mark {
    Mark {
        head: head(repo),
        branch: current_branch(repo),
        index: if index { quiet(repo, &["write-tree"]) } else { None },
        snapshot: if snapshot { quiet(repo, &["stash", "create"]) } else { None },
        named: name.and_then(|n| branch_sha(repo, n)),
        // `for-each-ref` names it even when it is gone, where `@{upstream}` fails.
        upstream: name.and_then(|n| quiet(repo, &["for-each-ref", "--format=%(upstream:short)", &format!("refs/heads/{n}")])),
    }
}

/// The files of a discard, as they are before it: their content goes into the objects of git.
pub fn snapshot_files(repo: &Path, paths: &[(String, bool)]) -> Result<Vec<FileSnap>, String> {
    paths
        .iter()
        .map(|(path, tracked)| {
            let file = repo.join(path);
            let blob = if file.is_file() { Some(text(&run(repo, &["hash-object", "-w", "--", path])?).trim().to_string()) } else { None };
            Ok(FileSnap { path: path.clone(), blob, exec: executable(&file), tracked: *tracked })
        })
        .collect()
}

#[cfg(unix)]
fn executable(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(file).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn executable(_: &Path) -> bool {
    false
}

fn refuse(why: Why, message: impl Into<String>) -> Result<Undone, String> {
    Ok(Undone { refused: Some(Refusal { why, message: message.into() }) })
}

const RAN: Result<Undone, String> = Ok(Undone { refused: None });

/// The branch is current and at `at`; otherwise, why not.
fn on_branch_at(repo: &Path, branch: &str, at: &str) -> Option<String> {
    if current_branch(repo).as_deref() != Some(branch) {
        return Some(format!("You are no longer on {branch}. Nothing was changed."));
    }
    if head(repo).as_deref() != Some(at) {
        return Some(format!("{branch} has moved since. Nothing was changed."));
    }
    None
}

/// Moving `branch` from `from` back to `to` would take commits off it that its remote has.
fn takes_pushed(repo: &Path, branch: &str, from: &str, to: &str) -> bool {
    if holds(repo, &["merge-base", "--is-ancestor", from, to]) {
        return false;
    }
    let Some(upstream) = quiet(repo, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", &format!("{branch}@{{upstream}}")]) else { return false };
    holds(repo, &["merge-base", "--is-ancestor", from, &upstream])
}

fn pushed_message(branch: &str, repo: &Path) -> String {
    let upstream = quiet(repo, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", &format!("{branch}@{{upstream}}")]).unwrap_or_else(|| "its remote".into());
    format!("It is already pushed to {upstream}: undoing it would need a force push.")
}

fn here(repo: &Path) -> Target {
    Target { branch: current_branch(repo), sha: head(repo).unwrap_or_default() }
}

fn is_at(repo: &Path, target: &Target) -> bool {
    let now = here(repo);
    match &target.branch {
        Some(branch) => now.branch.as_deref() == Some(branch.as_str()),
        None => now.branch.is_none() && now.sha == target.sha,
    }
}

fn switch_to(journal: &mut Vec<CommandLog>, repo: &Path, target: &Target) -> Result<(), String> {
    match &target.branch {
        Some(branch) => step(journal, repo, &["switch", branch]),
        None => step(journal, repo, &["switch", "--detach", &target.sha]),
    }
    .map(|_| ())
}

/// A switch that git refuses for local changes is a refusal, not a failure.
fn switch_or_refuse(journal: &mut Vec<CommandLog>, repo: &Path, target: &Target) -> Result<Option<Undone>, String> {
    match switch_to(journal, repo, target) {
        Ok(()) => Ok(None),
        Err(e) if e.contains("would be overwritten") || e.contains("Please commit your changes") => {
            refuse(Why::Changes, "It would overwrite your uncommitted changes. Commit or stash them first.").map(Some)
        }
        Err(e) => Err(e),
    }
}

/// Links the branch `name` again to `upstream`, its remote branch (`origin/feat/x`). git refuses
/// to link a branch to a remote branch that is gone: its configuration is then written as git had
/// it, so that the branch shows gone again.
fn relink(journal: &mut Vec<CommandLog>, repo: &Path, name: &str, upstream: &str) {
    if quiet(repo, &["rev-parse", "--verify", "-q", &format!("refs/remotes/{upstream}")]).is_some() {
        let _ = step(journal, repo, &["branch", "-q", &format!("--set-upstream-to={upstream}"), name]);
        return;
    }
    // The remote is the longest of the remotes that `upstream` starts with: a remote name can
    // hold a slash too.
    let remotes = quiet(repo, &["remote"]).unwrap_or_default();
    let Some(remote) = remotes.lines().filter(|r| upstream.strip_prefix(r).is_some_and(|rest| rest.len() > 1 && rest.starts_with('/'))).max_by_key(|r| r.len()) else {
        return;
    };
    let merge = format!("refs/heads/{}", &upstream[remote.len() + 1..]);
    let _ = step(journal, repo, &["config", &format!("branch.{name}.remote"), remote]);
    let _ = step(journal, repo, &["config", &format!("branch.{name}.merge"), &merge]);
}

/// Runs `step` backward (undo) or forward (redo).
pub fn apply(journal: &mut Vec<CommandLog>, repo: &Path, step_: &Step, redo: bool) -> Result<Undone, String> {
    match step_ {
        Step::Move { branch, before, after } => {
            let (from, to) = if redo { (after, before) } else { (before, after) };
            // `to` is where the branch is now, `from` where it goes.
            if let Some(why) = on_branch_at(repo, branch, to) {
                return refuse(Why::Moved, why);
            }
            if !redo && takes_pushed(repo, branch, to, from) {
                return refuse(Why::Pushed, pushed_message(branch, repo));
            }
            step(journal, repo, &["reset", "-q", "--soft", from])?;
            RAN
        }
        Step::ResetMixed { branch, before, after, index } => {
            if !redo {
                if let Some(why) = on_branch_at(repo, branch, after) {
                    return refuse(Why::Moved, why);
                }
                if quiet(repo, &["write-tree"]) != tree_of(repo, after) {
                    return refuse(Why::Changes, "The staged changes have changed since. Nothing was changed.");
                }
                if takes_pushed(repo, branch, after, before) {
                    return refuse(Why::Pushed, pushed_message(branch, repo));
                }
                step(journal, repo, &["reset", "-q", "--soft", before])?;
                step(journal, repo, &["read-tree", index])?;
            } else {
                if let Some(why) = on_branch_at(repo, branch, before) {
                    return refuse(Why::Moved, why);
                }
                step(journal, repo, &["reset", "-q", "--mixed", after])?;
            }
            RAN
        }
        Step::ResetHard { branch, before, after, snapshot } => {
            if !redo {
                if let Some(why) = on_branch_at(repo, branch, after) {
                    return refuse(Why::Moved, why);
                }
                if !clean(repo) {
                    return refuse(Why::Changes, "It would overwrite your uncommitted changes. Commit or stash them first.");
                }
                if takes_pushed(repo, branch, after, before) {
                    return refuse(Why::Pushed, pushed_message(branch, repo));
                }
                step(journal, repo, &["reset", "-q", "--hard", before])?;
                if let Some(snapshot) = snapshot {
                    step(journal, repo, &["stash", "apply", "-q", "--index", snapshot])?;
                }
            } else {
                if let Some(why) = on_branch_at(repo, branch, before) {
                    return refuse(Why::Moved, why);
                }
                // The changes brought back must be those of the snapshot, untouched since.
                let now = quiet(repo, &["stash", "create"]);
                let same = match (snapshot, &now) {
                    (None, None) => true,
                    (Some(was), Some(is)) => tree_of(repo, was) == tree_of(repo, is) && tree_of(repo, &format!("{was}^2")) == tree_of(repo, &format!("{is}^2")),
                    _ => false,
                };
                if !same {
                    return refuse(Why::Changes, "Your uncommitted changes have changed since: redoing the reset would delete them. Commit or stash them first.");
                }
                step(journal, repo, &["reset", "-q", "--hard", after])?;
            }
            RAN
        }
        Step::Switch { from, to } => {
            let (now, then) = if redo { (from, to) } else { (to, from) };
            if !is_at(repo, now) {
                return refuse(Why::Moved, "HEAD has moved since. Nothing was changed.");
            }
            if let Some(refused) = switch_or_refuse(journal, repo, then)? {
                return Ok(refused);
            }
            RAN
        }
        Step::BranchCreate { name, sha, from } => {
            if !redo {
                if branch_sha(repo, name).as_deref() != Some(sha.as_str()) {
                    return refuse(Why::Moved, format!("{name} has moved since. Nothing was changed."));
                }
                if let Some(from) = from {
                    if current_branch(repo).as_deref() != Some(name.as_str()) {
                        return refuse(Why::Moved, format!("You are no longer on {name}. Nothing was changed."));
                    }
                    if let Some(refused) = switch_or_refuse(journal, repo, from)? {
                        return Ok(refused);
                    }
                }
                step(journal, repo, &["branch", "-q", "-D", name])?;
            } else {
                if branch_sha(repo, name).is_some() {
                    return refuse(Why::Moved, format!("A branch named {name} exists again. Nothing was changed."));
                }
                if from.as_ref().is_some_and(|f| !is_at(repo, f)) {
                    return refuse(Why::Moved, "HEAD has moved since. Nothing was changed.");
                }
                step(journal, repo, &["branch", "-q", name, sha])?;
                if from.is_some() {
                    if let Some(refused) = switch_or_refuse(journal, repo, &Target { branch: Some(name.clone()), sha: sha.clone() })? {
                        return Ok(refused);
                    }
                }
            }
            RAN
        }
        Step::BranchDelete { name, sha, upstream } => {
            if !redo {
                if branch_sha(repo, name).is_some() {
                    return refuse(Why::Moved, format!("A branch named {name} exists again. Nothing was changed."));
                }
                step(journal, repo, &["branch", "-q", name, sha])?;
                if let Some(upstream) = upstream {
                    relink(journal, repo, name, upstream);
                }
            } else {
                if branch_sha(repo, name).as_deref() != Some(sha.as_str()) {
                    return refuse(Why::Moved, format!("{name} has moved since. Nothing was changed."));
                }
                if current_branch(repo).as_deref() == Some(name.as_str()) {
                    return refuse(Why::Moved, format!("You are on {name}: it cannot be deleted. Nothing was changed."));
                }
                step(journal, repo, &["branch", "-q", "-D", name])?;
            }
            RAN
        }
        Step::BranchesDelete { branches } => {
            if !redo {
                if let Some(again) = branches.iter().find(|b| branch_sha(repo, &b.name).is_some()) {
                    return refuse(Why::Moved, format!("A branch named {} exists again. Nothing was changed.", again.name));
                }
                for branch in branches {
                    step(journal, repo, &["branch", "-q", &branch.name, &branch.sha])?;
                    if let Some(upstream) = &branch.upstream {
                        relink(journal, repo, &branch.name, upstream);
                    }
                }
            } else {
                let current = current_branch(repo);
                for branch in branches {
                    if branch_sha(repo, &branch.name).as_deref() != Some(branch.sha.as_str()) {
                        return refuse(Why::Moved, format!("{} has moved since. Nothing was changed.", branch.name));
                    }
                    if current.as_deref() == Some(branch.name.as_str()) {
                        return refuse(Why::Moved, format!("You are on {}: it cannot be deleted. Nothing was changed.", branch.name));
                    }
                }
                for branch in branches {
                    step(journal, repo, &["branch", "-q", "-D", &branch.name])?;
                }
            }
            RAN
        }
        Step::BranchRename { from, to } => {
            let (now, then) = if redo { (from, to) } else { (to, from) };
            if branch_sha(repo, now).is_none() || branch_sha(repo, then).is_some() {
                return refuse(Why::Moved, format!("The branches have changed since: {now} is gone, or {then} exists. Nothing was changed."));
            }
            step(journal, repo, &["branch", "-m", now, then])?;
            RAN
        }
        Step::Discard { files } => {
            if !redo {
                // Each file is as the discard left it: a tracked one as in the index, an untracked one gone.
                for file in files {
                    let as_left = if file.tracked { holds(repo, &["diff", "--quiet", "--", &file.path]) } else { !repo.join(&file.path).exists() };
                    if !as_left {
                        return refuse(Why::Changes, format!("{} has changed since: undoing would overwrite it. Nothing was changed.", file.path));
                    }
                }
                for file in files {
                    let path = repo.join(&file.path);
                    match &file.blob {
                        Some(blob) => {
                            let content = run(repo, &["cat-file", "blob", blob])?;
                            if let Some(dir) = path.parent() {
                                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                            }
                            std::fs::write(&path, content).map_err(|e| format!("{} could not be written: {e}.", file.path))?;
                            set_executable(&path, file.exec);
                        }
                        None => {
                            let _ = std::fs::remove_file(&path);
                        }
                    }
                }
            } else {
                for file in files {
                    let now = repo.join(&file.path);
                    let same = match &file.blob {
                        Some(blob) => now.is_file() && quiet(repo, &["hash-object", "--", &file.path]).as_deref() == Some(blob.as_str()),
                        None => !now.exists(),
                    };
                    if !same {
                        return refuse(Why::Changes, format!("{} has changed since: discarding again would lose it. Nothing was changed.", file.path));
                    }
                }
                let tracked: Vec<&str> = files.iter().filter(|f| f.tracked).map(|f| f.path.as_str()).collect();
                let untracked: Vec<&str> = files.iter().filter(|f| !f.tracked).map(|f| f.path.as_str()).collect();
                if !tracked.is_empty() {
                    let mut args = vec!["restore", "--worktree", "--"];
                    args.extend(&tracked);
                    step(journal, repo, &args)?;
                }
                if !untracked.is_empty() {
                    let mut args = vec!["clean", "-f", "-q", "--"];
                    args.extend(&untracked);
                    step(journal, repo, &args)?;
                }
            }
            RAN
        }
    }
}

#[cfg(unix)]
fn set_executable(path: &Path, on: bool) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = std::fs::metadata(path) {
        let mut perms = meta.permissions();
        let mode = perms.mode();
        perms.set_mode(if on { mode | 0o111 } else { mode & !0o111 });
        let _ = std::fs::set_permissions(path, perms);
    }
}

#[cfg(not(unix))]
fn set_executable(_: &Path, _: bool) {}

#[tauri::command]
pub async fn git_undo_mark(repo: String, index: bool, snapshot: bool, name: Option<String>) -> Result<Done<Mark>, Failed> {
    blocking(move |_| Ok(mark(Path::new(&repo), index, snapshot, name.as_deref()))).await
}

#[tauri::command]
pub async fn git_undo_files(repo: String, tracked: Vec<String>, untracked: Vec<String>) -> Result<Done<Vec<FileSnap>>, Failed> {
    blocking(move |_| {
        let paths: Vec<(String, bool)> = tracked.into_iter().map(|p| (p, true)).chain(untracked.into_iter().map(|p| (p, false))).collect();
        snapshot_files(Path::new(&repo), &paths)
    })
    .await
}

#[tauri::command]
pub async fn git_undo(repo: String, step: Step, redo: bool) -> Result<Done<Undone>, Failed> {
    blocking(move |j| apply(j, Path::new(&repo), &step, redo)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;
    use crate::git::work::tests::Scratch;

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
        apply(&mut Vec::new(), &repo.0, step, false).unwrap()
    }

    fn redo(repo: &Scratch, step: &Step) -> Undone {
        apply(&mut Vec::new(), &repo.0, step, true).unwrap()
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
        assert!(clean(&repo.0));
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
        let before = mark(&repo.0, false, true, None);
        repo.git(&["reset", "-q", "--hard", &first]);
        let step = Step::ResetHard { branch: "main".into(), before: second.clone(), after: first.clone(), snapshot: before.snapshot.clone() };
        assert_eq!(undo(&repo, &step).refused, None);
        assert_eq!(sha(&repo, "HEAD"), second);
        assert_eq!(std::fs::read_to_string(repo.0.join("a.txt")).unwrap(), "two, edited\n");
        assert_eq!(repo.git(&["diff", "--cached", "--name-only"]).trim(), "b.txt");
        // Redone: the same changes, untouched, go again.
        assert_eq!(redo(&repo, &step).refused, None);
        assert_eq!(sha(&repo, "HEAD"), first);
        assert!(clean(&repo.0));
    }

    #[test]
    fn a_mixed_reset_gives_the_index_back() {
        let repo = Scratch::new("undo-mixed");
        let first = commit(&repo, "a.txt", "one\n", "first");
        let second = commit(&repo, "a.txt", "two\n", "second");
        repo.write("b.txt", "staged\n");
        repo.git(&["add", "b.txt"]);
        let before = mark(&repo.0, true, false, None);
        repo.git(&["reset", "-q", "--mixed", &first]);
        let step = Step::ResetMixed { branch: "main".into(), before: second.clone(), after: first, index: before.index.unwrap() };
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
        assert_eq!(current_branch(&repo.0).as_deref(), Some("main"));
        assert_eq!(branch_sha(&repo.0, "feature"), None);
        assert_eq!(redo(&repo, &step).refused, None);
        assert_eq!(current_branch(&repo.0).as_deref(), Some("feature"));

        repo.git(&["switch", "-q", "main"]);
        let switch = Step::Switch { from: Target { branch: Some("feature".into()), sha: first.clone() }, to: Target { branch: Some("main".into()), sha: first.clone() } };
        assert_eq!(undo(&repo, &switch).refused, None);
        assert_eq!(current_branch(&repo.0).as_deref(), Some("feature"));
        repo.git(&["switch", "-q", "main"]);

        repo.git(&["branch", "-q", "-m", "feature", "topic"]);
        let rename = Step::BranchRename { from: "feature".into(), to: "topic".into() };
        assert_eq!(undo(&repo, &rename).refused, None);
        assert!(branch_sha(&repo.0, "feature").is_some());

        repo.git(&["branch", "-q", "-D", "feature"]);
        let delete = Step::BranchDelete { name: "feature".into(), sha: first.clone(), upstream: None };
        assert_eq!(undo(&repo, &delete).refused, None);
        assert_eq!(branch_sha(&repo.0, "feature").as_deref(), Some(first.as_str()));
        assert_eq!(redo(&repo, &delete).refused, None);
        assert_eq!(branch_sha(&repo.0, "feature"), None);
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
        let marked = mark(&clone.0, false, false, Some("gone"));
        assert_eq!(marked.upstream.as_deref(), Some("origin/gone"));

        let branches: Vec<DeletedBranch> = ["kept", "gone", "local"]
            .iter()
            .map(|name| DeletedBranch { name: name.to_string(), sha: first.clone(), upstream: mark(&clone.0, false, false, Some(name)).upstream })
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
        assert_eq!(branch_sha(&clone.0, "kept"), None);
    }

    #[test]
    fn a_discard_is_undone_from_its_snapshot() {
        let repo = Scratch::new("undo-discard");
        commit(&repo, "a.txt", "one\n", "first");
        repo.write("a.txt", "edited\n");
        repo.write("new.txt", "untracked\n");
        let files = snapshot_files(&repo.0, &[("a.txt".into(), true), ("new.txt".into(), false)]).unwrap();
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

    #[test]
    fn the_json_is_frozen() {
        let some = |text: &str| Some(text.to_string());
        let (one, two, main) = (|| "1de100d".to_string(), || "8918368".to_string(), || "main".to_string());
        frozen::received("git", "Mark", &[
            Mark { head: some("1de100d"), branch: some("main"), index: some("aaa1111"), snapshot: some("bbb2222"), named: some("8918368"), upstream: some("origin/topic") },
            Mark::default(),
        ]);
        let snap = |blob: Option<String>| FileSnap { path: "run.sh".into(), blob, exec: true, tracked: true };
        frozen::received("git", "FileSnap", &[snap(some("ccc3333")), snap(None)]);
        let (named, detached) = (|| Target { branch: Some("main".into()), sha: "1de100d".into() }, || Target { branch: None, sha: "8918368".into() });
        frozen::received("git", "Target", &[named(), detached()]);
        let deleted = |upstream: Option<String>| DeletedBranch { name: "topic".into(), sha: "1de100d".into(), upstream };
        frozen::received("git", "DeletedBranch", &[deleted(some("origin/topic")), deleted(None)]);
        frozen::received("git", "Step", &[
            Step::Move { branch: main(), before: one(), after: two() },
            Step::ResetMixed { branch: main(), before: one(), after: two(), index: "aaa1111".into() },
            Step::ResetHard { branch: main(), before: one(), after: two(), snapshot: some("bbb2222") },
            Step::Switch { from: named(), to: detached() },
            Step::BranchCreate { name: "topic".into(), sha: one(), from: Some(named()) },
            Step::BranchDelete { name: "topic".into(), sha: one(), upstream: some("origin/topic") },
            Step::BranchesDelete { branches: vec![deleted(None)] },
            Step::BranchRename { from: "topic".into(), to: "feature".into() },
            Step::Discard { files: vec![snap(None)] },
        ]);
        frozen::sent("git", "Why", &[Why::Moved, Why::Pushed, Why::Changes]);
        let refusal = || Refusal { why: Why::Moved, message: "main has moved since. Nothing was changed.".into() };
        frozen::sent("git", "Refusal", &[refusal()]);
        frozen::sent("git", "Undone", &[Undone { refused: Some(refusal()) }, Undone { refused: None }]);
    }
}
