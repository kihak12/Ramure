//! The repositories. git may take its time: each command waits for it apart from the window.

use std::sync::Arc;

use ramure_domain::git::model::audit::{Audit, Cleaned};
use ramure_domain::git::model::changes::{CommitDetail, Diff, Status};
use ramure_domain::git::model::command_log::{Done, Failed, Reply};
use ramure_domain::git::model::conflict::ConflictFile;
use ramure_domain::git::model::history::LogResult;
use ramure_domain::git::model::operations::{HistoryOp, Outcome};
use ramure_domain::git::model::refs::{LastFetch, RefOp, Refs, Relation};
use ramure_domain::git::model::rewriting::{RebasePlan, Reworded, TodoItem};
use ramure_domain::git::model::undo::{DeletedBranch, FileSnap, Mark, Step, Undone};
use ramure_domain::git::ports::primary::{ChangeRepository, CloneRepository, ReadRepository, RewriteHistory, UndoActions};
use tauri::State;
use tauri::async_runtime::spawn_blocking;
use tauri::ipc::Channel;

/// Asks a port on a thread that may wait.
async fn ask<P: ?Sized + Send + Sync + 'static, T: Send + 'static>(
    git: State<'_, Arc<P>>,
    ask: impl FnOnce(&P) -> Reply<T> + Send + 'static,
) -> Reply<T> {
    let git = git.inner().clone();
    spawn_blocking(move || ask(&*git)).await.unwrap_or_else(|e| Err(Failed { message: e.to_string(), commands: Vec::new() }))
}

/// Loads the history of a repository, already laid out for the graph.
#[tauri::command]
pub async fn git_log(git: State<'_, Arc<dyn ReadRepository>>, repo: String, limit: Option<u32>) -> Result<LogResult, String> {
    let git = git.inner().clone();
    spawn_blocking(move || git.history(&repo, limit)).await.map_err(|e| e.to_string())?
}

