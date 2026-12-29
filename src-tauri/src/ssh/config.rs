//! The home folder of the user, where OpenSSH keeps its files, and the paths written from it.

use std::path::PathBuf;

pub fn home() -> Option<PathBuf> {
    std::env::home_dir()
}

/// Replaces a leading `~/` with the home folder.
pub fn expand(path: &str) -> PathBuf {
    let rest = path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\"));
    match (rest, home()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(path),
    }
}
