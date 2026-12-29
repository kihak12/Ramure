//! The files in conflict: the versions that git keeps of them in the index, and how a conflict ends.

use std::fs;

use ramure_domain::git::model::conflict::{Side, Version};
use ramure_domain::git::ports::secondary::Conflicts;

use super::Repo;
use super::run::{ENGLISH, Opts, run};

impl Conflicts for Repo {
    fn in_conflict(&self, path: &str) -> Result<bool, String> {
        self.step(&["ls-files", "--unmerged", "--", path]).map(|out| !out.is_empty())
    }

    fn version(&self, path: &str, version: Version) -> Option<Vec<u8>> {
        let number = match version {
            Version::Ancestor => 1,
            Version::Ours => 2,
            Version::Theirs => 3,
        };
        run(&self.dir, &["show", &format!(":{number}:{path}")]).ok()
    }

    fn content(&self, path: &str) -> Option<Vec<u8>> {
        fs::read(self.dir.join(path)).ok()
    }

    fn is_link(&self, path: &str) -> bool {
        fs::symlink_metadata(self.dir.join(path)).is_ok_and(|meta| meta.file_type().is_symlink())
    }

    fn write(&self, path: &str, content: &str) -> Result<(), String> {
        fs::write(self.dir.join(path), content).map_err(|e| e.to_string())
    }

    fn take(&self, path: &str, side: Side) -> Result<bool, String> {
        let flag = match side {
            Side::Ours => "--ours",
            Side::Theirs => "--theirs",
        };
        let opts = Opts { envs: &ENGLISH, ..Opts::default() };
        match self.step_with(&["checkout", flag, "--", path], opts) {
            Ok(_) => Ok(true),
            Err(message) if message.contains("does not have") => Ok(false),
            Err(message) => Err(message),
        }
    }

    fn mark_resolved(&self, path: &str) -> Result<(), String> {
        self.step(&["add", "--", path]).map(drop)
    }

    fn delete(&self, path: &str) -> Result<(), String> {
        self.step(&["rm", "-q", "--", path]).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use crate::secondary::git_cli::scratch::{Scratch, changing, reading};
    use ramure_domain::git::model::operations::{HistoryOp, Operation};
    use ramure_domain::git::ports::primary::{ChangeRepository, ReadRepository};

    #[test]
    fn a_conflict_is_read_then_resolved_by_hand() {
        let repo = Scratch::new("conflict");
        let git = changing();
        let read = || reading().conflict(&repo.at(), "a.txt").map(|done| done.data);
        let write = |path: &str, content: &str| git.write_resolution(&repo.at(), path, content).map(|done| done.data);
        let base = repo.commit("a.txt", "one\ntwo\nthree\n", "base");
        repo.commit("a.txt", "one\nTWO\nthree\n", "mine");
        repo.git(&["switch", "-q", "-c", "other", &base]);
        repo.commit("a.txt", "one\ntwo, too\nthree\n", "theirs");
        repo.git(&["switch", "-q", "main"]);

        // Outside a conflict, nothing is read or written.
        assert!(read().is_err());
        assert!(write("a.txt", "x").is_err());

        let merge = HistoryOp::Merge { target: "other".into() };
        assert_eq!(git.change_history(&repo.at(), &merge).unwrap().data.stopped, Some(Operation::Merge));
        let file = read().unwrap();
        assert!(!file.binary);
        assert_eq!(file.base.as_deref(), Some("one\ntwo\nthree\n"));
        assert_eq!(file.ours.as_deref(), Some("one\nTWO\nthree\n"));
        assert_eq!(file.theirs.as_deref(), Some("one\ntwo, too\nthree\n"));
        let merged = file.merged.unwrap();
        assert!(merged.contains("<<<<<<< ") && merged.contains(">>>>>>> other"));

        assert!(write("../outside.txt", "x").is_err());
        let s = write("a.txt", "one\nTWO, too\nthree\n").unwrap();
        assert!(s.unstaged.is_empty() && s.staged.len() == 1);
        assert_eq!(git.resume(&repo.at(), "continue").unwrap().data.stopped, None);
        assert_eq!(repo.git(&["show", "HEAD:a.txt"]), "one\nTWO, too\nthree");
    }
}
