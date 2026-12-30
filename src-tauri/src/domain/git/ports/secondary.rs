//! What the use cases need from git. These ports speak of Git, not of its command line: which
//! command answers, and how its output reads, is for the adapter.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::git::model::changes::{Diff, FileChange, Lines, Status};
use crate::git::model::command_log::CommandLog;
use crate::git::model::conflict::{Side, Version};
use crate::git::model::history::Commit;
use crate::git::model::operations::{Operation, PullMode, ResetMode, Resume};
use crate::git::model::refs::{Branch, BranchRef, LastFetch, Refs};
use crate::git::model::rewriting::Replay;
use crate::git::model::undo::{FileSnap, Target};

pub trait Git: Send + Sync {
    /// Opens the repository of `folder` for one operation. It is not checked: what is asked of it
    /// next says when there is none.
    fn open(&self, folder: &str) -> Box<dyn Repository>;
}

/// A repository, open for one operation and on one thread. It keeps the commands it runs for the
/// command log, but for the checks that would only clutter it.
///
/// The first three traits read it, the others change it. What changes something answers with what
/// git wrote, or with nothing when it has nothing to say; an error is the message of git.
pub trait Repository:
    History + WorkingTree + References + Staging + Branching + Remotes + Operations + Conflicts + Replaying + Restoring
{
    /// The commands run since it was opened, in their order.
    fn commands(&self) -> Vec<CommandLog>;
    /// Makes a repository of the folder. One that is there already stays as it is.
    fn init(&self) -> Result<(), String>;
}

/// Commits read at once, and the time it took.
pub struct Commits {
    pub list: Vec<Commit>,
    pub git_ms: f64,
    pub parse_ms: f64,
}

pub trait History {
    /// The root of the working tree.
    fn root(&self) -> Result<String, String>;
    /// The commit of HEAD; none on a branch with no commit yet.
    fn head(&self) -> Option<String>;
    /// The current branch; none when HEAD is detached.
    fn branch(&self) -> Option<String>;
    /// The commits of HEAD and of every reference, `most` at most, each one before its parents.
    /// Neither the stashes nor the backups of Ramure count. None in a repository with no commit.
    fn commits(&self, most: Option<usize>) -> Result<Commits, String>;

    fn message(&self, sha: &str) -> Result<String, String>;
    fn last_message(&self) -> Result<String, String>;
    /// The files that `sha` changes relative to `parent`, or to nothing.
    fn changes(&self, sha: &str, parent: Option<&str>) -> Result<Vec<FileChange>, String>;
    /// How many lines, by path: the new one for a rename.
    fn line_counts(&self, sha: &str, parent: Option<&str>) -> Result<HashMap<String, Lines>, String>;
    fn commit_diff(&self, sha: &str, parent: Option<&str>, path: &str, old_path: Option<&str>) -> Result<Diff, String>;

    /// How many commits `branch` holds that `other` does not, then the reverse.
    fn apart(&self, branch: &BranchRef, other: &BranchRef) -> Result<(u32, u32), String>;
    /// Whether this git can merge two commits without touching the working tree.
    fn merges_aside(&self) -> bool;
    /// The tree that merging `sha` into `base` gives; none when they conflict.
    fn merged_tree(&self, base: &str, sha: &str) -> Option<String>;
    /// The commits of the local branch `name`, at `sha`, that no other branch, remote branch, tag
    /// or HEAD holds: their count, and the subject of the last.
    fn only_on(&self, name: &str, sha: &str) -> Result<(u32, Option<String>), String>;
}

pub trait WorkingTree {
    fn status(&self) -> Result<Status, String>;
    /// How many files changed: what the status says, without reading it whole.
    fn count_changes(&self) -> Result<usize, String>;
    /// Diff of a tracked file, or of its version in the index when `staged`.
    fn file_diff(&self, path: &str, old_path: Option<&str>, staged: bool) -> Result<Diff, String>;
    /// Diff of a file that git does not know: all of it is new.
    fn new_file_diff(&self, path: &str) -> Result<Diff, String>;
    /// The tracked files that differ from HEAD, in the index or in the working tree.
    fn touched(&self) -> Result<Vec<String>, String>;
    /// The files that differ between HEAD and `branch`.
    fn differing(&self, branch: &BranchRef) -> Result<Vec<String>, String>;
}

