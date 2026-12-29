//! Working tree and index: status, diff, staging, commit, synchronization.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use ramure_domain::git::model::patch;
use serde::Serialize;

use super::ops::{ENGLISH, Outcome, default_remote, guarded, operation};
use super::{CommandLog, Done, Failed, Opts, blocking, step, step_capped, step_with, text};

/// Beyond this, the diff is cut: the interface would not show more anyway.
const MAX_DIFF_BYTES: usize = 1_000_000;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    pub path: String,
    /// Old path, for a rename or a copy.
    pub old_path: Option<String>,
    /// `added`, `modified`, `deleted`, `renamed`, `copied`, `typechange`, `untracked` or `conflict`.
    pub kind: &'static str,
    /// Lines added and removed, for a file of a commit; absent in the status.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines: Option<Lines>,
}

/// Lines that a file of a commit adds and removes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lines {
    pub added: u32,
    pub removed: u32,
    /// A binary file: git counts no lines in it.
    pub binary: bool,
}

/// Beyond this number of files, the lines of a commit are not counted: the list stays quick.
const MAX_COUNTED_FILES: usize = 2000;

#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// Current commit, absent as long as the repository has no commit.
    pub head: Option<String>,
    /// Current branch, absent if HEAD is detached.
    pub branch: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub staged: Vec<FileChange>,
    pub unstaged: Vec<FileChange>,
    /// Operation that stopped: `merge`, `rebase`, `cherry-pick` or `revert`.
    pub operation: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    pub text: String,
    pub truncated: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitDetail {
    /// Whole message, subject included.
    pub message: String,
    /// Files changed relative to the first parent.
    pub files: Vec<FileChange>,
}

fn kind_of(code: u8) -> &'static str {
    match code {
        b'A' => "added",
        b'D' => "deleted",
        b'R' => "renamed",
        b'C' => "copied",
        b'T' => "typechange",
        _ => "modified",
    }
}

