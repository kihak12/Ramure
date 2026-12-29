//! A terminal of this machine: what is said of it as it opens, and as it ends.

use serde::Serialize;

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    pub id: u32,
    /// The shell started, as it is shown: `bash`, `zsh`, `powershell`.
    pub shell: String,
    /// The starting folder.
    pub cwd: String,
    /// The log asked for could not be opened: why. The terminal opens all the same.
    pub journal_failed: Option<String>,
}

/// The end of a terminal: the payload of the event `local-closed`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Closed {
    pub id: u32,
    pub exit_status: Option<u32>,
    /// The signal that stopped the shell, if it did not end by itself.
    pub signal: Option<String>,
}
