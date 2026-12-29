//! What the tests that run git share.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use ramure_domain::git::use_cases::change_repository::Changing;
use ramure_domain::git::use_cases::clone_repository::Creating;
use ramure_domain::git::use_cases::read_repository::Reading;
use ramure_domain::git::use_cases::rewrite_history::Rewriting;
use ramure_domain::git::use_cases::undo_actions::Undoing;

use super::GitCli;
use super::cloning::Clones;
use super::run::{run, text};
use crate::secondary::system::System;

/// The git of this machine. The program of the tests is not Ramure: a rebase takes its list from `cp`.
fn git() -> Arc<GitCli> {
    Arc::new(GitCli { sequence_editor: Some("cp") })
}

/// Reading a repository, with the git of this machine.
pub fn reading() -> Reading {
    Reading { git: git(), clock: Arc::new(System) }
}

/// Changing a repository, with the git of this machine.
pub fn changing() -> Changing {
    Changing { git: git(), clock: Arc::new(System) }
}

/// Making a repository, with the git of this machine.
pub fn creating() -> Creating {
    Creating { cloning: Arc::new(Clones::default()), git: git(), clock: Arc::new(System) }
}

/// Rewriting the history of a repository, with the git of this machine.
pub fn rewriting() -> Rewriting {
    Rewriting { git: git(), clock: Arc::new(System) }
}

/// Undoing and redoing, with the git of this machine.
pub fn undoing() -> Undoing {
    Undoing { git: git() }
}

pub fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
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
    /// Writes a file and commits it. Returns the commit.
    pub fn commit(&self, name: &str, content: &str, message: &str) -> String {
        self.write(name, content);
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
        self.git(&["rev-parse", "HEAD"])
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Repository with three commits on `main`: a.txt = "1\n", then "1\n2\n", then "1\n2\n3\n".
pub fn three_commits(label: &str) -> Scratch {
    let repo = Scratch::new(label);
    for (content, message) in [("1\n", "one"), ("1\n2\n", "two"), ("1\n2\n3\n", "three")] {
        repo.commit("a.txt", content, message);
    }
    repo
}