fn utf8(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Splits `field field … path`: `fields` fields separated by spaces, then the path, which may
/// itself contain spaces.
fn split_entry(entry: &[u8], fields: usize) -> Option<(Vec<&[u8]>, &[u8])> {
    let mut parts = entry.splitn(fields + 1, |b| *b == b' ');
    let head: Vec<&[u8]> = parts.by_ref().take(fields).collect();
    let path = parts.next()?;
    (head.len() == fields).then_some((head, path))
}

/// Parses the output of `git status --porcelain=v2 --branch -z`.
fn parse_status(raw: &[u8]) -> Status {
    let mut status = Status::default();
    let mut entries = raw.split(|b| *b == 0);
    while let Some(entry) = entries.next() {
        match entry.first() {
            Some(b'#') => {
                let line = utf8(entry);
                if let Some(oid) = line.strip_prefix("# branch.oid ") {
                    status.head = (oid != "(initial)").then(|| oid.to_string());
                } else if let Some(head) = line.strip_prefix("# branch.head ") {
                    status.branch = (head != "(detached)").then(|| head.to_string());
                } else if let Some(upstream) = line.strip_prefix("# branch.upstream ") {
                    status.upstream = Some(upstream.to_string());
                } else if let Some(ab) = line.strip_prefix("# branch.ab ") {
                    let mut counts = ab.split(' ').map(|n| n[1..].parse().unwrap_or(0));
                    status.ahead = counts.next().unwrap_or(0);
                    status.behind = counts.next().unwrap_or(0);
                }
            }
            Some(b'1') | Some(b'2') => {
                let renamed = entry[0] == b'2';
                let Some((head, path)) = split_entry(entry, if renamed { 9 } else { 8 }) else { continue };
                // For a rename, the old path takes the next entry.
                let old_path = if renamed { entries.next().map(utf8) } else { None };
                let xy = head[1];
                if xy.len() != 2 {
                    continue;
                }
                let path = utf8(path);
                if xy[0] != b'.' {
                    let moved = matches!(xy[0], b'R' | b'C');
                    status.staged.push(FileChange {
                        path: path.clone(),
                        old_path: if moved { old_path.clone() } else { None },
                        kind: kind_of(xy[0]),
                        lines: None,
                    });
                }
                if xy[1] != b'.' {
                    let moved = matches!(xy[1], b'R' | b'C');
                    status.unstaged.push(FileChange {
                        path,
                        old_path: if moved { old_path } else { None },
                        kind: kind_of(xy[1]),
                        lines: None,
                    });
                }
            }
            Some(b'u') => {
                if let Some((_, path)) = split_entry(entry, 10) {
                    status.unstaged.push(FileChange { path: utf8(path), old_path: None, kind: "conflict", lines: None });
                }
            }
            Some(b'?') => {
                if let Some(path) = entry.get(2..) {
                    status.unstaged.push(FileChange { path: utf8(path), old_path: None, kind: "untracked", lines: None });
                }
            }
            _ => {}
        }
    }
    status
}

/// Parses the output of `git diff --name-status -z`: `M\0path\0` or `R100\0old\0new\0`.
fn parse_name_status(raw: &[u8]) -> Vec<FileChange> {
    let mut files = Vec::new();
    let mut entries = raw.split(|b| *b == 0).filter(|e| !e.is_empty());
    while let Some(code) = entries.next() {
        let code = code[0];
        let Some(first) = entries.next() else { break };
        if matches!(code, b'R' | b'C') {
            let Some(new) = entries.next() else { break };
            files.push(FileChange { path: utf8(new), old_path: Some(utf8(first)), kind: kind_of(code), lines: None });
        } else {
            files.push(FileChange { path: utf8(first), old_path: None, kind: kind_of(code), lines: None });
        }
    }
    files
}

/// Reads `git diff --numstat -z`: the lines added and removed, by path (the new path of a
/// rename). A binary file gives `-` for both.
fn parse_numstat(raw: &[u8]) -> HashMap<String, Lines> {
    let mut counts = HashMap::new();
    let mut entries = raw.split(|b| *b == 0);
    while let Some(entry) = entries.next() {
        if entry.is_empty() {
            continue;
        }
        let mut parts = entry.splitn(3, |b| *b == b'\t');
        let (Some(added), Some(removed), Some(path)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        // A rename: the path is empty, the old and the new paths follow.
        let path = if path.is_empty() {
            let _old = entries.next();
            let Some(new) = entries.next() else { break };
            new
        } else {
            path
        };
        let number = |field: &[u8]| std::str::from_utf8(field).ok().and_then(|f| f.parse::<u32>().ok());
        let lines = match (number(added), number(removed)) {
            (Some(added), Some(removed)) => Lines { added, removed, binary: false },
            _ => Lines { added: 0, removed: 0, binary: true },
        };
        counts.insert(utf8(path), lines);
    }
    counts
}

/// A commit hash holds only hexadecimal digits: nothing that could pass for an option of git.
pub fn check_sha(sha: &str) -> Result<(), String> {
    if (4..=64).contains(&sha.len()) && sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(format!("Invalid commit SHA: “{sha}”. A SHA holds 4 to 64 hexadecimal digits."))
    }
}

fn with_paths<'a>(args: &[&'a str], paths: &'a [String]) -> Vec<&'a str> {
    let mut all = args.to_vec();
    all.push("--");
    all.extend(paths.iter().map(String::as_str));
    all
}

/// Runs a git command that writes a diff, and reads it up to `MAX_DIFF_BYTES`: git is stopped
/// beyond.
pub fn diff_of(journal: &mut Vec<CommandLog>, repo: &Path, args: &[&str], opts: Opts) -> Result<Diff, String> {
    let (raw, truncated) = step_capped(journal, repo, args, opts, MAX_DIFF_BYTES)?;
    Ok(Diff { text: utf8(&raw), truncated })
}

