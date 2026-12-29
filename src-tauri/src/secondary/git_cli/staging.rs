//! Working tree and index: staging, commit, synchronization.

use std::collections::HashSet;
use std::path::Path;

use ramure_domain::git::model::patch;

use super::branching::push_remote;
use super::operations::{Outcome, guarded};
use super::{CommandLog, ENGLISH, Opts, Reply, Status, blocking, status, step, step_with};

fn with_paths<'a>(args: &[&'a str], paths: &'a [String]) -> Vec<&'a str> {
    let mut all = args.to_vec();
    all.push("--");
    all.extend(paths.iter().map(String::as_str));
    all
}

pub fn stage(journal: &mut Vec<CommandLog>, repo: &Path, paths: &[String]) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    step(journal, repo, &with_paths(&["add", "-A"], paths)).map(drop)
}

pub fn unstage(journal: &mut Vec<CommandLog>, repo: &Path, paths: &[String]) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    // `git reset` also works in a repository without commits, unlike `git restore --staged`.
    step(journal, repo, &with_paths(&["reset", "-q"], paths)).map(drop)
}

/// Discards the unstaged changes: restores the tracked files, deletes the new ones.
pub fn discard(
    journal: &mut Vec<CommandLog>,
    repo: &Path,
    tracked: &[String],
    untracked: &[String],
) -> Result<(), String> {
    if !tracked.is_empty() {
        step(journal, repo, &with_paths(&["restore", "--worktree"], tracked))?;
    }
    if !untracked.is_empty() {
        step(journal, repo, &with_paths(&["clean", "-f", "-q"], untracked))?;
    }
    Ok(())
}

/// Stages (`staged = false`) or unstages (`staged = true`) the lines chosen in the diff of a
/// file. `lines`: indices in `diff.split('\n')`.
pub fn apply_lines(
    journal: &mut Vec<CommandLog>,
    repo: &Path,
    diff: &str,
    lines: &[usize],
    staged: bool,
) -> Result<(), String> {
    let selected: HashSet<usize> = lines.iter().copied().collect();
    let patch = patch::partial_patch(diff, &selected, staged)?;
    let mut args = vec!["apply", "--cached", "--whitespace=nowarn"];
    if staged {
        args.push("--reverse");
    }
    args.push("-");
    step_with(journal, repo, &args, Opts { input: Some(patch.as_bytes()), ..Opts::default() }).map(drop)
}

/// Creates a commit, or replaces the last one if `amend` is true.
pub fn commit(journal: &mut Vec<CommandLog>, repo: &Path, message: &str, amend: bool) -> Result<(), String> {
    let message = message.trim();
    if message.is_empty() {
        return Err("The commit message is empty. Write one, then commit again.".into());
    }
    let mut args = vec!["commit", "--cleanup=strip"];
    if amend {
        args.push("--amend");
    }
    // The message goes through the standard input: no length limit and no escaping.
    args.extend(["-F", "-"]);
    step_with(journal, repo, &args, Opts { input: Some(message.as_bytes()), ..Opts::default() }).map(drop)
}

/// `fetch`, `pull`, `push` or `push-force`. `pull_mode`: `ff-only` (the default), `rebase` or `merge`.
pub fn sync(
    journal: &mut Vec<CommandLog>,
    repo: &Path,
    action: &str,
    pull_mode: Option<&str>,
) -> Result<Outcome, String> {
    let plain = Opts::default();
    let result = match action {
        "fetch" => step_with(journal, repo, &["fetch", "--all", "--prune"], plain),
        "pull" => {
            let flag = match pull_mode.unwrap_or("ff-only") {
                "ff-only" => "--ff-only",
                "rebase" => "--rebase",
                "merge" => "--no-rebase",
                other => return Err(format!("Unknown pull mode: “{other}”. Use ff-only, rebase or merge.")),
            };
            step_with(journal, repo, &["pull", flag], plain)
        }
        "push" | "push-force" => {
            let current = status(journal, repo)?;
            if current.branch.is_none() {
                return Err("HEAD is detached: there is no branch to push. Switch to a branch first.".into());
            }
            // `--force-with-lease` refuses to overwrite remote work that has not been fetched yet.
            let force: &[&str] = if action == "push-force" { &["--force-with-lease"] } else { &[] };
            let mut args = vec!["push"];
            args.extend(force);
            let remote;
            if current.upstream.is_none() {
                // First publication of the branch: it is linked to its remote counterpart.
                remote = push_remote(journal, repo)?;
                args.extend(["-u", &remote, "HEAD"]);
            }
            // In English: the interface reads “(non-fast-forward)” in a refused push, the branch
            // and its remote counterpart having diverged after a rebase or an amend, to offer a
            // force push (src/lib/git/repo.svelte.ts, REJECTED).
            step_with(journal, repo, &args, Opts { envs: &ENGLISH, ..plain })
        }
        other => return Err(format!("Unknown action: “{other}”.")),
    };
    // A pull in rebase or merge mode can stop on a conflict.
    guarded(repo, result)
}

// --- Commands exposed to the interface ----------------------------------------------------