/// Where a branch is: its commit, and the tree of this commit.
#[derive(Clone, Debug, PartialEq)]
pub struct Tip {
    pub sha: String,
    pub tree: String,
}

/// The working trees of a repository.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Worktrees {
    /// The path of this one.
    pub here: String,
    /// Each branch checked out in one of them, and the path of this one.
    pub branches: Vec<(String, String)>,
}

pub trait References {
    /// Everything the interface lists: branches, tags, stashes, remotes.
    fn refs(&self) -> Result<Refs, String>;
    /// The current branch, as `History::branch` says it: a check, which the command log leaves out.
    fn current_branch(&self) -> Option<String>;
    /// The commit of HEAD, as `History::head` says it: a check too.
    fn current_commit(&self) -> Option<String>;
    /// The commit of the local branch `name`; none when it does not exist.
    fn branch_commit(&self, name: &str) -> Option<String>;
    /// The remote branch that the local branch `name` follows, even gone: `origin/main`.
    fn upstream(&self, name: &str) -> Option<String>;
    /// Whether `sha` is one of the commits of `tip`, a commit or a remote branch.
    fn holds(&self, tip: &str, sha: &str) -> bool;
    /// The local branches, and the names of the remote ones.
    fn branches(&self) -> Result<(Vec<Branch>, HashSet<String>), String>;
    fn remotes(&self) -> Result<Vec<String>, String>;
    /// The default branch that `remote` names: `main`.
    fn default_branch(&self, remote: &str) -> Option<String>;
    fn exists(&self, branch: &BranchRef) -> bool;
    /// None when the branch does not exist.
    fn tip(&self, branch: &BranchRef) -> Option<Tip>;
    /// The local branches whose commits are all in `base`.
    fn merged_into(&self, base: &BranchRef) -> Result<HashSet<String>, String>;
    /// Whether the local branch `name` has moved since it was created. When git does not remember,
    /// it has not.
    fn has_moved(&self, name: &str) -> bool;
    fn worktrees(&self) -> Result<Worktrees, String>;
    fn stash_diff(&self, index: u32) -> Result<Diff, String>;
    fn last_fetch(&self) -> Option<LastFetch>;
}

/// The index and the files, up to the commit.
pub trait Staging {
    /// Puts the files in the index as they are now; one that was deleted leaves it.
    fn stage(&self, paths: &[String]) -> Result<(), String>;
    /// Gives the files back, in the index, the content of the last commit; there may be none yet.
    fn unstage(&self, paths: &[String]) -> Result<(), String>;
    /// Gives tracked files back the content they have in the index.
    fn restore(&self, paths: &[String]) -> Result<(), String>;
    /// Deletes files that git does not know.
    fn delete_untracked(&self, paths: &[String]) -> Result<(), String>;
    /// Applies a patch to the index alone, or takes it back out when `reverse`.
    fn patch_index(&self, patch: &str, reverse: bool) -> Result<(), String>;
    /// Commits the index; in place of the last commit when `amend`.
    fn commit(&self, message: &str, amend: bool) -> Result<(), String>;
}

/// The branches, the tags and the stashes: what changes them.
pub trait Branching {
    fn switch(&self, branch: &str) -> Result<String, String>;
    /// Creates the local branch that follows `remote_branch` (`origin/x`), and switches to it.
    fn switch_tracking(&self, remote_branch: &str) -> Result<String, String>;
    /// Leaves the current branch for a commit.
    fn detach(&self, sha: &str) -> Result<String, String>;
    /// Moves the current branch forward to `branch`; refused when that would take a merge.
    fn fast_forward(&self, branch: &BranchRef) -> Result<String, String>;

    fn is_branch_name(&self, name: &str) -> bool;
    fn create_branch(&self, name: &str, start: &str, switch: bool) -> Result<String, String>;
    fn rename_branch(&self, name: &str, new_name: &str) -> Result<String, String>;
    /// Without `force`, a branch that holds commits of its own is refused.
    fn delete_branch(&self, name: &str, force: bool) -> Result<String, String>;

