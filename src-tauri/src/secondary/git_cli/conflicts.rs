//! The files in conflict: the versions that git keeps of them in the index, and how a conflict ends.

use std::fs;

use ramure_domain::git::model::conflict::{Side, Version};
use ramure_domain::git::ports::secondary::Conflicts;

use super::Repo;
use super::run::{ENGLISH, Opts, run, utf8};

impl Conflicts for Repo {
    fn versions(&self, path: &str) -> Result<Option<String>, String> {
        self.step(&["ls-files", "--unmerged", "-z", "--", path]).map(|out| versions_of(&out, path))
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

/// The versions of `path` in the output of `git ls-files --unmerged -z`, named as `git status` names
/// them: the one a side does not have is made of zeros. Git reads a path as a pattern, and may say
/// other files with it: `[id].txt` is `i.txt` too.
fn versions_of(raw: &[u8], path: &str) -> Option<String> {
    let mut versions: [Option<String>; 3] = Default::default();
    // `mode object stage<tab>path`, with a stage of 1 for the ancestor, 2 and 3 for the sides.
    for entry in utf8(raw).split('\0') {
        let Some((head, _)) = entry.split_once('\t').filter(|(_, named)| *named == path) else { continue };
        let mut fields = head.split(' ').skip(1);
        let (object, stage) = (fields.next()?, fields.next()?.parse::<usize>().ok()?);
        *versions.get_mut(stage.checked_sub(1)?)? = Some(object.to_string());
    }
    let length = versions.iter().flatten().next()?.len();
    Some(versions.map(|version| version.unwrap_or_else(|| "0".repeat(length))).join(" "))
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
        let versions = || reading().conflict(&repo.at(), "a.txt").map(|done| done.data.versions).unwrap_or_default();
        let write = |path: &str, content: &str| git.write_resolution(&repo.at(), path, content, &versions()).map(|done| done.data);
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

    /// A rebase that stops on a file, then on the same file for the next commit once it is skipped.
    #[test]
    fn the_result_of_a_skipped_commit_is_refused() {
        // Git reads this path as a pattern too, which `i.txt` answers.
        let path = "[id].txt";
        let repo = Scratch::new("skipped");
        let git = changing();
        let conflict = || {
            let status = reading().status(&repo.at()).unwrap().data;
            let named = status.unstaged.iter().find(|f| f.path == path).unwrap().versions.clone().unwrap();
            let read = reading().conflict(&repo.at(), path).unwrap().data;
            // The status and the editor name the versions alike: one is compared with the other.
            assert_eq!(read.versions, named);
            read
        };
        let both = |text: &str, message: &str| {
            std::fs::write(repo.0.join("i.txt"), text).unwrap();
            repo.commit(path, text, message)
        };
        let base = both("1.00\n", "base");
        both("1.20\n", "main");
        repo.git(&["switch", "-q", "-c", "sale", &base]);
        both("0.80\n", "first");
        both("0.60\n", "second");
        git.change_history(&repo.at(), &HistoryOp::Rebase { onto: "main".into() }).unwrap();

        let first = conflict();
        assert_eq!(first.theirs.as_deref(), Some("0.80\n"));
        assert_eq!(git.resume(&repo.at(), "skip").unwrap().data.stopped, Some(Operation::Rebase));
        let second = conflict();
        assert_eq!(second.theirs.as_deref(), Some("0.60\n"));
        assert_ne!(second.versions, first.versions);

        // The choices made for the first commit are not written into the second.
        let write = |versions: &str| git.write_resolution(&repo.at(), path, "0.80\n", versions);
        assert!(write(&first.versions).unwrap_err().message.contains("has another conflict now. Nothing was written"));
        assert_eq!(conflict(), second);
        assert!(write(&second.versions).is_ok());
    }

    #[test]
    fn a_version_that_a_side_does_not_have_is_made_of_zeros() {
        let repo = Scratch::new("missing-version");
        let base = repo.commit("a.txt", "1\n", "base");
        repo.commit("a.txt", "2\n", "mine");
        repo.git(&["switch", "-q", "-c", "other", &base]);
        repo.git(&["rm", "-q", "a.txt"]);
        repo.git(&["commit", "-q", "-m", "gone"]);
        repo.git(&["switch", "-q", "main"]);
        changing().change_history(&repo.at(), &HistoryOp::Merge { target: "other".into() }).unwrap();
        let read = reading().conflict(&repo.at(), "a.txt").unwrap().data;
        assert!(read.versions.ends_with(&"0".repeat(40)));
        assert_eq!(reading().status(&repo.at()).unwrap().data.unstaged[0].versions, Some(read.versions));
    }
}