/// The commands that change the index return the new status: a single round trip.
#[tauri::command]
pub async fn git_stage(repo: String, paths: Vec<String>) -> Reply<Status> {
    blocking(move |j| {
        let repo = Path::new(&repo);
        stage(j, repo, &paths)?;
        status(j, repo)
    })
    .await
}

#[tauri::command]
pub async fn git_unstage(repo: String, paths: Vec<String>) -> Reply<Status> {
    blocking(move |j| {
        let repo = Path::new(&repo);
        unstage(j, repo, &paths)?;
        status(j, repo)
    })
    .await
}

#[tauri::command]
pub async fn git_discard(repo: String, tracked: Vec<String>, untracked: Vec<String>) -> Reply<Status> {
    blocking(move |j| {
        let repo = Path::new(&repo);
        discard(j, repo, &tracked, &untracked)?;
        status(j, repo)
    })
    .await
}

#[tauri::command]
pub async fn git_apply_lines(repo: String, diff: String, lines: Vec<usize>, staged: bool) -> Reply<Status> {
    blocking(move |j| {
        let repo = Path::new(&repo);
        apply_lines(j, repo, &diff, &lines, staged)?;
        status(j, repo)
    })
    .await
}

#[tauri::command]
pub async fn git_commit(repo: String, message: String, amend: bool) -> Reply<()> {
    blocking(move |j| commit(j, Path::new(&repo), &message, amend)).await
}