    fn is_tag_name(&self, name: &str) -> bool;
    /// An annotated tag when there is a message.
    fn create_tag(&self, name: &str, sha: &str, message: Option<&str>) -> Result<String, String>;
    fn delete_tag(&self, name: &str) -> Result<String, String>;

    /// Puts the changes aside, the new files included.
    fn stash(&self, message: Option<&str>) -> Result<String, String>;
    fn apply_stash(&self, index: u32) -> Result<String, String>;
    /// Applies it, then deletes it.
    fn pop_stash(&self, index: u32) -> Result<String, String>;
    fn drop_stash(&self, index: u32) -> Result<String, String>;
}

pub trait Remotes {
    /// Fetches from every remote, and forgets the branches that are gone there.
    fn fetch(&self) -> Result<String, String>;
    fn pull(&self, mode: PullMode) -> Result<String, String>;
    /// Pushes the current branch; for the first time to the remote `publish_on`, which it then
    /// follows. `force` still refuses to overwrite work that was not fetched.
    fn push(&self, force: bool, publish_on: Option<&str>) -> Result<String, String>;
    fn delete_remote_branch(&self, remote: &str, branch: &str) -> Result<String, String>;
    fn push_tag(&self, remote: &str, name: &str) -> Result<String, String>;
    fn delete_remote_tag(&self, remote: &str, name: &str) -> Result<String, String>;
}

/// What brings commits together, or moves the current branch. `mainline`: the commit is a merge,
/// and its changes are taken relative to its first parent.
pub trait Operations {
    /// The operation that is stopped in the repository.
    fn operation(&self) -> Option<Operation>;
    fn merge(&self, target: &str) -> Result<String, String>;
    fn rebase(&self, onto: &str) -> Result<String, String>;
    fn cherry_pick(&self, sha: &str, mainline: bool) -> Result<String, String>;
    fn revert(&self, sha: &str, mainline: bool) -> Result<String, String>;
    fn reset(&self, sha: &str, mode: ResetMode) -> Result<String, String>;
    fn resume(&self, operation: Operation, how: Resume) -> Result<String, String>;
    /// Keeps the commit of HEAD under this name, apart from the branches: the history never shows it.
    fn back_up(&self, name: &str) -> Result<(), String>;
}

/// The files in conflict. `path` is inside the repository.
pub trait Conflicts {
    /// The versions the file is between, as the status names them: the ancestor, then the two sides.
    /// None when it is not in conflict.
    fn versions(&self, path: &str) -> Result<Option<String>, String>;
    /// None when this version does not exist.
    fn version(&self, path: &str, version: Version) -> Option<Vec<u8>>;
    /// The file in the working tree; none when it cannot be read.
    fn content(&self, path: &str) -> Option<Vec<u8>>;
    fn is_link(&self, path: &str) -> bool;
    /// Writes the file in the working tree. The error is the reason alone.
    fn write(&self, path: &str, content: &str) -> Result<(), String>;
    /// Writes the version of a side in the working tree. False when this side deleted the file:
    /// there is nothing to write.
    fn take(&self, path: &str, side: Side) -> Result<bool, String>;
    /// Ends the conflict with the file as it is in the working tree.
    fn mark_resolved(&self, path: &str) -> Result<(), String>;
    /// Ends the conflict by deleting the file.
    fn delete(&self, path: &str) -> Result<(), String>;
}

/// A commit of the current branch, and its whole message.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub sha: String,
    pub message: String,
    pub is_merge: bool,
}

/// Rewriting the commits of the current branch, and what must be known before.
pub trait Replaying {
    /// The full SHA of a commit.
    fn commit_named(&self, sha: &str) -> Result<String, String>;
    /// The commit that is `steps` commits before HEAD: that of HEAD for 0.
    fn before_head(&self, steps: usize) -> Result<String, String>;
    fn is_on_current_branch(&self, sha: &str) -> bool;
    /// Whether a remote branch holds the commit.
    fn is_on_a_remote(&self, sha: &str) -> Result<bool, String>;
    /// The first one is the commit it follows; none for a first commit.
    fn parents(&self, sha: &str) -> Result<Vec<String>, String>;
    /// The commits of HEAD that come after `sha`, or all of them, the oldest first.
    fn written_after(&self, sha: Option<&str>) -> Result<Vec<Written>, String>;
    /// The same ones, without what they hold.
    fn commits_after(&self, sha: &str) -> Result<Vec<String>, String>;
    /// Whether one of them is a merge.
    fn has_merge_after(&self, sha: &str) -> Result<bool, String>;
    fn is_detached(&self) -> bool;
    /// Whether a tracked file has changes that are not committed.
    fn has_changes(&self) -> Result<bool, String>;

