//! What changes a repository: its operations are not in the three folders yet
//! (docs/architecture.md). They run git with what the adapter `git_cli` gives them, and each one
//! passes on the list of the commands it ran.

#[path = "../secondary/git_cli/branching.rs"]
pub mod branching;
pub mod cleanup;
#[path = "../secondary/git_cli/cloning.rs"]
pub mod clone;
#[path = "../secondary/git_cli/conflicts.rs"]
pub mod conflict;
#[cfg(test)]
mod frozen;
#[path = "../secondary/git_cli/operations.rs"]
pub mod operations;
pub mod ops;
pub mod undo;
#[path = "../secondary/git_cli/staging.rs"]
pub mod work;

pub use ramure_domain::git::model::changes::Status;
pub use ramure_domain::git::model::command_log::{CommandLog, Done, Failed, Reply, reply};
pub use ramure_domain::git::model::names::{check_name, check_sha, split_remote};
pub use ramure_domain::git::model::refs::{BranchRef, default_remote};

pub use crate::secondary::git_cli::history::apart;
pub use crate::secondary::git_cli::refs::{exists, remotes};
pub use crate::secondary::git_cli::run::{ENGLISH, Opts, command, exec, ms, quiet, report, run, step, step_with, text};
pub use crate::secondary::git_cli::working_tree::status;
pub use crate::secondary::git_cli::{git_dir, operation};

/// Runs a git operation off the interface thread and attaches its command log to it.
pub async fn blocking<T, F>(op: F) -> Reply<T>
where
    T: Send + 'static,
    F: FnOnce(&mut Vec<CommandLog>) -> Result<T, String> + Send + 'static,
{
    let joined = tauri::async_runtime::spawn_blocking(move || {
        let mut commands = Vec::new();
        let result = op(&mut commands);
        reply(result, commands)
    })
    .await;
    joined.unwrap_or_else(|e| Err(Failed { message: e.to_string(), commands: Vec::new() }))
}