#[tauri::command]
pub async fn git_sync(repo: String, action: String, pull_mode: Option<String>) -> Reply<Outcome> {
    blocking(move |j| sync(j, Path::new(&repo), &action, pull_mode.as_deref())).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secondary::git_cli::scratch::{Scratch, reading};
    use ramure_domain::git::ports::primary::ReadRepository;
    use std::fs;

    #[test]
    fn stage_commit_and_inspect() {
        let repo = Scratch::new("commit");
        let dir = repo.0.as_path();
        let mut j = Vec::new();

        // Repository without commits: staging then unstaging must work.
        repo.write("a.txt", "one\n");
        repo.write("b c.txt", "two\n");
        let s = status(&mut j, dir).unwrap();
        assert_eq!(s.unstaged.len(), 2);
        assert!(s.unstaged.iter().all(|f| f.kind == "untracked"));
        let untracked = reading().file_diff(&repo.at(), "b c.txt", None, false, true).unwrap().data;
        assert!(untracked.text.contains("+two"));

        stage(&mut j, dir, &["a.txt".into(), "b c.txt".into()]).unwrap();
        unstage(&mut j, dir, &["b c.txt".into()]).unwrap();
        let s = status(&mut j, dir).unwrap();
        assert_eq!(s.staged.len(), 1);
        assert_eq!(s.staged[0].kind, "added");
        assert_eq!(s.unstaged.len(), 1);

        assert!(commit(&mut j, dir, "   ", false).is_err());
        commit(&mut j, dir, "first commit\n\nbody of the message", false).unwrap();
        let first = repo.git(&["rev-parse", "HEAD"]);
        let detail = reading().commit_detail(&repo.at(), &first, None).unwrap().data;
        assert_eq!(detail.message, "first commit\n\nbody of the message");
        assert_eq!(detail.files.len(), 1);
        assert_eq!(detail.files[0].kind, "added");

        // Change, rename and second commit.
        repo.write("a.txt", "one\nmore\n");
        let d = reading().file_diff(&repo.at(), "a.txt", None, false, false).unwrap().data;
        assert!(d.text.contains("+more") && !d.truncated);
        stage(&mut j, dir, &["a.txt".into(), "b c.txt".into()]).unwrap();
        let d = reading().file_diff(&repo.at(), "a.txt", None, true, false).unwrap().data;
        assert!(d.text.contains("+more"));
        commit(&mut j, dir, "second", false).unwrap();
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
        discard(&mut j, dir, &["a.txt".into()], &["new.txt".into()]).unwrap();
        let s = status(&mut j, dir).unwrap();
        assert!(s.staged.is_empty() && s.unstaged.is_empty());
        assert_eq!(fs::read_to_string(dir.join("a.txt")).unwrap(), "one\nmore\n");
        assert!(j.iter().all(|c| c.ok || c.command.starts_with("git commit")));
    }

    #[test]
    fn push_pull_and_fetch_between_clones() {
        let origin = Scratch::new("origin");
        origin.git(&["config", "receive.denyCurrentBranch", "ignore"]);
        origin.write("a.txt", "one\n");
        origin.git(&["add", "-A"]);
        origin.git(&["commit", "-q", "-m", "init"]);

        let clone = Scratch::new("clone");
        let dir = clone.0.as_path();
        clone.git(&["remote", "add", "origin", origin.0.to_str().unwrap()]);
        clone.git(&["pull", "-q", "origin", "main"]);
        let mut j = Vec::new();

        // Branch without an upstream: the first push publishes it and links it.
        clone.git(&["checkout", "-q", "-b", "topic"]);
        clone.write("b.txt", "two\n");
        stage(&mut j, dir, &["b.txt".into()]).unwrap();
        commit(&mut j, dir, "add b", false).unwrap();
        assert!(status(&mut j, dir).unwrap().upstream.is_none());
        sync(&mut j, dir, "push", None).unwrap();
        let s = status(&mut j, dir).unwrap();
        assert_eq!(s.upstream.as_deref(), Some("origin/topic"));
        assert_eq!((s.ahead, s.behind), (0, 0));
        assert_eq!(origin.git(&["log", "-1", "--format=%s", "topic"]), "add b");

        // A commit arrives on the remote side: fetch reports it, pull brings it in.
        origin.git(&["checkout", "-q", "topic"]);
        origin.write("c.txt", "three\n");
        origin.git(&["add", "-A"]);
        origin.git(&["commit", "-q", "-m", "remote"]);
        sync(&mut j, dir, "fetch", None).unwrap();
        assert_eq!(status(&mut j, dir).unwrap().behind, 1);
        sync(&mut j, dir, "pull", None).unwrap();
        assert_eq!(status(&mut j, dir).unwrap().behind, 0);
        assert!(dir.join("c.txt").exists());

        assert!(sync(&mut j, dir, "rebase", None).is_err());

        // Amend then force push: the plain push is refused, the forced one goes through.
        assert_eq!(reading().last_message(&clone.at()).unwrap().data, "remote");
        clone.write("c.txt", "three, fixed\n");
        stage(&mut j, dir, &["c.txt".into()]).unwrap();
        commit(&mut j, dir, "remote, fixed", true).unwrap();
        let refused = sync(&mut j, dir, "push", None).unwrap_err();
        assert!(refused.contains("(non-fast-forward)"), "{refused}");
        sync(&mut j, dir, "push-force", None).unwrap();
        assert_eq!(origin.git(&["log", "-1", "--format=%s", "topic"]), "remote, fixed");
    }

    #[test]
    fn single_lines_are_staged_and_unstaged() {
        let repo = Scratch::new("lines");
        let dir = repo.0.as_path();
        let mut j = Vec::new();
        repo.write("f.txt", "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\n");
        stage(&mut j, dir, &["f.txt".into()]).unwrap();
        commit(&mut j, dir, "init", false).unwrap();

        // Two changes far apart: “b” replaced, “k” deleted.
        repo.write("f.txt", "a\nB\nc\nd\ne\nf\ng\nh\ni\nj\nl\n");
        let diff = reading().file_diff(&repo.at(), "f.txt", None, false, false).unwrap().data.text;
        let index_of = |needle: &str| diff.split('\n').position(|l| l == needle).unwrap();

        // Only the deletion of “k” is staged.
        apply_lines(&mut j, dir, &diff, &[index_of("-k")], false).unwrap();
        assert_eq!(repo.git(&["show", ":f.txt"]), "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nl");
        let s = status(&mut j, dir).unwrap();
        assert_eq!((s.staged.len(), s.unstaged.len()), (1, 1));

        // Then the replacement of “b”, and the deletion of “k” is unstaged.
        let diff = reading().file_diff(&repo.at(), "f.txt", None, false, false).unwrap().data.text;
        let at = |needle: &str| diff.split('\n').position(|l| l == needle).unwrap();
        apply_lines(&mut j, dir, &diff, &[at("-b"), at("+B")], false).unwrap();
        let cached = reading().file_diff(&repo.at(), "f.txt", None, true, false).unwrap().data.text;
        let at = |needle: &str| cached.split('\n').position(|l| l == needle).unwrap();
        apply_lines(&mut j, dir, &cached, &[at("-k")], true).unwrap();
        assert_eq!(repo.git(&["show", ":f.txt"]), "a\nB\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl");

        assert!(apply_lines(&mut j, dir, &cached, &[], true).is_err());
    }

    /// Staging only half of a replaced line: the index keeps the old line and the new one, or
    /// loses the line without its replacement. That is what the interface warns about.
    #[test]
    fn staging_half_of_a_replaced_line_keeps_or_drops_it() {
        let repo = Scratch::new("half");
        let dir = repo.0.as_path();
        let mut j = Vec::new();
        repo.write("f.txt", "a\nb\nc\n");
        stage(&mut j, dir, &["f.txt".into()]).unwrap();
        commit(&mut j, dir, "init", false).unwrap();
        repo.write("f.txt", "a\nB\nc\n");

        // Only the addition: the old line stays beside the new one.
        let diff = reading().file_diff(&repo.at(), "f.txt", None, false, false).unwrap().data.text;
        let at = |needle: &str| diff.split('\n').position(|l| l == needle).unwrap();
        apply_lines(&mut j, dir, &diff, &[at("+B")], false).unwrap();
        assert_eq!(repo.git(&["show", ":f.txt"]), "a\nb\nB\nc");

        // Only the deletion: the line disappears from the index, without its replacement.
        repo.git(&["reset", "-q"]);
        apply_lines(&mut j, dir, &diff, &[at("-b")], false).unwrap();
        assert_eq!(repo.git(&["show", ":f.txt"]), "a\nc");
    }
}
