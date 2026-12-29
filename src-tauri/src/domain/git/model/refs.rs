//! The references: branches, tags, stashes, remotes.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Branch {
    pub name: String,
    pub sha: String,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    /// The remote branch it tracks no longer exists.
    pub gone: bool,
    pub current: bool,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NamedRef {
    pub name: String,
    /// Commit it points to (for an annotated tag, the commit and not the tag object).
    pub sha: String,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stash {
    pub index: u32,
    pub sha: String,
    pub message: String,
    pub time: i64,
}

#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Refs {
    pub branches: Vec<Branch>,
    pub remotes: Vec<NamedRef>,
    pub tags: Vec<NamedRef>,
    pub stashes: Vec<Stash>,
    pub remote_names: Vec<String>,
}

/// Position of the local branch that bears the name of a remote branch, relative to it.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Relation {
    /// Name of the local branch; `None` if it does not exist yet.
    pub local: Option<String>,
    /// Commits of the local branch missing from the remote branch.
    pub ahead: u32,
    /// Commits of the remote branch missing from the local branch.
    pub behind: u32,
}

/// The last fetch of a repository, made in Ramure or not.
#[derive(Debug, PartialEq, Serialize)]
pub struct LastFetch {
    /// In milliseconds since the epoch.
    pub at: i64,
    pub ok: bool,
}

/// A branch, here or on a remote: both may have the same short name.
#[derive(Clone, Debug, PartialEq)]
pub enum BranchRef {
    /// `main`
    Local(String),
    /// `origin/main`
    Remote(String),
}

impl BranchRef {
    pub fn name(&self) -> &str {
        let (BranchRef::Local(name) | BranchRef::Remote(name)) = self;
        name
    }

    /// The name that git cannot mistake for another: `refs/heads/main`.
    pub fn full(&self) -> String {
        match self {
            BranchRef::Local(name) => format!("refs/heads/{name}"),
            BranchRef::Remote(name) => format!("refs/remotes/{name}"),
        }
    }
}

/// What can be asked of the branches, the tags and the stashes.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum RefOp {
    Switch { name: String },
    /// Switches to the local branch that tracks `name` (`origin/x`), creating it if needed.
    SwitchRemote { name: String },
    Detach { sha: String },
    BranchCreate { name: String, start: String, switch: bool },
    BranchRename { name: String, new_name: String },
    BranchDelete { name: String, force: bool },
    RemoteBranchDelete { name: String },
    TagCreate { name: String, sha: String, message: String },
    TagDelete { name: String },
    TagPush { name: String },
    TagDeleteRemote { name: String },
    StashPush { message: String },
    StashPop { index: u32 },
    StashApply { index: u32 },
    StashDrop { index: u32 },
}

/// Default remote: `origin` if it exists, otherwise the first one.
pub fn default_remote(remotes: &[String]) -> Option<&str> {
    remotes.iter().find(|r| *r == "origin").or_else(|| remotes.first()).map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_is_the_default_remote() {
        let remotes = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(default_remote(&remotes(&["fork", "origin"])), Some("origin"));
        assert_eq!(default_remote(&remotes(&["fork", "mirror"])), Some("fork"));
        assert_eq!(default_remote(&[]), None);
    }

    #[test]
    fn a_branch_here_is_not_the_one_of_the_remote() {
        assert_eq!(BranchRef::Local("origin/main".into()).full(), "refs/heads/origin/main");
        assert_eq!(BranchRef::Remote("origin/main".into()).full(), "refs/remotes/origin/main");
    }
}
