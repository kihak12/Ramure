//! What Ramure drives (docs/architecture.md): each folder or file is an adapter, which knows the
//! domain and no other adapter.

pub mod ftp;
pub mod git_cli;
pub mod gitlab;
pub mod keyring;
pub mod local_fs;
pub mod log_files;
#[cfg(test)]
pub mod memory;
pub mod openssh;
pub mod pty;
pub mod russh;
#[cfg(all(test, unix))]
pub mod script;
pub mod sqlite;
pub mod system;
pub mod tls;
pub mod updater;
