//! What can be asked of a repository. `folder` is where it is, or a folder inside it. git may take
//! its time: each method blocks until it has answered.

use crate::git::model::audit::Audit;
use crate::git::model::changes::{CommitDetail, Diff, Status};
use crate::git::model::command_log::Reply;
use crate::git::model::conflict::ConflictFile;
use crate::git::model::history::LogResult;
use crate::git::model::operations::{HistoryOp, Outcome};
use crate::git::model::refs::{LastFetch, RefOp, Refs, Relation};

/// Reading a repository: nothing here changes a reference, the index or a file.
pub trait ReadRepository: Send + Sync {
    /// The history, already laid out for the graph: the `limit` latest commits, or all of them.
    fn history(&self, folder: &str, limit: Option<u32>) -> Result<LogResult, String>;
    fn status(&self, folder: &str) -> Reply<Status>;
    fn refs(&self, folder: &str) -> Reply<Refs>;
    /// The last fetch, made in Ramure or not. `None`: the repository was never fetched.
    fn last_fetch(&self, folder: &str) -> Option<LastFetch>;
    /// Whole message of the last commit, to prefill an amend.
    fn last_message(&self, folder: &str) -> Reply<String>;

    /// The message of a commit, and the files it changes relative to `parent`; to nothing for a
    /// first commit.
    fn commit_detail(&self, folder: &str, sha: &str, parent: Option<&str>) -> Reply<CommitDetail>;
    /// Diff of a file of a commit. `old_path`: its path before a rename.
    fn commit_diff(&self, folder: &str, sha: &str, parent: Option<&str>, path: &str, old_path: Option<&str>) -> Reply<Diff>;
    /// Diff of a file of the working tree, or of the index when `staged`.
    fn file_diff(&self, folder: &str, path: &str, old_path: Option<&str>, staged: bool, untracked: bool) -> Reply<Diff>;
    /// Content of a stash.
    fn stash_diff(&self, folder: &str, index: u32) -> Reply<Diff>;

    /// The versions of a file in conflict, for the three-way editor.
    fn conflict(&self, folder: &str, path: &str) -> Reply<ConflictFile>;

    /// Compares the remote branch `remote` (`origin/main`) with the local branch of the same name.
    fn relation(&self, folder: &str, remote: &str) -> Reply<Relation>;
    /// Changed files that would prevent a switch to a branch. git then refuses the switch, so as not
    /// to overwrite these changes. `remote`: `name` is a remote branch.
    fn switch_blockers(&self, folder: &str, name: &str, remote: bool) -> Reply<Vec<String>>;
    /// Reads the local branches against main: all those that could go, the current branch and main
    /// aside; or the branch `only`, whatever it holds.
    fn audit(&self, folder: &str, only: Option<&str>) -> Reply<Audit>;
}

/// Changing a repository, but for what rewrites its history commit by commit. What changes the
/// index answers with the new status: a single round trip.
pub trait ChangeRepository: Send + Sync {
    fn stage(&self, folder: &str, paths: &[String]) -> Reply<Status>;
    fn unstage(&self, folder: &str, paths: &[String]) -> Reply<Status>;
    /// Discards the unstaged changes: restores the tracked files, deletes the new ones.
    fn discard(&self, folder: &str, tracked: &[String], untracked: &[String]) -> Reply<Status>;
    /// Stages the lines chosen in the diff of a file, or unstages them when they are `staged`.
    /// `lines`: indices in `diff.split('\n')`.
    fn apply_lines(&self, folder: &str, diff: &str, lines: &[usize], staged: bool) -> Reply<Status>;
    /// Creates a commit, or replaces the last one when `amend`.
    fn commit(&self, folder: &str, message: &str, amend: bool) -> Reply<()>;

    /// `action`: `fetch`, `pull`, `push` or `push-force`. `pull_mode`: `ff-only` (the default),
    /// `rebase` or `merge`.
    fn sync(&self, folder: &str, action: &str, pull_mode: Option<&str>) -> Reply<Outcome>;
    /// Answers with what git wrote.
    fn change_refs(&self, folder: &str, op: &RefOp) -> Reply<String>;
    fn change_history(&self, folder: &str, op: &HistoryOp) -> Reply<Outcome>;
    /// Goes on with the operation that a conflict stopped. `action`: `continue`, `skip` or `abort`.
    fn resume(&self, folder: &str, action: &str) -> Reply<Outcome>;

    /// Resolves a file in conflict by keeping a single side. `side`: `ours` or `theirs`.
    fn keep_side(&self, folder: &str, path: &str, side: &str) -> Reply<Status>;
    /// Resolves a file in conflict with `content`.
    fn write_resolution(&self, folder: &str, path: &str, content: &str) -> Reply<Status>;
}

/// Making a repository where there is none.
pub trait CloneRepository: Send + Sync {
    /// Clones `url` into the folder `dest`, which it creates, and answers with it. `progress`
    /// receives each progress line of git. One clone at a time.
    fn clone_into(&self, url: &str, dest: &str, progress: &dyn Fn(String)) -> Reply<String>;
    /// Stops the clone in progress. No effect when there is none.
    fn stop(&self);
    /// Makes a repository of a folder that exists, and answers with it. No effect on one that is
    /// a repository already.
    fn init(&self, folder: &str) -> Reply<String>;
}
