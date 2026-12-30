//! The secondary ports in memory, for the tests: a rule is tested without a database, a keyring or
//! a disk. Two crates build this folder, each for its own tests: `ramure`, and `ramure-domain`
//! (domain/lib.rs), where the use cases are.

// Each of the two uses what its tests need.
#![allow(dead_code)]

pub mod desktop;
pub mod files;
pub mod forge;
pub mod git;
pub mod hosts;
pub mod sessions;
pub mod shared;
