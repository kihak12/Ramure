//! Rewriting the history: interactive rebase, and rewording a commit.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::operations::{Outcome, backup, guarded};
use super::{CommandLog, Opts, Reply, blocking, check_sha, git_dir, operation, step, step_with, text};

// --- Interactive rebase -------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanCommit {
    pub sha: String,
    pub subject: String,
    /// Whole message, to reword it without losing its description.
    pub message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RebasePlan {
    /// Commit to replay onto; absent if the range starts at the very first commit.
    pub base: Option<String>,
    /// Commits to replay, from the oldest to the most recent.
    pub commits: Vec<PlanCommit>,
    /// At least one commit of the range exists on a remote: a force push will be needed.
    pub pushed: bool,
}

/// Prepares an interactive rebase from `sha` (included) up to HEAD.
pub fn rebase_plan(journal: &mut Vec<CommandLog>, repo: &Path, sha: &str) -> Result<RebasePlan, String> {
    check_sha(sha)?;
    step(journal, repo, &["merge-base", "--is-ancestor", sha, "HEAD"])
        .map_err(|_| "This commit is not on the current branch. Switch to a branch that contains it.".to_string())?;
    let parents = text(&step(journal, repo, &["rev-list", "--parents", "-n", "1", sha])?);
    let base = parents.split_whitespace().nth(1).map(str::to_string);
    let range = match &base {
        Some(base) => format!("{base}..HEAD"),
        None => "HEAD".to_string(),
    };
    let raw = step(journal, repo, &["log", "--reverse", "--format=%H%x1f%P%x1f%B%x1e", &range])?;
    let mut commits = Vec::new();
    for record in String::from_utf8_lossy(&raw).split('\x1e') {
        let mut fields = record.trim_start_matches(['\n', '\r']).splitn(3, '\x1f');
        let (Some(sha), Some(parents), Some(message)) = (fields.next(), fields.next(), fields.next()) else { continue };
        if parents.split_whitespace().count() > 1 {
            return Err("The range contains a merge commit, which an interactive rebase would flatten. Choose a more recent commit.".into());
        }
        let message = message.trim();
        let subject = message.lines().next().unwrap_or("").to_string();
        commits.push(PlanCommit { sha: sha.into(), subject, message: message.into() });
    }
    let on_remote = step(journal, repo, &["for-each-ref", "--count=1", "--contains", sha, "refs/remotes"])?;
    Ok(RebasePlan { base, commits, pushed: !on_remote.is_empty() })
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(rename_all = "camelCase")]
pub struct TodoItem {
    /// `pick`, `reword`, `squash`, `fixup` or `drop`.
    pub action: String,
    pub sha: String,
    /// New message, for `reword`.
    pub message: Option<String>,
}

/// Path in single quotes for git's shell, with forward slashes on Windows too.
fn sh_quote(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Writes the list of actions and the reworded messages into `<.git>/ramure/`.
fn write_todo(dir: &Path, todo: &[TodoItem]) -> Result<PathBuf, String> {
    let io = |e: std::io::Error| format!("Could not prepare the rebase: {e}");
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir).map_err(io)?;

    let mut lines = String::new();
    let mut first = true;
    for (i, item) in todo.iter().enumerate() {
        check_sha(&item.sha)?;
        match item.action.as_str() {
            "drop" => continue,
            "pick" | "reword" => lines.push_str(&format!("pick {}\n", item.sha)),
            "squash" | "fixup" if first => {
                return Err("The first commit kept cannot be squashed or fixed up: there is no commit above it.".into());
            }
            "squash" | "fixup" => lines.push_str(&format!("{} {}\n", item.action, item.sha)),
            other => return Err(format!("Unknown rebase action: “{other}”.")),
        }
        first = false;
        if item.action == "reword" {
            let message = item.message.as_deref().map(str::trim).unwrap_or("");
            if message.is_empty() {
                return Err("A commit to reword has an empty message.".into());
            }
            let file = dir.join(format!("message-{i}.txt"));
            fs::write(&file, message).map_err(io)?;
            // The message is replaced right after the commit has been replayed.
            lines.push_str(&format!("exec git commit --amend -q -F {}\n", sh_quote(&file)));
        }
    }
    if first {
        return Err("Every commit would be dropped: use a reset instead.".into());
    }
    let file = dir.join("todo");
    fs::write(&file, lines).map_err(io)?;
    Ok(file)
}

