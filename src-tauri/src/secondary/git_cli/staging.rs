//! The index and the files, up to the commit.

use ramure_domain::git::ports::secondary::Staging;

use super::Repo;

fn with_paths<'a>(args: &[&'a str], paths: &'a [String]) -> Vec<&'a str> {
    let mut all = args.to_vec();
    all.push("--");
    all.extend(paths.iter().map(String::as_str));
    all
}

impl Staging for Repo {
    fn stage(&self, paths: &[String]) -> Result<(), String> {
        self.step(&with_paths(&["add", "-A"], paths)).map(drop)
    }

    fn unstage(&self, paths: &[String]) -> Result<(), String> {
        // `git reset` also works in a repository without commits, unlike `git restore --staged`.
        self.step(&with_paths(&["reset", "-q"], paths)).map(drop)
    }

    fn restore(&self, paths: &[String]) -> Result<(), String> {
        self.step(&with_paths(&["restore", "--worktree"], paths)).map(drop)
    }

    fn delete_untracked(&self, paths: &[String]) -> Result<(), String> {
        self.step(&with_paths(&["clean", "-f", "-q"], paths)).map(drop)
    }

    fn patch_index(&self, patch: &str, reverse: bool) -> Result<(), String> {
        let mut args = vec!["apply", "--cached", "--whitespace=nowarn"];
        if reverse {
            args.push("--reverse");
        }
        args.push("-");
        self.feed(&args, patch).map(drop)
    }