    /// Gives the last commit another message. What is staged stays staged.
    fn reword_last(&self, message: &str) -> Result<(), String>;
    /// Replaces the commits that come after `onto`, or all of them, with those of this list, in
    /// its order.
    fn replay(&self, onto: Option<&str>, commits: &[(String, Replay)]) -> Result<String, String>;
}

/// Why HEAD stayed where it was.
#[derive(Clone, Debug, PartialEq)]
pub enum NotSwitched {
    /// Files with changes would be overwritten.
    Changes,
    /// The message of git.
    Failed(String),
}

/// What an undo needs: a state kept aside in the objects of git, under a name; then what tells
/// whether something has changed since, and what gives the state back. Only what changes the
/// repository is in the command log. `path` is inside the repository.
pub trait Restoring {
    /// Keeps the content of the index; none while files are in conflict.
    fn keep_index(&self) -> Option<String>;
    /// Keeps the changes of the index and of the tracked files; none when there are none.
    fn keep_changes(&self) -> Option<String>;
    /// Keeps a file as it is, there or not.
    fn keep_file(&self, path: &str, tracked: bool) -> Result<FileSnap, String>;

    /// Whether the index holds what the commit of HEAD does.
    fn nothing_staged(&self) -> bool;
    /// Whether, besides, no tracked file has changes.
    fn is_clean(&self) -> bool;
    /// Whether the same changes were kept under both names.
    fn same_changes(&self, kept: &str, other: &str) -> bool;
    /// Whether the tracked file is as in the index.
    fn is_unchanged(&self, path: &str) -> bool;
    /// Whether there is anything at this path.
    fn is_there(&self, path: &str) -> bool;
    /// The name under which git keeps the content of this file; none when there is no file.
    fn content_name(&self, path: &str) -> Option<String>;

    /// Moves the current branch to `sha`.
    fn move_branch(&self, sha: &str, mode: ResetMode) -> Result<(), String>;
    fn restore_index(&self, kept: &str) -> Result<(), String>;
    fn restore_changes(&self, kept: &str) -> Result<(), String>;
    /// Gives a file back as it was kept, or deletes it when it was not there.
    fn restore_file(&self, file: &FileSnap) -> Result<(), String>;
    fn go_to(&self, target: &Target) -> Result<(), NotSwitched>;
    fn restore_branch(&self, name: &str, sha: &str) -> Result<(), String>;
    /// Deletes the branch, whatever commits it holds.
    fn remove_branch(&self, name: &str) -> Result<(), String>;
    /// Makes the local branch `name` follow `upstream` again, even when this one is gone. Without
    /// effect when git refuses: the branch is there, which matters more.
    fn follow(&self, name: &str, upstream: &str);
}

/// What is at a path of this machine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Found {
    Nothing,
    EmptyFolder,
    /// Not empty, or that cannot be read.
    Folder,
    File,
}

impl Found {
    pub fn is_folder(self) -> bool {
        matches!(self, Found::EmptyFolder | Found::Folder)
    }
}

/// Why a clone gave nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum NotCloned {
    /// Another one is in progress: this one was not started.
    Busy,
    /// It was stopped by `Cloning::stop`.
    Stopped,
    /// The message of git.
    Failed(String),
}

/// Clones, one at a time.
pub trait Cloning: Send + Sync {
    /// The command that clones `url` into `dest`, for the command log.
    fn command(&self, url: &str, dest: &str) -> String;
    fn look(&self, path: &Path) -> Found;
    /// Clones, and returns when it is over. `progress` receives each progress line of git.
    fn run(&self, url: &str, dest: &Path, progress: &dyn Fn(String)) -> Result<(), NotCloned>;
    /// Stops the clone in progress, if there is one.
    fn stop(&self);
    /// Deletes a folder, whatever it holds.
    fn delete(&self, folder: &Path);
}