/// Runs `git rebase -i` with a list of actions written by Ramure.
///
/// git asks the “sequence editor” to edit its list; `editor` is a command that replaces it with
/// ours. By default, it is Ramure itself, run again with `--sequence-editor` (see `main.rs`): no
/// outside tool is required, on any system.
pub fn rebase_interactive(
    journal: &mut Vec<CommandLog>,
    repo: &Path,
    base: Option<&str>,
    todo: &[TodoItem],
    editor: Option<&str>,
) -> Result<Outcome, String> {
    if let Some(base) = base {
        check_sha(base)?;
    }
    let dir = git_dir(repo).ok_or("The .git folder of this repository was not found.")?.join("ramure");
    let file = write_todo(&dir, todo)?;
    let editor = match editor {
        Some(editor) => format!("{editor} {}", sh_quote(&file)),
        None => {
            let exe = std::env::current_exe().map_err(|e| format!("The Ramure executable was not found: {e}"))?;
            format!("{} --sequence-editor {}", sh_quote(&exe), sh_quote(&file))
        }
    };
    backup(journal, repo)?;
    let mut args = vec!["rebase", "-i", "--no-autosquash"];
    args.push(base.unwrap_or("--root"));
    let envs = [("GIT_SEQUENCE_EDITOR", editor.as_str())];
    let result = step_with(journal, repo, &args, Opts { envs: &envs, ..Opts::default() });
    guarded(repo, result)
}

// --- Rewording a commit -------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reworded {
    /// The new SHA of the reworded commit.
    pub sha: String,
    /// The commits after it, replayed with new SHAs.
    pub replayed: usize,
    /// It was on a remote: a force push will be needed to update it.
    pub pushed: bool,
}