    fn commit(&self, message: &str, amend: bool) -> Result<(), String> {
        let mut args = vec!["commit", "--cleanup=strip"];
        if amend {
            args.push("--amend");
        }
        args.extend(["-F", "-"]);
        self.feed(&args, message).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use crate::secondary::git_cli::scratch::{Scratch, changing, reading, strings, undoing};
    use ramure_domain::git::model::undo::Step;
    use ramure_domain::git::ports::primary::{ChangeRepository, ReadRepository, UndoActions};
    use std::fs;

    #[test]
    fn stage_commit_and_inspect() {
        let repo = Scratch::new("commit");
        let git = changing();
        let status = || reading().status(&repo.at()).unwrap().data;

        // Repository without commits: staging then unstaging must work.
        repo.write("a.txt", "one\n");
        repo.write("b c.txt", "two\n");
        let s = status();
        assert_eq!(s.unstaged.len(), 2);
        assert!(s.unstaged.iter().all(|f| f.kind == "untracked"));
        let untracked = reading().file_diff(&repo.at(), "b c.txt", None, false, true).unwrap().data;
        assert!(untracked.text.contains("+two"));

        git.stage(&repo.at(), &strings(&["a.txt", "b c.txt"])).unwrap();
        git.unstage(&repo.at(), &strings(&["b c.txt"])).unwrap();
        let s = status();
        assert_eq!(s.staged.len(), 1);
        assert_eq!(s.staged[0].kind, "added");
        assert_eq!(s.unstaged.len(), 1);

        assert!(git.commit(&repo.at(), "   ", false).is_err());
        git.commit(&repo.at(), "first commit\n\nbody of the message", false).unwrap();
        let first = repo.git(&["rev-parse", "HEAD"]);
        let detail = reading().commit_detail(&repo.at(), &first, None).unwrap().data;
        assert_eq!(detail.message, "first commit\n\nbody of the message");
        assert_eq!(detail.files.len(), 1);
        assert_eq!(detail.files[0].kind, "added");

        // Change, rename and second commit.
        repo.write("a.txt", "one\nmore\n");
        let d = reading().file_diff(&repo.at(), "a.txt", None, false, false).unwrap().data;
        assert!(d.text.contains("+more") && !d.truncated);
        git.stage(&repo.at(), &strings(&["a.txt", "b c.txt"])).unwrap();
        let d = reading().file_diff(&repo.at(), "a.txt", None, true, false).unwrap().data;
        assert!(d.text.contains("+more"));
        git.commit(&repo.at(), "second", false).unwrap();
        let second = repo.git(&["rev-parse", "HEAD"]);
        let detail = reading().commit_detail(&repo.at(), &second, Some(&first)).unwrap().data;
        assert_eq!(detail.files.len(), 2);
        let d = reading().commit_diff(&repo.at(), &second, Some(&first), "a.txt", None).unwrap().data;
        assert!(d.text.contains("+more"));
        let d = reading().commit_diff(&repo.at(), &first, None, "a.txt", None).unwrap().data;
        assert!(d.text.contains("+one"));

        // Discard: the tracked file gets its content back, the new one disappears.
        repo.write("a.txt", "broken\n");
        repo.write("new.txt", "x\n");
        git.discard(&repo.at(), &strings(&["a.txt"]), &strings(&["new.txt"])).unwrap();
        let s = status();
        assert!(s.staged.is_empty() && s.unstaged.is_empty());
        assert_eq!(fs::read_to_string(repo.0.join("a.txt")).unwrap(), "one\nmore\n");
    }

    /// Some git commands need a commit under HEAD: nothing of what leads to the first one does.
    #[test]
    fn a_repository_without_commits_goes_up_to_its_first_one() {
        let repo = Scratch::new("first");
        let git = changing();
        let rows = || {
            let log = reading().history(&repo.at(), None).unwrap();
            log.commits.iter().map(|c| (c.wip, c.subject.clone(), c.parents.len())).collect::<Vec<_>>()
        };
        let changes = || vec![(true, String::new(), 0)];
        assert!(rows().is_empty());
        repo.write("a.txt", "one\n");
        repo.write("b.txt", "two\n");
        assert_eq!(rows(), changes());

        // Staged, then changed again: the discard gives back what is staged, as after a commit.
        git.stage(&repo.at(), &strings(&["a.txt"])).unwrap();
        let staged = reading().file_diff(&repo.at(), "a.txt", None, true, false).unwrap().data;
        assert!(staged.text.contains("+one"));
        repo.write("a.txt", "one\nmore\n");
        let (tracked, untracked) = (strings(&["a.txt"]), strings(&["b.txt"]));
        let kept = undoing().keep_files(&repo.at(), &tracked, &untracked).unwrap().data;
        let s = git.discard(&repo.at(), &tracked, &untracked).unwrap().data;
        assert_eq!((s.staged.len(), s.unstaged.len(), s.head), (1, 0, None));
        assert_eq!(fs::read_to_string(repo.0.join("a.txt")).unwrap(), "one\n");
        let discard = Step::Discard { files: kept };
        assert_eq!(undoing().undo(&repo.at(), &discard).unwrap().data.refused, None);
        assert_eq!(fs::read_to_string(repo.0.join("b.txt")).unwrap(), "two\n");
        assert_eq!(undoing().redo(&repo.at(), &discard).unwrap().data.refused, None);
        assert_eq!(rows(), changes());

        git.commit(&repo.at(), "first", false).unwrap();
        assert_eq!(rows(), [(false, "first".to_string(), 0)]);
        // A new branch without commits: its changes are above the commits of the others, on none.
        repo.git(&["switch", "-q", "--orphan", "pages"]);
        repo.write("index.html", "page\n");
        assert_eq!(rows(), [changes(), vec![(false, "first".to_string(), 0)]].concat());
    }

    #[test]
    fn single_lines_are_staged_and_unstaged() {
        let repo = Scratch::new("lines");
        let git = changing();
        let status = || reading().status(&repo.at()).unwrap().data;
        repo.write("f.txt", "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\n");
        git.stage(&repo.at(), &strings(&["f.txt"])).unwrap();
        git.commit(&repo.at(), "init", false).unwrap();

        // Two changes far apart: “b” replaced, “k” deleted.
        repo.write("f.txt", "a\nB\nc\nd\ne\nf\ng\nh\ni\nj\nl\n");
        let diff = reading().file_diff(&repo.at(), "f.txt", None, false, false).unwrap().data.text;
        let index_of = |needle: &str| diff.split('\n').position(|l| l == needle).unwrap();

        // Only the deletion of “k” is staged.
        git.apply_lines(&repo.at(), &diff, &[index_of("-k")], false).unwrap();
        assert_eq!(repo.git(&["show", ":f.txt"]), "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nl");
        let s = status();
        assert_eq!((s.staged.len(), s.unstaged.len()), (1, 1));

        // Then the replacement of “b”, and the deletion of “k” is unstaged.
        let diff = reading().file_diff(&repo.at(), "f.txt", None, false, false).unwrap().data.text;
        let at = |needle: &str| diff.split('\n').position(|l| l == needle).unwrap();
        git.apply_lines(&repo.at(), &diff, &[at("-b"), at("+B")], false).unwrap();
        let cached = reading().file_diff(&repo.at(), "f.txt", None, true, false).unwrap().data.text;
        let at = |needle: &str| cached.split('\n').position(|l| l == needle).unwrap();
        git.apply_lines(&repo.at(), &cached, &[at("-k")], true).unwrap();
        assert_eq!(repo.git(&["show", ":f.txt"]), "a\nB\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl");

        assert!(git.apply_lines(&repo.at(), &cached, &[], true).is_err());
    }

    /// Staging only half of a replaced line: the index keeps the old line and the new one, or
    /// loses the line without its replacement. That is what the interface warns about.
    #[test]
    fn staging_half_of_a_replaced_line_keeps_or_drops_it() {
        let repo = Scratch::new("half");
        let git = changing();
        repo.write("f.txt", "a\nb\nc\n");
        git.stage(&repo.at(), &strings(&["f.txt"])).unwrap();
        git.commit(&repo.at(), "init", false).unwrap();
        repo.write("f.txt", "a\nB\nc\n");

        // Only the addition: the old line stays beside the new one.
        let diff = reading().file_diff(&repo.at(), "f.txt", None, false, false).unwrap().data.text;
        let at = |needle: &str| diff.split('\n').position(|l| l == needle).unwrap();
        git.apply_lines(&repo.at(), &diff, &[at("+B")], false).unwrap();
        assert_eq!(repo.git(&["show", ":f.txt"]), "a\nb\nB\nc");

        // Only the deletion: the line disappears from the index, without its replacement.
        repo.git(&["reset", "-q"]);
        git.apply_lines(&repo.at(), &diff, &[at("-b")], false).unwrap();
        assert_eq!(repo.git(&["show", ":f.txt"]), "a\nc");
    }
}
