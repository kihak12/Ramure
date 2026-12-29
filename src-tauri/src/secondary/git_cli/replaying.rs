//! Rewriting the commits of the current branch: the last one is amended, the others are replayed by an
//! interactive rebase whose list is written here.

use std::fs;
use std::path::{Path, PathBuf};

use ramure_domain::git::model::rewriting::Replay;
use ramure_domain::git::ports::secondary::{Replaying, Written};

use super::run::{Opts, report, text};
use super::{Repo, git_dir};

impl Replaying for Repo {
    fn commit_named(&self, sha: &str) -> Result<String, String> {
        self.step(&["rev-parse", "--verify", &format!("{sha}^{{commit}}")]).map(|out| text(&out))
    }

    fn before_head(&self, steps: usize) -> Result<String, String> {
        let commit = if steps == 0 { "HEAD".to_string() } else { format!("HEAD~{steps}") };
        self.step(&["rev-parse", &commit]).map(|out| text(&out))
    }

    fn is_on_current_branch(&self, sha: &str) -> bool {
        self.step(&["merge-base", "--is-ancestor", sha, "HEAD"]).is_ok()
    }

    fn is_on_a_remote(&self, sha: &str) -> Result<bool, String> {
        self.step(&["for-each-ref", "--count=1", "--contains", sha, "refs/remotes"]).map(|out| !out.is_empty())
    }

    fn parents(&self, sha: &str) -> Result<Vec<String>, String> {
        let out = text(&self.step(&["rev-list", "--parents", "-n", "1", sha])?);
        Ok(out.split_whitespace().skip(1).map(str::to_string).collect())
    }

    fn written_after(&self, sha: Option<&str>) -> Result<Vec<Written>, String> {
        let range = sha.map_or("HEAD".into(), after);
        let raw = self.step(&["log", "--reverse", "--format=%H%x1f%P%x1f%B%x1e", &range])?;
        Ok(parse_written(&String::from_utf8_lossy(&raw)))
    }

    fn commits_after(&self, sha: &str) -> Result<Vec<String>, String> {
        let out = text(&self.step(&["rev-list", "--reverse", &after(sha)])?);
        Ok(out.lines().map(str::to_string).collect())
    }

    fn has_merge_after(&self, sha: &str) -> Result<bool, String> {
        self.step(&["rev-list", "--merges", "--count", &after(sha)]).map(|out| text(&out) != "0")
    }

    fn is_detached(&self) -> bool {
        self.step(&["symbolic-ref", "--quiet", "HEAD"]).is_err()
    }

    fn has_changes(&self) -> Result<bool, String> {
        self.step(&["status", "--porcelain", "--untracked-files=no"]).map(|out| !out.is_empty())
    }

    /// `--only`: neither the staged changes nor the tree. `--allow-empty`: for a commit that changes
    /// nothing. `--cleanup=whitespace` keeps the lines that start with "#".
    fn reword_last(&self, message: &str) -> Result<(), String> {
        self.feed(&["commit", "--amend", "--only", "--allow-empty", "--cleanup=whitespace", "-F", "-"], message).map(drop)
    }

    /// git asks the “sequence editor” to edit its list: ours replaces it. By default, the editor is
    /// Ramure itself, run again with `--sequence-editor` (see `main.rs`): no outside tool is
    /// required, on any system.
    fn replay(&self, onto: Option<&str>, commits: &[(String, Replay)]) -> Result<String, String> {
        let dir = git_dir(&self.dir).ok_or("The .git folder of this repository was not found.")?.join("ramure");
        let list = write_list(&dir, commits).map_err(|e| format!("Could not prepare the rebase: {e}"))?;
        let editor = match &self.sequence_editor {
            Some(editor) => format!("{editor} {}", sh_quote(&list)),
            None => {
                let exe = std::env::current_exe().map_err(|e| format!("The Ramure executable was not found: {e}"))?;
                format!("{} --sequence-editor {}", sh_quote(&exe), sh_quote(&list))
            }
        };
        let envs = [("GIT_SEQUENCE_EDITOR", editor.as_str())];
        let args = ["rebase", "-i", "--no-autosquash", onto.unwrap_or("--root")];
        self.step_with(&args, Opts { envs: &envs, ..Opts::default() }).map(|out| report(&out))
    }
}

/// The commits of HEAD that come after `sha`.
fn after(sha: &str) -> String {
    format!("{sha}..HEAD")
}

