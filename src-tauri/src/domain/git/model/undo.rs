//! The last actions of a repository, to undo and redo them (guidelines, 9.28). The interface keeps
//! them; each one holds what it needs to go back and forth: the commits a branch moved between, a
//! snapshot of the files.

use serde::{Deserialize, Serialize};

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
    /// A commit holding the changes of the index and of the files, when asked for and there are
    /// some.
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
