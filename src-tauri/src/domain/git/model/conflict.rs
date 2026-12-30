//! A file in conflict, for the three-way editor.

use std::path::{Component, Path};

use serde::Serialize;

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictFile {
    /// Common ancestor; absent if both sides created the file.
    pub base: Option<String>,
    /// The “ours” version; absent if that side deleted the file.
    pub ours: Option<String>,
    /// The “theirs” version; absent if that side deleted the file.
    pub theirs: Option<String>,
    /// The file in the working tree, with the conflict markers of git.
    pub merged: Option<String>,
    /// True if a version is not UTF-8 text, or is too large.
    pub binary: bool,
    /// The versions read here, as the status names them: the ancestor, then the two sides.
    pub versions: String,
}

/// The side to keep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Ours,
    Theirs,
}

/// The versions that git keeps of a file in conflict.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Version {
    Ancestor,
    Ours,
    Theirs,
}

/// A file path in the repository: relative, never going up (`..`).
pub fn check_inside(path: &str) -> Result<(), String> {
    let plain = Path::new(path).components().all(|c| matches!(c, Component::Normal(_)));
    if path.is_empty() || !plain {
        return Err(format!("Invalid path: “{path}”. The path must stay inside the repository."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_must_stay_inside_the_repository() {
        assert!(check_inside("src/a.rs").is_ok());
        assert!(check_inside("../elsewhere").is_err());
        assert!(check_inside("/etc/passwd").is_err());
        assert!(check_inside("a/../../b").is_err());
        assert!(check_inside("").is_err());
    }
}
