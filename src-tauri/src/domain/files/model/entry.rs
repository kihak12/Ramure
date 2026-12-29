//! What a place says of its files.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

/// What a row of a pane shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Dir,
    File,
    Link,
    Other,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    pub kind: Kind,
    /// A folder, or a link that leads to one: it opens like a folder.
    pub dir: bool,
    pub size: u64,
    /// Seconds since the epoch; none when the system does not say.
    pub modified: Option<i64>,
    /// Permission bits (`0o755`); none on Windows.
    pub mode: Option<u32>,
    /// A name that starts with a dot, or a file Windows hides.
    pub hidden: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    /// The folder, as the system names it once resolved.
    pub path: String,
    /// The folder above it; none at the root.
    pub parent: Option<String>,
    pub entries: Vec<Entry>,
}

/// What a file is, for a transfer: its kind, its size, its permissions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Meta {
    pub kind: Kind,
    pub size: u64,
    pub mode: Option<u32>,
    /// Seconds since 1970, when the system gives it.
    pub modified: Option<i64>,
}

impl Meta {
    pub fn is_dir(&self) -> bool {
        self.kind == Kind::Dir
    }
}

/// What tells that a file has changed: its size, and when it was last written. It is written
/// "size:seconds".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub size: u64,
    /// Seconds since 1970; 0 when the system does not say.
    pub modified: i64,
}

impl fmt::Display for Stamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.size, self.modified)
    }
}

/// A name already in a folder, with what the dialog that asks shows of it (guidelines, 9.24).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Existing {
    pub name: String,
    pub dir: bool,
    pub size: u64,
    /// Seconds since 1970, when the system gives it.
    pub modified: Option<i64>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Moved {
    /// How many items were moved.
    pub moved: usize,
    /// The names that were left where they are, because the folder already has one.
    pub taken: Vec<String>,
}

/// Seconds since the epoch, before or after it.
pub fn seconds(time: SystemTime) -> Option<i64> {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_secs()).ok(),
        Err(before) => i64::try_from(before.duration().as_secs()).ok().map(|s| -s),
    }
}