fn parse_written(raw: &str) -> Vec<Written> {
    let read = |record: &str| {
        let mut fields = record.trim_start_matches(['\n', '\r']).splitn(3, '\x1f');
        let (sha, parents, message) = (fields.next()?, fields.next()?, fields.next()?);
        Some(Written { sha: sha.into(), message: message.into(), is_merge: parents.split_whitespace().count() > 1 })
    };
    raw.split('\x1e').filter_map(read).collect()
}

/// Path in single quotes for git's shell, with forward slashes on Windows too.
fn sh_quote(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Writes the list of a rebase, and the new messages, in `dir`: `<.git>/ramure/`. git drops the
/// commits that are not in the list.
fn write_list(dir: &Path, commits: &[(String, Replay)]) -> std::io::Result<PathBuf> {
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir)?;
    let mut lines = String::new();
    for (i, (sha, replay)) in commits.iter().enumerate() {
        let command = match replay {
            Replay::Pick | Replay::Reword(_) => "pick",
            Replay::Squash => "squash",
            Replay::Fixup => "fixup",
        };
        lines.push_str(&format!("{command} {sha}\n"));
        if let Replay::Reword(message) = replay {
            let file = dir.join(format!("message-{i}.txt"));
            fs::write(&file, message)?;
            // The message is replaced right after the commit has been replayed.
            lines.push_str(&format!("exec git commit --amend -q -F {}\n", sh_quote(&file)));
        }
    }
    let file = dir.join("todo");
    fs::write(&file, lines)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use ramure_domain::git::model::rewriting::TodoItem;
    use ramure_domain::git::ports::primary::RewriteHistory;

    use super::*;
    use crate::secondary::git_cli::scratch::{rewriting, three_commits};

    #[test]
    fn the_list_of_a_rebase_is_in_the_words_of_git() {
        let dir = std::env::temp_dir().join(format!("ramure-list-{}", uuid::Uuid::new_v4()));
        let replays = [Replay::Pick, Replay::Reword("Said better".into()), Replay::Squash, Replay::Fixup];
        let commits: Vec<(String, Replay)> = replays.into_iter().enumerate().map(|(i, replay)| (format!("abcd{i}"), replay)).collect();
        let list = write_list(&dir, &commits).unwrap();
        let message = dir.join("message-1.txt");
        let expected = format!("pick abcd0\npick abcd1\nexec git commit --amend -q -F {}\nsquash abcd2\nfixup abcd3\n", sh_quote(&message));
        assert_eq!(fs::read_to_string(list).unwrap(), expected);
        assert_eq!(fs::read_to_string(message).unwrap(), "Said better");
        // The next list starts afresh.
        write_list(&dir, &commits[..1]).unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_path_is_one_word_for_the_shell_of_git() {
        assert_eq!(sh_quote(Path::new("/home/ada/it's here/todo")), r"'/home/ada/it'\''s here/todo'");
    }

    #[test]
    fn rewording_head_leaves_the_staged_changes_staged() {
        let repo = three_commits("reword-head");
        let at = repo.at();
        let tree = repo.git(&["rev-parse", "HEAD^{tree}"]);
        repo.write("b.txt", "staged\n");
        repo.git(&["add", "b.txt"]);
        let done = rewriting().reword(&at, &repo.git(&["rev-parse", "HEAD"]), "Three, said better\n\n# kept, not a comment").unwrap().data;
        assert_eq!((done.replayed, done.pushed), (0, false));
        assert_eq!(done.sha, repo.git(&["rev-parse", "HEAD"]));
        assert_eq!(repo.git(&["log", "-1", "--format=%B"]), "Three, said better\n\n# kept, not a comment");
        assert_eq!(repo.git(&["rev-parse", "HEAD^{tree}"]), tree, "the staged file is not in the commit");
        assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "b.txt", "and it is still staged");
        assert!(rewriting().reword(&at, &done.sha, "  \n").is_err(), "an empty message is refused");
    }

    #[test]
    fn rewording_an_older_commit_replays_the_ones_after_it() {
        let repo = three_commits("reword-older");
        let at = repo.at();
        let first = repo.git(&["rev-parse", "HEAD~2"]);
        let done = rewriting().reword(&at, &repo.git(&["rev-parse", "HEAD~1"]), "TWO").unwrap().data;
        assert_eq!(done.replayed, 1);
        assert_eq!(repo.git(&["log", "--format=%s"]), "three\nTWO\none");
        assert_eq!(done.sha, repo.git(&["rev-parse", "HEAD~1"]));
        assert_eq!(repo.git(&["rev-parse", "HEAD~2"]), first, "what comes before it does not move");
        assert_eq!(std::fs::read_to_string(repo.0.join("a.txt")).unwrap(), "1\n2\n3\n");
        assert!(repo.git(&["for-each-ref", "refs/ramure/backup"]).contains("refs/ramure/backup/"));

        // The first commit of the repository too: it has no parent to replay onto.
        let root = rewriting().reword(&at, &first, "ONE").unwrap().data;
        assert_eq!(root.replayed, 2);
        assert_eq!(repo.git(&["log", "--format=%s"]), "three\nTWO\nONE");
    }

    #[test]
    fn rewording_is_refused_when_history_cannot_be_replayed_safely() {
        let repo = three_commits("reword-refused");
        let at = repo.at();
        let older = repo.git(&["rev-parse", "HEAD~1"]);

        // Uncommitted changes to a tracked file: an older commit no, HEAD yes.
        repo.write("a.txt", "changed\n");
        let err = rewriting().reword(&at, &older, "TWO").unwrap_err().message;
        assert!(err.contains("Uncommitted changes"), "{err}");
        assert!(rewriting().reword(&at, &repo.git(&["rev-parse", "HEAD"]), "THREE").is_ok());
        repo.git(&["checkout", "--", "a.txt"]);
        let older = repo.git(&["rev-parse", "HEAD~1"]);

        // A commit of another branch.
        repo.git(&["switch", "-q", "-c", "side", "HEAD~2"]);
        repo.commit("s.txt", "s\n", "side");
        let side = repo.git(&["rev-parse", "HEAD"]);
        repo.git(&["switch", "-q", "-"]);
        let err = rewriting().reword(&at, &side, "SIDE").unwrap_err().message;
        assert!(err.contains("not on the current branch"), "{err}");

        // A merge on the way.
        repo.git(&["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
        let err = rewriting().reword(&at, &older, "TWO").unwrap_err().message;
        assert!(err.contains("merge commit lies between"), "{err}");
        // The merge itself, at HEAD, can be reworded, and stays a merge.
        assert!(rewriting().reword(&at, &repo.git(&["rev-parse", "HEAD"]), "Merge the side branch").is_ok());
        assert_eq!(repo.git(&["rev-list", "--parents", "-n", "1", "HEAD"]).split_whitespace().count(), 3);
    }

    #[test]
    fn interactive_rebase_rewrites_history() {
        let repo = three_commits("interactive");
        let at = repo.at();
        repo.commit("c.txt", "c\n", "four");

        let second = repo.git(&["rev-parse", "HEAD~2"]);
        let plan = rewriting().rebase_plan(&at, &second).unwrap().data;
        let subjects: Vec<_> = plan.commits.iter().map(|c| c.subject.as_str()).collect();
        assert_eq!(subjects, vec!["two", "three", "four"]);
        assert!(plan.base.is_some() && !plan.pushed);

        // “four” goes first and gets a new message, “three” is melded into “two”.
        let item = |action: &str, n: usize, message: Option<&str>| TodoItem {
            action: action.into(),
            sha: plan.commits[n].sha.clone(),
            message: message.map(str::to_string),
        };
        let todo = [item("reword", 2, Some("FOUR")), item("pick", 0, None), item("fixup", 1, None)];
        let outcome = rewriting().rebase(&at, plan.base.as_deref(), &todo).unwrap().data;
        assert_eq!(outcome.stopped, None, "{}", outcome.output);
        assert_eq!(repo.git(&["log", "--format=%s"]), "two\nFOUR\none");
        assert_eq!(std::fs::read_to_string(repo.0.join("a.txt")).unwrap(), "1\n2\n3\n");

        // Safeguards.
        let plan = rewriting().rebase_plan(&at, &repo.git(&["rev-parse", "HEAD~2"])).unwrap().data;
        assert!(plan.base.is_none(), "the range starts at the first commit");
        let squash_first = [TodoItem { action: "squash".into(), sha: plan.commits[0].sha.clone(), message: None }];
        assert!(rewriting().rebase(&at, None, &squash_first).is_err());
        let drop_all = [TodoItem { action: "drop".into(), sha: plan.commits[0].sha.clone(), message: None }];
        assert!(rewriting().rebase(&at, None, &drop_all).is_err());
    }
}
