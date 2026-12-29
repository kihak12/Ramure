//! What Ramure ran to answer: the command log of the interface (guidelines, 9.13).

use serde::Serialize;

/// A git command run by Ramure, as it appears in the command log.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandLog {
    pub command: String,
    pub ms: f64,
    pub ok: bool,
    /// The command only reads: the status bar does not name it, the command log lists it
    /// (guidelines, 9.13).
    pub read: bool,
}

/// Result of an operation that succeeded, with the commands it ran.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Done<T> {
    pub data: T,
    pub commands: Vec<CommandLog>,
}

/// Failure of an operation: the message of git, and the commands run until then.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Failed {
    pub message: String,
    pub commands: Vec<CommandLog>,
}

/// The answer to an operation. Both ways, it carries the commands it ran.
pub type Reply<T> = Result<Done<T>, Failed>;

/// Attaches the commands of an operation to its result.
pub fn reply<T>(result: Result<T, String>, commands: Vec<CommandLog>) -> Reply<T> {
    match result {
        Ok(data) => Ok(Done { data, commands }),
        Err(message) => Err(Failed { message, commands }),
    }
}
