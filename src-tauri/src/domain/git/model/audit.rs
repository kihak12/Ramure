//! The local branches as main sees them: what a clean-up may delete (guidelines, 9.30).

use std::path::{Component, Path};

use serde::Serialize;

use super::undo::DeletedBranch;

/// The branches read against main.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Audit {
    /// Main as a local branch, when it exists: `main`.
    pub base: Option<String>,
    /// Main on the remote, when it exists: `origin/main`.
    pub remote_base: Option<String>,
    pub branches: Vec<Audited>,
}

/// A local branch, as main sees it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Audited {
    pub name: String,
    pub sha: String,
    /// The remote branch it tracks, even gone: what an undo links it to again.
    pub upstream: Option<String>,
    /// Its remote branch no longer exists.
    pub gone: bool,
    /// The remote branch that stays when it is deleted: its upstream when not gone, or else a
    /// branch of the same name on the default remote.
    pub remote_branch: Option<String>,
    /// All its commits are in main.
    pub merged: bool,
    /// Its commits are not in main, but merging it would change nothing, as after a squash merge.
    pub content: bool,
    /// Its tip is that of main, and it has not moved since it was created: no commit of its own
    /// yet. A branch merged by a fast-forward has the same tip, but it moved.
    pub fresh: bool,
    /// How many of its commits no other branch, remote branch or tag holds, and the subject of
    /// the last; read only for a branch whose changes are not in main.
    pub lost: u32,
    pub last_lost: Option<String>,
    /// Another worktree where it is checked out, as seen from this one: git cannot delete it.
    pub worktree: Option<String>,
}

/// What a clean-up did.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cleaned {
    pub deleted: Vec<DeletedBranch>,
    pub kept: Vec<Kept>,
}

/// A branch that the clean-up left in place, and why.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    pub name: String,
    pub why: String,
}

/// `path` as seen from `from`: `../shop-hotfix`; the whole path when they share no folder, or
/// when it is more than two folders up.
pub fn relative(from: &Path, path: &Path) -> String {
    let a: Vec<Component> = from.components().collect();
    let b: Vec<Component> = path.components().collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let shares_a_folder = a[..common].iter().any(|c| matches!(c, Component::Normal(_)));
    let up = a.len() - common;
    if !shares_a_folder || up > 2 {
        return path.display().to_string();
    }
    let mut parts: Vec<String> = vec!["..".into(); up];
    parts.extend(b[common..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    if parts.is_empty() { ".".into() } else { parts.join("/") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_shown_from_the_repository() {
        assert_eq!(relative(Path::new("/home/a/shop"), Path::new("/home/a/shop-hotfix")), "../shop-hotfix");
        assert_eq!(relative(Path::new("/home/a/shop"), Path::new("/home/a/shop/.wt/x")), ".wt/x");
        assert_eq!(relative(Path::new("/home/a/shop"), Path::new("/tmp/x")), "/tmp/x");
    }
}