pub fn status(journal: &mut Vec<CommandLog>, repo: &Path) -> Result<Status, String> {
    let raw = step(
        journal,
        repo,
        &["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all"],
    )?;
    let mut status = parse_status(&raw);
    status.operation = operation(repo);
    Ok(status)
}

/// Diff of a file of the working tree (`staged = false`) or of the index (`staged = true`).
pub fn diff_file(
    journal: &mut Vec<CommandLog>,
    repo: &Path,
    file: &str,
    old_path: Option<&str>,
    staged: bool,
    untracked: bool,
) -> Result<Diff, String> {
    const COMMON: [&str; 4] = ["diff", "--no-color", "--no-ext-diff", "-M"];
    if untracked {
        // File unknown to git: it is compared with nothing. Code 1 means “differences”.
        let args = ["diff", "--no-color", "--no-ext-diff", "--no-index", "--", "/dev/null", file];
        return diff_of(journal, repo, &args, Opts { accepted: &[1], ..Opts::default() });
    }
    let mut args = COMMON.to_vec();
    if staged {
        args.push("--cached");
    }
    args.push("--");
    // Both paths are needed for git to recognize the rename.
    args.extend(old_path);
    args.push(file);
    diff_of(journal, repo, &args, Opts::default())
}

pub fn commit_detail(
    journal: &mut Vec<CommandLog>,
    repo: &Path,
    sha: &str,
    parent: Option<&str>,
) -> Result<CommitDetail, String> {
    check_sha(sha)?;
    let message = text(&step(journal, repo, &["show", "-s", "--format=%B", sha])?);
    if let Some(parent) = parent {
        check_sha(parent)?;
    }
    // The same comparison, listed by state, then counted by lines.
    let diff = |journal: &mut Vec<CommandLog>, format: &str| match parent {
        Some(parent) => step(journal, repo, &["diff", format, "-z", "-M", parent, sha]),
        // First commit: all of its content is an addition.
        None => step(journal, repo, &["diff-tree", "--root", "--no-commit-id", "-r", format, "-z", "-M", sha]),
    };
    let mut files = parse_name_status(&diff(journal, "--name-status")?);
    // The counts are a help to read the list: without them, the files are still listed.
    if !files.is_empty() && files.len() <= MAX_COUNTED_FILES {
        if let Ok(raw) = diff(journal, "--numstat") {
            let counts = parse_numstat(&raw);
            for file in &mut files {
                file.lines = counts.get(&file.path).copied();
            }
        }
    }
    Ok(CommitDetail { message, files })
}