/// Gives the commit `sha` of the current branch a new message.
///
/// HEAD is amended with `--only`: what is staged stays staged. An older commit is reworded by
/// replaying the commits after it, after saving the branch in `refs/ramure/backup`. Refused while
/// an operation is stopped, for a commit that is not on the current branch, when a merge commit
/// lies on the way, and, for an older commit, when tracked files have uncommitted changes or HEAD
/// is detached. The interface says these before the click; they are checked here again.
/// `editor`: the sequence editor of the rebase (tests); Ramure itself by default.
pub fn reword(journal: &mut Vec<CommandLog>, repo: &Path, sha: &str, message: &str, editor: Option<&str>) -> Result<Reworded, String> {
    check_sha(sha)?;
    let message = message.trim();
    if message.is_empty() {
        return Err("Write a commit message.".into());
    }
    if let Some(op) = operation(repo) {
        return Err(format!("A {op} is in progress. Continue or abort it before rewording."));
    }
    let target = text(&step(journal, repo, &["rev-parse", "--verify", &format!("{sha}^{{commit}}")])?);
    step(journal, repo, &["merge-base", "--is-ancestor", &target, "HEAD"])
        .map_err(|_| "This commit is not on the current branch. Switch to a branch that contains it to reword it.".to_string())?;
    let head = text(&step(journal, repo, &["rev-parse", "HEAD"])?);
    let pushed = !step(journal, repo, &["for-each-ref", "--count=1", "--contains", &target, "refs/remotes"])?.is_empty();

    if target == head {
        // Only the message changes: neither the staged changes nor the tree. `--allow-empty` for a
        // commit that changes nothing; `--cleanup=whitespace` keeps the lines that start with "#".
        let args = ["commit", "--amend", "--only", "--allow-empty", "--cleanup=whitespace", "-F", "-"];
        step_with(journal, repo, &args, Opts { input: Some(message.as_bytes()), ..Opts::default() })?;
        let sha = text(&step(journal, repo, &["rev-parse", "HEAD"])?);
        return Ok(Reworded { sha, replayed: 0, pushed });
    }

    let parents = text(&step(journal, repo, &["rev-list", "--parents", "-n", "1", &target])?);
    if parents.split_whitespace().count() > 2 {
        return Err("This commit is a merge: only the last commit can be reworded when it is a merge.".into());
    }
    let range = format!("{target}..HEAD");
    if text(&step(journal, repo, &["rev-list", "--merges", "--count", &range])?) != "0" {
        return Err("A merge commit lies between this commit and HEAD: rewording would flatten it. Choose a more recent commit.".into());
    }
    if step(journal, repo, &["symbolic-ref", "--quiet", "HEAD"]).is_err() {
        return Err("HEAD is detached: there is no branch to save before replaying. Switch to a branch to reword an older commit.".into());
    }
    if !step(journal, repo, &["status", "--porcelain", "--untracked-files=no"])?.is_empty() {
        return Err("Uncommitted changes are in the way: replaying commits needs a clean working directory. Stash or commit them first.".into());
    }

    let base = parents.split_whitespace().nth(1).map(str::to_string);
    let mut todo = vec![TodoItem { action: "reword".into(), sha: target.clone(), message: Some(message.to_string()) }];
    let after = text(&step(journal, repo, &["rev-list", "--reverse", &range])?);
    todo.extend(after.lines().map(|sha| TodoItem { action: "pick".into(), sha: sha.to_string(), message: None }));
    let replayed = todo.len() - 1;
    let outcome = rebase_interactive(journal, repo, base.as_deref(), &todo, editor)?;
    if outcome.stopped.is_some() {
        return Err(format!(
            "The rewording stopped while replaying the commits: resolve the conflicts, then continue the rebase.\n{}",
            outcome.output
        ));
    }
    let sha = text(&step(journal, repo, &["rev-parse", &format!("HEAD~{replayed}")])?);
    Ok(Reworded { sha, replayed, pushed })
}

// --- Commands exposed to the interface ----------------------------------------------------

#[tauri::command]
pub async fn git_reword(repo: String, sha: String, message: String) -> Reply<Reworded> {
    blocking(move |j| reword(j, Path::new(&repo), &sha, &message, None)).await
}

#[tauri::command]
pub async fn git_rebase_plan(repo: String, sha: String) -> Reply<RebasePlan> {
    blocking(move |j| rebase_plan(j, Path::new(&repo), &sha)).await
}

