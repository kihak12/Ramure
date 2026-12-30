//! What changed: in the working tree, in the index, in a commit.

use serde::Serialize;

use super::operations::Operation;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    pub path: String,
    /// Old path, for a rename or a copy.
    pub old_path: Option<String>,
    /// `added`, `modified`, `deleted`, `renamed`, `copied`, `typechange`, `untracked` or `conflict`.
    pub kind: &'static str,
    /// Lines added and removed, for a file of a commit; absent in the status.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines: Option<Lines>,
    /// The versions a file in conflict is between, the ancestor and the two sides, as git names them:
    /// others when another commit stops on the same file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub versions: Option<String>,
}

/// Lines that a file of a commit adds and removes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lines {
    pub added: u32,
    pub removed: u32,
    /// A binary file: git counts no lines in it.
    pub binary: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// Current commit, absent as long as the repository has no commit.
    pub head: Option<String>,
    /// Current branch, absent if HEAD is detached.
    pub branch: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub staged: Vec<FileChange>,
    pub unstaged: Vec<FileChange>,
    /// The operation that a conflict stopped.
    pub operation: Option<Operation>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    pub text: String,
    pub truncated: bool,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitDetail {
    /// Whole message, subject included.
    pub message: String,
    /// Files changed relative to the first parent.
    pub files: Vec<FileChange>,
}