pub fn diff_commit(
    journal: &mut Vec<CommandLog>,
    repo: &Path,
    sha: &str,
    parent: Option<&str>,
    file: &str,
    old_path: Option<&str>,
) -> Result<Diff, String> {
    check_sha(sha)?;
    let mut args = match parent {
        Some(parent) => {
            check_sha(parent)?;
            vec!["diff", "--no-color", "--no-ext-diff", "-M", parent, sha, "--"]
        }
        None => vec!["diff-tree", "--root", "--no-commit-id", "-p", "--no-color", "--no-ext-diff", "-M", sha, "--"],
    };
    args.extend(old_path);
    args.push(file);
    diff_of(journal, repo, &args, Opts::default())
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

/// Whole message of the last commit, to prefill an amend.
pub fn head_message(journal: &mut Vec<CommandLog>, repo: &Path) -> Result<String, String> {
    step(journal, repo, &["log", "-1", "--format=%B"]).map(|out| text(&out))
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
                remote = default_remote(journal, repo)?;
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

type Reply<T> = Result<Done<T>, Failed>;

#[tauri::command]
pub async fn git_status(repo: String) -> Reply<Status> {
    blocking(move |j| status(j, Path::new(&repo))).await
}

#[tauri::command]
pub async fn git_diff_file(
    repo: String,
    path: String,
    old_path: Option<String>,
    staged: bool,
    untracked: bool,
) -> Reply<Diff> {
    blocking(move |j| diff_file(j, Path::new(&repo), &path, old_path.as_deref(), staged, untracked)).await
}

#[tauri::command]
pub async fn git_commit_detail(repo: String, sha: String, parent: Option<String>) -> Reply<CommitDetail> {
    blocking(move |j| commit_detail(j, Path::new(&repo), &sha, parent.as_deref())).await
}

#[tauri::command]
pub async fn git_diff_commit(
    repo: String,
    sha: String,
    parent: Option<String>,
    path: String,
    old_path: Option<String>,
) -> Reply<Diff> {
    blocking(move |j| {
        diff_commit(j, Path::new(&repo), &sha, parent.as_deref(), &path, old_path.as_deref())
    })
    .await
}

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
pub async fn git_head_message(repo: String) -> Reply<String> {
    blocking(move |j| head_message(j, Path::new(&repo))).await
}

#[tauri::command]
pub async fn git_sync(repo: String, action: String, pull_mode: Option<String>) -> Reply<Outcome> {
    blocking(move |j| sync(j, Path::new(&repo), &action, pull_mode.as_deref())).await
}

/// The last fetch of a repository, made in Ramure or not.
#[derive(Debug, PartialEq, Serialize)]
pub struct LastFetch {
    /// In milliseconds since the epoch.
    pub at: i64,
    pub ok: bool,
}

/// The last fetch, read from `.git/FETCH_HEAD`, which every fetch writes: its time is that of the
/// fetch. A fetch empties it first and lists what it fetched, so an empty one is a fetch that
/// failed. None: the repository was never fetched.
pub fn last_fetch(repo: &Path) -> Option<LastFetch> {
    let head = std::fs::metadata(super::ops::git_dir(repo)?.join("FETCH_HEAD")).ok()?;
    let at = head.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
    Some(LastFetch { at, ok: head.len() > 0 })
}

/// The last fetch of a repository, read on opening it and when the window comes back: fetched
/// long ago, it is fetched again at once (guidelines, 9.18).
#[tauri::command]
pub async fn git_last_fetch(repo: String) -> Result<Option<LastFetch>, String> {
    tauri::async_runtime::spawn_blocking(move || last_fetch(Path::new(&repo))).await.map_err(|e| e.to_string())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::frozen;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn status_v2_is_parsed() {
        let raw = b"# branch.oid abc\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +2 -1\0\
1 .M N... 100644 100644 100644 aaa bbb src/a b.rs\0\
1 MM N... 100644 100644 100644 aaa bbb both.rs\0\
2 R. N... 100644 100644 100644 aaa bbb R100 new name.rs\0old name.rs\0\
u UU N... 100644 100644 100644 100644 aaa bbb ccc clash.rs\0\
? notes/todo.md\0";
        let s = parse_status(raw);
        assert_eq!(s.head.as_deref(), Some("abc"));
        assert_eq!(s.branch.as_deref(), Some("main"));
        assert_eq!(s.upstream.as_deref(), Some("origin/main"));
        assert_eq!((s.ahead, s.behind), (2, 1));

        let staged: Vec<_> = s.staged.iter().map(|f| (f.path.as_str(), f.kind)).collect();
        assert_eq!(staged, vec![("both.rs", "modified"), ("new name.rs", "renamed")]);
        assert_eq!(s.staged[1].old_path.as_deref(), Some("old name.rs"));

        let unstaged: Vec<_> = s.unstaged.iter().map(|f| (f.path.as_str(), f.kind)).collect();
        assert_eq!(
            unstaged,
            vec![
                ("src/a b.rs", "modified"),
                ("both.rs", "modified"),
                ("clash.rs", "conflict"),
                ("notes/todo.md", "untracked"),
            ]
        );
    }

    #[test]
    fn detached_head_has_no_branch() {
        let s = parse_status(b"# branch.oid (initial)\0# branch.head (detached)\0");
        assert_eq!(s, Status::default());
    }

    #[test]
    fn name_status_is_parsed() {
        let files = parse_name_status(b"M\0a.rs\0R087\0old.rs\0new.rs\0D\0gone.rs\0");
        assert_eq!(files.len(), 3);
        assert_eq!(files[1].kind, "renamed");
        assert_eq!(files[1].path, "new.rs");
        assert_eq!(files[1].old_path.as_deref(), Some("old.rs"));
        assert_eq!(files[2].kind, "deleted");
    }

    #[test]
    fn numstat_is_parsed() {
        let counts = parse_numstat(b"12\t3\ta.rs\0-\t-\tlogo.png\x000\t0\t\0old.rs\0new.rs\05\t0\tsp ace.md\0");
        assert_eq!(counts.len(), 4);
        assert_eq!(counts["a.rs"], Lines { added: 12, removed: 3, binary: false });
        assert!(counts["logo.png"].binary, "a binary file has no count");
        assert_eq!(counts["new.rs"], Lines { added: 0, removed: 0, binary: false }, "a rename counts under its new path");
        assert!(!counts.contains_key("old.rs"));
        assert_eq!(counts["sp ace.md"].added, 5);
    }

    #[test]
    fn commit_detail_counts_the_lines_of_each_file() {
        let repo = Scratch::new("counts");
        let dir = repo.0.as_path();
        repo.write("a.txt", "one\ntwo\nthree\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-qm", "first"]);
        let first = repo.git(&["rev-parse", "HEAD"]);
        repo.write("a.txt", "one\nTWO\nthree\nfour\n");
        repo.write("b.txt", "new\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-qm", "second"]);
        let second = repo.git(&["rev-parse", "HEAD"]);

        let mut j = Vec::new();
        let detail = commit_detail(&mut j, dir, &second, Some(&first)).unwrap();
        let lines = |path: &str| detail.files.iter().find(|f| f.path == path).and_then(|f| f.lines);
        assert_eq!(lines("a.txt"), Some(Lines { added: 2, removed: 1, binary: false }));
        assert_eq!(lines("b.txt"), Some(Lines { added: 1, removed: 0, binary: false }));

        // The first commit: counted against nothing.
        let root = commit_detail(&mut j, dir, &first, None).unwrap();
        assert_eq!(root.files[0].lines, Some(Lines { added: 3, removed: 0, binary: false }));
    }

    #[test]
    fn sha_must_be_hexadecimal() {
        assert!(check_sha("959c37f").is_ok());
        assert!(check_sha("--output=x").is_err());
        assert!(check_sha("").is_err());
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
        pub fn git(&self, args: &[&str]) -> String {
            text(&super::super::run(&self.0, args).unwrap())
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
        let untracked = diff_file(&mut j, dir, "b c.txt", None, false, true).unwrap();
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
        let detail = commit_detail(&mut j, dir, &first, None).unwrap();
        assert_eq!(detail.message, "first commit\n\nbody of the message");
        assert_eq!(detail.files.len(), 1);
        assert_eq!(detail.files[0].kind, "added");

        // Change, rename and second commit.
        repo.write("a.txt", "one\nmore\n");
        let d = diff_file(&mut j, dir, "a.txt", None, false, false).unwrap();
        assert!(d.text.contains("+more") && !d.truncated);
        stage(&mut j, dir, &["a.txt".into(), "b c.txt".into()]).unwrap();
        let d = diff_file(&mut j, dir, "a.txt", None, true, false).unwrap();
        assert!(d.text.contains("+more"));
        commit(&mut j, dir, "second", false).unwrap();
        let second = repo.git(&["rev-parse", "HEAD"]);
        let detail = commit_detail(&mut j, dir, &second, Some(&first)).unwrap();
        assert_eq!(detail.files.len(), 2);
        let d = diff_commit(&mut j, dir, &second, Some(&first), "a.txt", None).unwrap();
        assert!(d.text.contains("+more"));
        let d = diff_commit(&mut j, dir, &first, None, "a.txt", None).unwrap();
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
    fn the_last_fetch_is_read_from_fetch_head() {
        let origin = Scratch::new("fetched-origin");
        origin.write("a.txt", "one\n");
        origin.git(&["add", "-A"]);
        origin.git(&["commit", "-q", "-m", "init"]);
        let clone = Scratch::new("fetched-clone");
        clone.git(&["remote", "add", "origin", origin.0.to_str().unwrap()]);
        // Never fetched: nothing to read.
        assert_eq!(last_fetch(&clone.0), None);
        let before = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
        clone.git(&["fetch", "-q", "origin"]);
        let last = last_fetch(&clone.0).expect("a fetch writes FETCH_HEAD");
        // Within a few seconds of the fetch (file times may be coarser than the clock).
        assert!((last.at - before).abs() < 5_000, "{} vs {before}", last.at);
        assert!(last.ok);
        // A fetch that fails empties FETCH_HEAD: it is the last fetch, and it failed.
        clone.git(&["remote", "set-url", "origin", "/nowhere/at/all"]);
        let failed = std::process::Command::new("git").args(["fetch", "-q", "--all"]).current_dir(&clone.0).output().unwrap();
        assert!(!failed.status.success());
        assert!(!last_fetch(&clone.0).expect("still there").ok);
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
        assert_eq!(head_message(&mut j, dir).unwrap(), "remote");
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
        let diff = diff_file(&mut j, dir, "f.txt", None, false, false).unwrap().text;
        let index_of = |needle: &str| diff.split('\n').position(|l| l == needle).unwrap();

        // Only the deletion of “k” is staged.
        apply_lines(&mut j, dir, &diff, &[index_of("-k")], false).unwrap();
        assert_eq!(repo.git(&["show", ":f.txt"]), "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nl");
        let s = status(&mut j, dir).unwrap();
        assert_eq!((s.staged.len(), s.unstaged.len()), (1, 1));

        // Then the replacement of “b”, and the deletion of “k” is unstaged.
        let diff = diff_file(&mut j, dir, "f.txt", None, false, false).unwrap().text;
        let at = |needle: &str| diff.split('\n').position(|l| l == needle).unwrap();
        apply_lines(&mut j, dir, &diff, &[at("-b"), at("+B")], false).unwrap();
        let cached = diff_file(&mut j, dir, "f.txt", None, true, false).unwrap().text;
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
        let diff = diff_file(&mut j, dir, "f.txt", None, false, false).unwrap().text;
        let at = |needle: &str| diff.split('\n').position(|l| l == needle).unwrap();
        apply_lines(&mut j, dir, &diff, &[at("+B")], false).unwrap();
        assert_eq!(repo.git(&["show", ":f.txt"]), "a\nb\nB\nc");

        // Only the deletion: the line disappears from the index, without its replacement.
        repo.git(&["reset", "-q"]);
        apply_lines(&mut j, dir, &diff, &[at("-b")], false).unwrap();
        assert_eq!(repo.git(&["show", ":f.txt"]), "a\nc");
    }

    #[test]
    fn the_json_is_frozen() {
        let lines = Lines { added: 12, removed: 3, binary: false };
        frozen::sent("git", "Lines", &[lines]);
        let mut files = parse_name_status(b"A\0a\0D\0d\0R087\0old\0new\0C075\0from\0copy\0T\0t\0M\0m\0");
        files[0].lines = Some(lines);
        frozen::sent("git", "FileChange", &files);
        let mut status = parse_status(b"# branch.oid abc\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +2 -1\0\
1 MM N... 100644 100644 100644 aaa bbb both.rs\0\
u UU N... 100644 100644 100644 100644 aaa bbb ccc clash.rs\0\
? todo.md\0");
        status.operation = Some("merge");
        frozen::sent("git", "Status", &[status, Status::default()]);
        frozen::sent("git", "Diff", &[Diff { text: "+one\n".into(), truncated: true }]);
        frozen::sent("git", "CommitDetail", &[CommitDetail { message: "Add a page".into(), files }]);
        frozen::sent("git", "LastFetch", &[LastFetch { at: 1_700_000_000_000, ok: true }]);
    }
}
