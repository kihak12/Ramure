//! What the interface is told once hosts have been read, imported or exported.

use serde::Serialize;

use super::ssh_config::HostEntry;

/// Values the host form offers: the current user, the hosts of `~/.ssh/config`, the keys present.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Defaults {
    pub user: String,
    pub hosts: Vec<HostEntry>,
    pub key_files: Vec<String>,
}

/// What the import of `~/.ssh/config` did.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub added: usize,
    /// Already in the book, by their name.
    pub skipped: usize,
}

/// What the export to `~/.ssh/config` did.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exported {
    pub count: usize,
    /// The copy of the old file, if there was one.
    pub backup: Option<String>,
    /// The text written: undoing puts the old file back only if this one has not changed since.
    pub written: String,
}

/// What an import added.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Imported {
    pub added: usize,
    /// The passwords that the keyring refused to keep.
    pub passwords_refused: usize,
    /// The keys converted into `~/.ssh`, and those that could not be, whose hosts came without them.
    pub keys_converted: usize,
    pub keys_failed: Vec<String>,
}
