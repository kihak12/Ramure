//! What rewrites the history or undoes an action: these operations are not in the three folders yet
//! (docs/architecture.md). They run git with what the adapter `git_cli` gives them, and each one
//! passes on the list of the commands it ran.

#[path = "../secondary/git_cli/cleanup.rs"]
pub mod cleanup;
#[cfg(test)]
#[path = "../secondary/git_cli/frozen.rs"]
mod frozen;
#[path = "../secondary/git_cli/replaying.rs"]
pub mod ops;
#[path = "../secondary/git_cli/restoring.rs"]
pub mod undo;

pub use ramure_domain::git::model::command_log::{CommandLog, Done, Failed, Reply, reply};
pub use ramure_domain::git::model::names::{check_name, check_sha};

pub use crate::secondary::git_cli::run::{Opts, exec, quiet, report, run, step, step_with, text};
pub use crate::secondary::git_cli::{backup_ref, git_dir, operation};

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
