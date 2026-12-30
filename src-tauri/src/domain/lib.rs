//! The domain of Ramure: its rules, which know neither Tauri, nor git, nor the network, nor the
//! disk (docs/architecture.md).

pub mod desktop;
pub mod files;
pub mod forge;
pub mod git;
pub mod hosts;
pub mod sessions;
pub mod shared;

// The ports in memory are adapters: they are in `secondary`, and the tests of the use cases build
// them here too. There, this crate has its name.
#[cfg(test)]
extern crate self as ramure_domain;
#[cfg(test)]
#[path = "../secondary/memory/mod.rs"]
mod memory;
