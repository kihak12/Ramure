//! What the use cases need from git. These ports speak of Git, not of its command line: which
//! command answers, and how its output reads, is for the adapter.

use std::collections::{HashMap, HashSet};

use crate::git::model::changes::{Diff, FileChange, Lines, Status};
use crate::git::model::command_log::CommandLog;
use crate::git::model::history::Commit;
use crate::git::model::refs::{Branch, BranchRef, LastFetch, Refs};

pub trait Git: Send + Sync {
    /// Opens the repository of `folder` for one operation. It is not checked: what is asked of it
    /// next says when there is none.
    fn open(&self, folder: &str) -> Box<dyn Repository>;
}

/// A repository, open for one operation and on one thread. It keeps the commands it runs for the
/// command log, but for the checks that would only clutter it.
pub trait Repository: History + WorkingTree + References {
    /// The commands run since it was opened, in their order.
    fn commands(&self) -> Vec<CommandLog>;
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