/// The last fetch of a repository, read on opening it and when the window comes back: fetched
/// long ago, it is fetched again at once (guidelines, 9.18).
#[tauri::command]
pub async fn git_last_fetch(git: State<'_, Arc<dyn ReadRepository>>, repo: String) -> Result<Option<LastFetch>, String> {
    let git = git.inner().clone();
    spawn_blocking(move || git.last_fetch(&repo)).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn git_status(git: State<'_, Arc<dyn ReadRepository>>, repo: String) -> Reply<Status> {
    ask(git, move |git| git.status(&repo)).await
}

#[tauri::command]
pub async fn git_refs(git: State<'_, Arc<dyn ReadRepository>>, repo: String) -> Reply<Refs> {
    ask(git, move |git| git.refs(&repo)).await
}

#[tauri::command]
pub async fn git_head_message(git: State<'_, Arc<dyn ReadRepository>>, repo: String) -> Reply<String> {
    ask(git, move |git| git.last_message(&repo)).await
}

// --- Diffs ---------------------------------------------------------------------------------------

#[tauri::command]
pub async fn git_diff_file(
    git: State<'_, Arc<dyn ReadRepository>>,
    repo: String,
    path: String,
    old_path: Option<String>,
    staged: bool,
    untracked: bool,
) -> Reply<Diff> {
    ask(git, move |git| git.file_diff(&repo, &path, old_path.as_deref(), staged, untracked)).await
}

#[tauri::command]
pub async fn git_commit_detail(
    git: State<'_, Arc<dyn ReadRepository>>,
    repo: String,
    sha: String,
    parent: Option<String>,
) -> Reply<CommitDetail> {
    ask(git, move |git| git.commit_detail(&repo, &sha, parent.as_deref())).await
}

#[tauri::command]
pub async fn git_diff_commit(
    git: State<'_, Arc<dyn ReadRepository>>,
    repo: String,
    sha: String,
    parent: Option<String>,
    path: String,
    old_path: Option<String>,
) -> Reply<Diff> {
    ask(git, move |git| git.commit_diff(&repo, &sha, parent.as_deref(), &path, old_path.as_deref())).await
}

#[tauri::command]
pub async fn git_stash_show(git: State<'_, Arc<dyn ReadRepository>>, repo: String, index: u32) -> Reply<Diff> {
    ask(git, move |git| git.stash_diff(&repo, index)).await
}

// --- Branches ------------------------------------------------------------------------------------

#[tauri::command]
pub async fn git_remote_relation(git: State<'_, Arc<dyn ReadRepository>>, repo: String, remote: String) -> Reply<Relation> {
    ask(git, move |git| git.relation(&repo, &remote)).await
}

#[tauri::command]
pub async fn git_switch_blockers(
    git: State<'_, Arc<dyn ReadRepository>>,
    repo: String,
    name: String,
    remote: bool,
) -> Reply<Vec<String>> {
    ask(git, move |git| git.switch_blockers(&repo, &name, remote)).await
}

#[tauri::command]
pub async fn git_branches_audit(git: State<'_, Arc<dyn ReadRepository>>, repo: String, only: Option<String>) -> Reply<Audit> {
    ask(git, move |git| git.audit(&repo, only.as_deref())).await
}

// --- The index and the commits -------------------------------------------------------------------

#[tauri::command]
pub async fn git_stage(git: State<'_, Arc<dyn ChangeRepository>>, repo: String, paths: Vec<String>) -> Reply<Status> {
    ask(git, move |git| git.stage(&repo, &paths)).await
}

#[tauri::command]
pub async fn git_unstage(git: State<'_, Arc<dyn ChangeRepository>>, repo: String, paths: Vec<String>) -> Reply<Status> {
    ask(git, move |git| git.unstage(&repo, &paths)).await
}

#[tauri::command]
pub async fn git_discard(
    git: State<'_, Arc<dyn ChangeRepository>>,
    repo: String,
    tracked: Vec<String>,
    untracked: Vec<String>,
) -> Reply<Status> {
    ask(git, move |git| git.discard(&repo, &tracked, &untracked)).await
}

#[tauri::command]
pub async fn git_apply_lines(
    git: State<'_, Arc<dyn ChangeRepository>>,
    repo: String,
    diff: String,
    lines: Vec<usize>,
    staged: bool,
) -> Reply<Status> {
    ask(git, move |git| git.apply_lines(&repo, &diff, &lines, staged)).await
}

#[tauri::command]
pub async fn git_commit(git: State<'_, Arc<dyn ChangeRepository>>, repo: String, message: String, amend: bool) -> Reply<()> {
    ask(git, move |git| git.commit(&repo, &message, amend)).await
}

// --- The remotes, the references and the history -------------------------------------------------

#[tauri::command]
pub async fn git_sync(
    git: State<'_, Arc<dyn ChangeRepository>>,
    repo: String,
    action: String,
    pull_mode: Option<String>,
) -> Reply<Outcome> {
    ask(git, move |git| git.sync(&repo, &action, pull_mode.as_deref())).await
}

#[tauri::command]
pub async fn git_ref_op(git: State<'_, Arc<dyn ChangeRepository>>, repo: String, op: RefOp) -> Reply<String> {
    ask(git, move |git| git.change_refs(&repo, &op)).await
}

#[tauri::command]
pub async fn git_branches_delete(
    git: State<'_, Arc<dyn ChangeRepository>>,
    repo: String,
    branches: Vec<DeletedBranch>,
) -> Reply<Cleaned> {
    ask(git, move |git| git.delete_branches(&repo, &branches)).await
}

#[tauri::command]
pub async fn git_history(git: State<'_, Arc<dyn ChangeRepository>>, repo: String, op: HistoryOp) -> Reply<Outcome> {
    ask(git, move |git| git.change_history(&repo, &op)).await
}

#[tauri::command]
pub async fn git_operate(git: State<'_, Arc<dyn ChangeRepository>>, repo: String, action: String) -> Reply<Outcome> {
    ask(git, move |git| git.resume(&repo, &action)).await
}

#[tauri::command]
pub async fn git_rebase_plan(git: State<'_, Arc<dyn RewriteHistory>>, repo: String, sha: String) -> Reply<RebasePlan> {
    ask(git, move |git| git.rebase_plan(&repo, &sha)).await
}

#[tauri::command]
pub async fn git_rebase_interactive(
    git: State<'_, Arc<dyn RewriteHistory>>,
    repo: String,
    base: Option<String>,
    todo: Vec<TodoItem>,
) -> Reply<Outcome> {
    ask(git, move |git| git.rebase(&repo, base.as_deref(), &todo)).await
}

#[tauri::command]
pub async fn git_reword(git: State<'_, Arc<dyn RewriteHistory>>, repo: String, sha: String, message: String) -> Reply<Reworded> {
    ask(git, move |git| git.reword(&repo, &sha, &message)).await
}

// --- Undoing -------------------------------------------------------------------------------------

#[tauri::command]
pub async fn git_undo_mark(
    git: State<'_, Arc<dyn UndoActions>>,
    repo: String,
    index: bool,
    snapshot: bool,
    name: Option<String>,
) -> Result<Done<Mark>, Failed> {
    ask(git, move |git| git.mark(&repo, index, snapshot, name.as_deref())).await
}

#[tauri::command]
pub async fn git_undo_files(
    git: State<'_, Arc<dyn UndoActions>>,
    repo: String,
    tracked: Vec<String>,
    untracked: Vec<String>,
) -> Result<Done<Vec<FileSnap>>, Failed> {
    ask(git, move |git| git.keep_files(&repo, &tracked, &untracked)).await
}

#[tauri::command]
pub async fn git_undo(git: State<'_, Arc<dyn UndoActions>>, repo: String, step: Step, redo: bool) -> Result<Done<Undone>, Failed> {
    ask(git, move |git| if redo { git.redo(&repo, &step) } else { git.undo(&repo, &step) }).await
}

// --- The conflicts -------------------------------------------------------------------------------

#[tauri::command]
pub async fn git_conflict_read(git: State<'_, Arc<dyn ReadRepository>>, repo: String, path: String) -> Reply<ConflictFile> {
    ask(git, move |git| git.conflict(&repo, &path)).await
}

#[tauri::command]
pub async fn git_conflict_write(
    git: State<'_, Arc<dyn ChangeRepository>>,
    repo: String,
    path: String,
    content: String,
    versions: String,
) -> Reply<Status> {
    ask(git, move |git| git.write_resolution(&repo, &path, &content, &versions)).await
}

#[tauri::command]
pub async fn git_resolve(git: State<'_, Arc<dyn ChangeRepository>>, repo: String, path: String, side: String) -> Reply<Status> {
    ask(git, move |git| git.keep_side(&repo, &path, &side)).await
}

// --- New repositories ----------------------------------------------------------------------------

#[tauri::command]
pub async fn git_clone(
    git: State<'_, Arc<dyn CloneRepository>>,
    url: String,
    dest: String,
    on_progress: Channel<String>,
) -> Result<Done<String>, Failed> {
    let progress = move |line| {
        let _ = on_progress.send(line);
    };
    ask(git, move |git| git.clone_into(&url, &dest, &progress)).await
}

#[tauri::command]
pub fn git_clone_cancel(git: State<'_, Arc<dyn CloneRepository>>) {
    git.stop();
}

#[tauri::command]
pub async fn git_init(git: State<'_, Arc<dyn CloneRepository>>, path: String) -> Result<Done<String>, Failed> {
    ask(git, move |git| git.init(&path)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;
    use ramure_domain::git::model::audit::{Audited, Kept};
    use ramure_domain::git::model::changes::{FileChange, Lines};
    use ramure_domain::git::model::command_log::CommandLog;
    use ramure_domain::git::model::history::{CommitRow, RefLabel, Timings};
    use ramure_domain::git::model::operations::Operation;
    use ramure_domain::git::model::refs::{Branch, NamedRef, Stash};
    use ramure_domain::git::model::rewriting::PlanCommit;
    use ramure_domain::git::model::undo::{Refusal, Target, Why};

    fn some(text: &str) -> Option<String> {
        Some(text.to_string())
    }

    #[test]
    fn the_json_of_the_command_log_is_frozen() {
        let log = || CommandLog { command: "git status".into(), ms: 12.5, ok: true, read: true };
        frozen::sent("git", "CommandLog", &[log()]);
        frozen::sent("git", "Done", &[Done { data: "output", commands: vec![log()] }]);
        frozen::sent("git", "Failed", &[Failed { message: "fatal: not a git repository".into(), commands: vec![log()] }]);
    }

    #[test]
    fn the_json_of_the_history_is_frozen() {
        let label = |name: &str, kind: &'static str| RefLabel { name: name.into(), kind };
        let refs = || vec![label("main", "head"), label("v1", "tag"), label("origin/main", "remote")];
        frozen::sent("git", "RefLabel", &[refs(), vec![label("HEAD", "detached"), label("main", "local")]].concat());
        let row = || CommitRow {
            sha: "1de100d".into(),
            parents: vec!["8918368".into()],
            author: "Ada".into(),
            time: 1_700_000_000,
            refs: refs(),
            subject: "Add a page".into(),
            lane: 1,
            edges: vec![[0, 1, 2]],
            wip: false,
            local_only: true,
        };
        frozen::sent("git", "CommitRow", &[row()]);
        let timings = || Timings { git_ms: 12.5, parse_ms: 1.5, layout_ms: 0.5 };
        frozen::sent("git", "Timings", &[timings()]);
        let result = |branch: Option<&str>| LogResult {
            repo: "/home/ada/shop".into(),
            name: "shop".into(),
            branch: branch.map(String::from),
            commits: vec![row()],
            max_lanes: 2,
            truncated: true,
            wip_files: 3,
            timings: timings(),
            commands: vec![CommandLog { command: "git log".into(), ms: 12.5, ok: true, read: true }],
        };
        frozen::sent("git", "LogResult", &[result(Some("main")), result(None)]);
    }

    #[test]
    fn the_json_of_the_changes_is_frozen() {
        let lines = Lines { added: 12, removed: 3, binary: false };
        frozen::sent("git", "Lines", &[lines]);
        let file = |path: &str, kind: &'static str| FileChange { path: path.into(), old_path: None, kind, lines: None, versions: None };
        let moved = |path: &str, from: &str, kind: &'static str| FileChange { old_path: some(from), ..file(path, kind) };
        let files = vec![
            FileChange { lines: Some(lines), ..file("a", "added") },
            file("d", "deleted"),
            moved("new", "old", "renamed"),
            moved("copy", "from", "copied"),
            file("t", "typechange"),
            file("m", "modified"),
        ];
        frozen::sent("git", "FileChange", &files);
        let status = Status {
            head: some("abc"),
            branch: some("main"),
            upstream: some("origin/main"),
            ahead: 2,
            behind: 1,
            staged: vec![file("both.rs", "modified")],
            unstaged: vec![file("both.rs", "modified"), FileChange { versions: some("aaa bbb ccc"), ..file("clash.rs", "conflict") }, file("todo.md", "untracked")],
            operation: Some(Operation::Merge),
        };
        frozen::sent("git", "Status", &[status, Status::default()]);
        frozen::sent("git", "Diff", &[Diff { text: "+one\n".into(), truncated: true }]);
        frozen::sent("git", "CommitDetail", &[CommitDetail { message: "Add a page".into(), files }]);
    }

    #[test]
    fn the_json_of_the_references_is_frozen() {
        let branch = |upstream: Option<String>| Branch { name: "main".into(), sha: "1de100d".into(), upstream, ahead: 2, behind: 1, gone: false, current: true };
        frozen::sent("git", "Branch", &[branch(some("origin/main")), branch(None)]);
        let named = || NamedRef { name: "origin/main".into(), sha: "1de100d".into() };
        frozen::sent("git", "NamedRef", &[named()]);
        let stash = || Stash { index: 0, sha: "1de100d".into(), message: "On main: wip".into(), time: 1_700_000_000 };
        frozen::sent("git", "Stash", &[stash()]);
        frozen::sent("git", "Refs", &[Refs {
            branches: vec![branch(None)],
            remotes: vec![named()],
            tags: vec![NamedRef { name: "v1".into(), sha: "1de100d".into() }],
            stashes: vec![stash()],
            remote_names: vec!["origin".into()],
        }]);
        frozen::sent("git", "Relation", &[Relation { local: some("main"), ahead: 2, behind: 1 }, Relation { local: None, ahead: 0, behind: 0 }]);
        frozen::sent("git", "LastFetch", &[LastFetch { at: 1_700_000_000_000, ok: true }]);
    }

    #[test]
    fn the_json_of_the_audit_is_frozen() {
        let read = Audited {
            name: "feature/login".into(),
            sha: "1de100d".into(),
            upstream: some("origin/feature/login"),
            gone: true,
            remote_branch: some("origin/feature/login"),
            merged: true,
            content: true,
            fresh: true,
            lost: 2,
            last_lost: some("Export to CSV"),
            worktree: some("../hotfix"),
        };
        let bare = Audited { upstream: None, remote_branch: None, last_lost: None, worktree: None, ..read.clone() };
        frozen::sent("git", "Audit", &[
            Audit { base: some("main"), remote_base: some("origin/main"), branches: vec![read.clone()] },
            Audit { base: None, remote_base: None, branches: vec![] },
        ]);
        frozen::sent("git", "Audited", &[read, bare]);
        let kept = || Kept { name: "topic".into(), why: "topic has moved since: kept.".into() };
        frozen::sent("git", "Kept", &[kept()]);
        let deleted = vec![DeletedBranch { name: "old/spike".into(), sha: "1de100d".into(), upstream: None }];
        frozen::sent("git", "Cleaned", &[Cleaned { deleted, kept: vec![kept()] }]);
    }

    #[test]
    fn the_json_of_the_operations_is_frozen() {
        // The interface tells them apart by these names.
        let names = [Operation::Merge, Operation::Rebase, Operation::CherryPick, Operation::Revert].map(|o| serde_json::to_value(o).unwrap());
        assert_eq!(names, ["merge", "rebase", "cherry-pick", "revert"]);
        frozen::sent("git", "Outcome", &[
            Outcome { output: "CONFLICT".into(), stopped: Some(Operation::Merge) },
            Outcome { output: "Already up to date.".into(), stopped: None },
        ]);
        frozen::sent("git", "ConflictFile", &[
            ConflictFile { base: some("1\n"), ours: some("2\n"), theirs: some("3\n"), merged: some("<<<<<<<\n"), binary: false, versions: "aaa bbb ccc".into() },
            ConflictFile { base: None, ours: None, theirs: None, merged: None, binary: true, versions: "aaa bbb ccc".into() },
        ]);
    }

    #[test]
    fn the_json_of_the_rewriting_is_frozen() {
        let planned = || PlanCommit { sha: "1de100d".into(), subject: "Add a page".into(), message: "Add a page\n\nWith its style.".into() };
        frozen::sent("git", "PlanCommit", &[planned()]);
        frozen::sent("git", "RebasePlan", &[
            RebasePlan { base: some("8918368"), commits: vec![planned()], pushed: true },
            RebasePlan { base: None, commits: vec![], pushed: false },
        ]);
        frozen::sent("git", "Reworded", &[Reworded { sha: "1de100d".into(), replayed: 2, pushed: true }]);
        frozen::received("git", "TodoItem", &[
            TodoItem { action: "reword".into(), sha: "1de100d".into(), message: some("Add a page") },
            TodoItem { action: "pick".into(), sha: "1de100d".into(), message: None },
        ]);
    }

    #[test]
    fn the_json_of_the_undo_is_frozen() {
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

    #[test]
    fn the_json_of_what_is_asked_is_frozen() {
        let (name, sha) = (|| "topic".to_string(), || "1de100d".to_string());
        frozen::received("git", "RefOp", &[
            RefOp::Switch { name: name() },
            RefOp::SwitchRemote { name: "origin/topic".into() },
            RefOp::Detach { sha: sha() },
            RefOp::BranchCreate { name: name(), start: "main".into(), switch: true },
            RefOp::BranchRename { name: name(), new_name: "feature".into() },
            RefOp::BranchDelete { name: name(), force: true },
            RefOp::RemoteBranchDelete { name: "origin/topic".into() },
            RefOp::TagCreate { name: "v1".into(), sha: sha(), message: "First".into() },
            RefOp::TagDelete { name: "v1".into() },
            RefOp::TagPush { name: "v1".into() },
            RefOp::TagDeleteRemote { name: "v1".into() },
            RefOp::StashPush { message: "wip".into() },
            RefOp::StashPop { index: 0 },
            RefOp::StashApply { index: 1 },
            RefOp::StashDrop { index: 2 },
        ]);
        frozen::received("git", "HistoryOp", &[
            HistoryOp::Merge { target: name() },
            HistoryOp::Rebase { onto: "main".into() },
            HistoryOp::CherryPick { sha: sha(), mainline: true },
            HistoryOp::Revert { sha: sha(), mainline: false },
            HistoryOp::Reset { sha: sha(), mode: "soft".into() },
        ]);
    }
}
