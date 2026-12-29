//! Reading the repositories. git may take its time: each command waits for it apart from the window.

use std::sync::Arc;

use ramure_domain::git::model::audit::Audit;
use ramure_domain::git::model::changes::{CommitDetail, Diff, Status};
use ramure_domain::git::model::command_log::{Failed, Reply};
use ramure_domain::git::model::history::LogResult;
use ramure_domain::git::model::refs::{LastFetch, Refs, Relation};
use ramure_domain::git::ports::primary::ReadRepository;
use tauri::State;
use tauri::async_runtime::spawn_blocking;

/// Reads a repository on a thread that may wait.
async fn read<T: Send + 'static>(
    git: State<'_, Arc<dyn ReadRepository>>,
    read: impl FnOnce(&dyn ReadRepository) -> Reply<T> + Send + 'static,
) -> Reply<T> {
    let git = git.inner().clone();
    spawn_blocking(move || read(&*git)).await.unwrap_or_else(|e| Err(Failed { message: e.to_string(), commands: Vec::new() }))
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
    read(git, move |git| git.status(&repo)).await
}

#[tauri::command]
pub async fn git_refs(git: State<'_, Arc<dyn ReadRepository>>, repo: String) -> Reply<Refs> {
    read(git, move |git| git.refs(&repo)).await
}

#[tauri::command]
pub async fn git_head_message(git: State<'_, Arc<dyn ReadRepository>>, repo: String) -> Reply<String> {
    read(git, move |git| git.last_message(&repo)).await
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
    read(git, move |git| git.file_diff(&repo, &path, old_path.as_deref(), staged, untracked)).await
}

#[tauri::command]
pub async fn git_commit_detail(
    git: State<'_, Arc<dyn ReadRepository>>,
    repo: String,
    sha: String,
    parent: Option<String>,
) -> Reply<CommitDetail> {
    read(git, move |git| git.commit_detail(&repo, &sha, parent.as_deref())).await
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
    read(git, move |git| git.commit_diff(&repo, &sha, parent.as_deref(), &path, old_path.as_deref())).await
}

#[tauri::command]
pub async fn git_stash_show(git: State<'_, Arc<dyn ReadRepository>>, repo: String, index: u32) -> Reply<Diff> {
    read(git, move |git| git.stash_diff(&repo, index)).await
}

// --- Branches ------------------------------------------------------------------------------------

#[tauri::command]
pub async fn git_remote_relation(git: State<'_, Arc<dyn ReadRepository>>, repo: String, remote: String) -> Reply<Relation> {
    read(git, move |git| git.relation(&repo, &remote)).await
}

#[tauri::command]
pub async fn git_switch_blockers(
    git: State<'_, Arc<dyn ReadRepository>>,
    repo: String,
    name: String,
    remote: bool,
) -> Reply<Vec<String>> {
    read(git, move |git| git.switch_blockers(&repo, &name, remote)).await
}

#[tauri::command]
pub async fn git_branches_audit(git: State<'_, Arc<dyn ReadRepository>>, repo: String, only: Option<String>) -> Reply<Audit> {
    read(git, move |git| git.audit(&repo, only.as_deref())).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;
    use ramure_domain::git::model::audit::Audited;
    use ramure_domain::git::model::changes::{FileChange, Lines};
    use ramure_domain::git::model::command_log::{CommandLog, Done};
    use ramure_domain::git::model::history::{CommitRow, RefLabel, Timings};
    use ramure_domain::git::model::refs::{Branch, NamedRef, Stash};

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
        let file = |path: &str, kind: &'static str| FileChange { path: path.into(), old_path: None, kind, lines: None };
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
            unstaged: vec![file("both.rs", "modified"), file("clash.rs", "conflict"), file("todo.md", "untracked")],
            operation: Some("merge"),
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
    }
}
