//! What Ramure does with a repository. Only `compose` names these: the others use the primary ports.

mod audit_branches;
mod change_refs;
pub mod change_repository;
mod clean_up;
pub mod clone_repository;
mod operations;
pub mod read_repository;
mod resolve_conflicts;
pub mod rewrite_history;
pub mod undo_actions;

use super::model::command_log::{Reply, reply};
use super::ports::secondary::{Git, Repository};

/// Opens the repository of `folder` for one operation, and attaches the commands this ran.
fn on_repository<T>(git: &dyn Git, folder: &str, ask: impl FnOnce(&dyn Repository) -> Result<T, String>) -> Reply<T> {
    let repo = git.open(folder);
    let result = ask(&*repo);
    reply(result, repo.commands())
}
