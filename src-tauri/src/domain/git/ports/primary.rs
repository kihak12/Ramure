//! What can be asked of a repository. `folder` is where it is, or a folder inside it.

use crate::git::model::audit::Audit;
use crate::git::model::changes::{CommitDetail, Diff, Status};
use crate::git::model::command_log::Reply;
use crate::git::model::history::LogResult;
use crate::git::model::refs::{LastFetch, Refs, Relation};

/// Reading a repository: nothing here changes a reference, the index or a file. git may take its
/// time: each method blocks until it has answered.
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

    /// Compares the remote branch `remote` (`origin/main`) with the local branch of the same name.
    fn relation(&self, folder: &str, remote: &str) -> Reply<Relation>;
    /// Changed files that would prevent a switch to a branch. git then refuses the switch, so as not
    /// to overwrite these changes. `remote`: `name` is a remote branch.
    fn switch_blockers(&self, folder: &str, name: &str, remote: bool) -> Reply<Vec<String>>;
    /// Reads the local branches against main: all those that could go, the current branch and main
    /// aside; or the branch `only`, whatever it holds.
    fn audit(&self, folder: &str, only: Option<&str>) -> Reply<Audit>;
}
