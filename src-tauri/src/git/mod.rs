//! The operations on a repository.

#[path = "../domain/git/use_cases/audit_branches.rs"]
pub mod cleanup;
pub mod clone;
pub mod conflict;
#[cfg(test)]
mod frozen;
pub mod ops;
pub mod undo;
pub mod work;

pub use crate::secondary::git_cli::run::*;
