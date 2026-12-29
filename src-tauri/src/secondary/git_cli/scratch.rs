//! What the tests that run git share.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use ramure_domain::git::use_cases::read_repository::Reading;

use super::GitCli;
use super::run::{run, text};
use crate::secondary::system::System;

/// Reading a repository, with the git of this machine.
pub fn reading() -> Reading {
    Reading { git: Arc::new(GitCli), clock: Arc::new(System) }
}

/// Throwaway repository in the temporary folder, deleted at the end of the test.
pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new(label: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("ramure-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let scratch = Scratch(dir);
        scratch.git(&["init", "-q", "-b", "main"]);
        scratch.git(&["config", "user.name", "Test"]);
        scratch.git(&["config", "user.email", "test@example.org"]);
        scratch.git(&["config", "commit.gpgsign", "false"]);
        // Git for Windows turns it on by default: the files would come back with CRLF.
        scratch.git(&["config", "core.autocrlf", "false"]);
        scratch
    }
    /// Where it is, as the interface says it.
    pub fn at(&self) -> String {
        self.0.to_str().unwrap().to_string()
    }
    pub fn git(&self, args: &[&str]) -> String {
        text(&run(&self.0, args).unwrap())
    }
    pub fn write(&self, name: &str, content: &str) {
        fs::write(self.0.join(name), content).unwrap();
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