#[tauri::command]
pub async fn git_rebase_interactive(repo: String, base: Option<String>, todo: Vec<TodoItem>) -> Reply<Outcome> {
    blocking(move |j| rebase_interactive(j, Path::new(&repo), base.as_deref(), &todo, None)).await
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::frozen;
    use crate::git::branching::RefOp;
    use crate::git::operations::HistoryOp;
    use crate::secondary::git_cli::scratch::Scratch;
    use crate::git::work::{commit, stage};

    /// Repository with three commits on `main`: a.txt = "1\n", then "1\n2\n", then "1\n2\n3\n".
    pub fn three_commits(label: &str) -> Scratch {
        let repo = Scratch::new(label);
        let mut j = Vec::new();
        for (content, message) in [("1\n", "one"), ("1\n2\n", "two"), ("1\n2\n3\n", "three")] {
            repo.write("a.txt", content);
            stage(&mut j, &repo.0, &["a.txt".into()]).unwrap();
            commit(&mut j, &repo.0, message, false).unwrap();
        }
        repo
    }

    #[test]
    fn rewording_head_leaves_the_staged_changes_staged() {
        let repo = three_commits("reword-head");
        let dir = repo.0.as_path();
        let mut j = Vec::new();
        let tree = repo.git(&["rev-parse", "HEAD^{tree}"]);
        repo.write("b.txt", "staged\n");
        stage(&mut j, dir, &["b.txt".into()]).unwrap();
        let done = reword(&mut j, dir, &repo.git(&["rev-parse", "HEAD"]), "Three, said better\n\n# kept, not a comment", None).unwrap();
        assert_eq!((done.replayed, done.pushed), (0, false));
        assert_eq!(done.sha, repo.git(&["rev-parse", "HEAD"]));
        assert_eq!(repo.git(&["log", "-1", "--format=%B"]), "Three, said better\n\n# kept, not a comment");
        assert_eq!(repo.git(&["rev-parse", "HEAD^{tree}"]), tree, "the staged file is not in the commit");
        assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "b.txt", "and it is still staged");
        assert!(reword(&mut j, dir, &done.sha, "  \n", None).is_err(), "an empty message is refused");
    }

    #[test]
    fn rewording_an_older_commit_replays_the_ones_after_it() {
        let repo = three_commits("reword-older");
        let dir = repo.0.as_path();
        let mut j = Vec::new();
        let first = repo.git(&["rev-parse", "HEAD~2"]);
        let done = reword(&mut j, dir, &repo.git(&["rev-parse", "HEAD~1"]), "TWO", Some("cp")).unwrap();
        assert_eq!(done.replayed, 1);
        assert_eq!(repo.git(&["log", "--format=%s"]), "three\nTWO\none");
        assert_eq!(done.sha, repo.git(&["rev-parse", "HEAD~1"]));
        assert_eq!(repo.git(&["rev-parse", "HEAD~2"]), first, "what comes before it does not move");
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "1\n2\n3\n");
        assert!(repo.git(&["for-each-ref", "refs/ramure/backup"]).contains("refs/ramure/backup/"));

        // The first commit of the repository too: it has no parent to replay onto.
        let root = reword(&mut j, dir, &first, "ONE", Some("cp")).unwrap();
        assert_eq!(root.replayed, 2);
        assert_eq!(repo.git(&["log", "--format=%s"]), "three\nTWO\nONE");
    }

    #[test]
    fn rewording_is_refused_when_history_cannot_be_replayed_safely() {
        let repo = three_commits("reword-refused");
        let dir = repo.0.as_path();
        let mut j = Vec::new();
        let older = repo.git(&["rev-parse", "HEAD~1"]);

        // Uncommitted changes to a tracked file: an older commit no, HEAD yes.
        repo.write("a.txt", "changed\n");
        let err = reword(&mut j, dir, &older, "TWO", Some("cp")).unwrap_err();
        assert!(err.contains("Uncommitted changes"), "{err}");
        assert!(reword(&mut j, dir, &repo.git(&["rev-parse", "HEAD"]), "THREE", None).is_ok());
        repo.git(&["checkout", "--", "a.txt"]);
        let older = repo.git(&["rev-parse", "HEAD~1"]);

        // A commit of another branch.
        repo.git(&["switch", "-q", "-c", "side", "HEAD~2"]);
        repo.write("s.txt", "s\n");
        stage(&mut j, dir, &["s.txt".into()]).unwrap();
        commit(&mut j, dir, "side", false).unwrap();
        let side = repo.git(&["rev-parse", "HEAD"]);
        repo.git(&["switch", "-q", "-"]);
        let err = reword(&mut j, dir, &side, "SIDE", Some("cp")).unwrap_err();
        assert!(err.contains("not on the current branch"), "{err}");

        // A merge on the way.
        repo.git(&["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
        let err = reword(&mut j, dir, &older, "TWO", Some("cp")).unwrap_err();
        assert!(err.contains("merge commit lies between"), "{err}");
        // The merge itself, at HEAD, can be reworded, and stays a merge.
        assert!(reword(&mut j, dir, &repo.git(&["rev-parse", "HEAD"]), "Merge the side branch", None).is_ok());
        assert_eq!(repo.git(&["rev-list", "--parents", "-n", "1", "HEAD"]).split_whitespace().count(), 3);
    }

    #[test]
    fn interactive_rebase_rewrites_history() {
        let repo = three_commits("interactive");
        let dir = repo.0.as_path();
        let mut j = Vec::new();
        repo.write("c.txt", "c\n");
        stage(&mut j, dir, &["c.txt".into()]).unwrap();
        commit(&mut j, dir, "four", false).unwrap();

        let second = repo.git(&["rev-parse", "HEAD~2"]);
        let plan = rebase_plan(&mut j, dir, &second).unwrap();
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
        let outcome = rebase_interactive(&mut j, dir, plan.base.as_deref(), &todo, Some("cp")).unwrap();
        assert_eq!(outcome.stopped, None, "{}", outcome.output);
        assert_eq!(repo.git(&["log", "--format=%s"]), "two\nFOUR\none");
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "1\n2\n3\n");

        // Safeguards.
        let plan = rebase_plan(&mut j, dir, &repo.git(&["rev-parse", "HEAD~2"])).unwrap();
        assert!(plan.base.is_none(), "the range starts at the first commit");
        let squash_first = [TodoItem { action: "squash".into(), sha: plan.commits[0].sha.clone(), message: None }];
        assert!(rebase_interactive(&mut j, dir, None, &squash_first, Some("cp")).is_err());
        let drop_all = [TodoItem { action: "drop".into(), sha: plan.commits[0].sha.clone(), message: None }];
        assert!(rebase_interactive(&mut j, dir, None, &drop_all, Some("cp")).is_err());
    }

    #[test]
    fn the_json_of_what_is_answered_is_frozen() {
        let some = |text: &str| Some(text.to_string());
        frozen::sent("git", "Outcome", &[Outcome { output: "CONFLICT".into(), stopped: Some("merge") }, Outcome { output: "Already up to date.".into(), stopped: None }]);
        let planned = || PlanCommit { sha: "1de100d".into(), subject: "Add a page".into(), message: "Add a page\n\nWith its style.".into() };
        frozen::sent("git", "PlanCommit", &[planned()]);
        frozen::sent("git", "RebasePlan", &[
            RebasePlan { base: some("8918368"), commits: vec![planned()], pushed: true },
            RebasePlan { base: None, commits: vec![], pushed: false },
        ]);
        frozen::sent("git", "Reworded", &[Reworded { sha: "1de100d".into(), replayed: 2, pushed: true }]);
    }

    #[test]
    fn the_json_of_what_is_asked_is_frozen() {
        let (name, sha) = (|| "topic".to_string(), || "1de100d".to_string());
        frozen::received("git", "RefOp", &[
            RefOp::Switch { name: name() },
            RefOp::SwitchRemote { name: "origin/topic".into() },
            RefOp::Detach { sha: sha() },
            RefOp::BranchCreate { name: name(), start: "main".into(), switch: true },
            RefOp::BranchRename { name: name(), new_name: "feature".into() },
            RefOp::BranchDelete { name: name(), force: true },
            RefOp::RemoteBranchDelete { name: "origin/topic".into() },
            RefOp::TagCreate { name: "v1".into(), sha: sha(), message: "First".into() },
            RefOp::TagDelete { name: "v1".into() },
            RefOp::TagPush { name: "v1".into() },
            RefOp::TagDeleteRemote { name: "v1".into() },
            RefOp::StashPush { message: "wip".into() },
            RefOp::StashPop { index: 0 },
            RefOp::StashApply { index: 1 },
            RefOp::StashDrop { index: 2 },
        ]);
        frozen::received("git", "HistoryOp", &[
            HistoryOp::Merge { target: name() },
            HistoryOp::Rebase { onto: "main".into() },
            HistoryOp::CherryPick { sha: sha(), mainline: true },
            HistoryOp::Revert { sha: sha(), mainline: false },
            HistoryOp::Reset { sha: sha(), mode: "soft".into() },
        ]);
        frozen::received("git", "TodoItem", &[
            TodoItem { action: "reword".into(), sha: sha(), message: Some("Add a page".into()) },
            TodoItem { action: "pick".into(), sha: sha(), message: None },
        ]);
    }
}
