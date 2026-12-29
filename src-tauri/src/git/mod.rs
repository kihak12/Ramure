//! Driving the `git` binary installed on the machine.
//! Ramure does not reimplement Git: it runs the official commands and parses their output.

pub mod cleanup;
pub mod clone;
pub mod conflict;
#[cfg(test)]
mod frozen;
pub mod graph;
pub mod log;
pub mod ops;
pub mod patch;
pub mod undo;
pub mod work;

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::Instant;

use serde::Serialize;

/// A git command run by Ramure, as it appears in the command log.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandLog {
    pub command: String,
    pub ms: f64,
    pub ok: bool,
    /// The command only reads: the status bar does not name it, the command log lists it
    /// (guidelines, 9.13).
    pub read: bool,
}

/// Whether git, run with `args`, only reads: it changes no reference, no index and no working
/// file. A command that is not known here changes something, and the status bar names it.
pub fn reads(args: &[&str]) -> bool {
    let Some((&command, rest)) = args.split_first() else { return false };
    let mut names = rest.iter().copied().filter(|a| !a.starts_with('-'));
    match command {
        "status" | "log" | "show" | "diff" | "diff-tree" | "rev-parse" | "rev-list" | "merge-base"
        | "for-each-ref" | "show-ref" | "ls-files" | "cat-file" | "check-ref-format" => true,
        // With `--write-tree`, it writes the merged tree in the objects of git, and changes no
        // reference, no index and no file.
        "merge-tree" => true,
        // With one name, it says what HEAD points to; with a second one, it changes it.
        "symbolic-ref" => !rest.iter().any(|a| matches!(*a, "-d" | "--delete")) && names.count() <= 1,
        // Alone, it lists the remotes; "add", "set-url" or "remove" change them.
        "remote" => matches!(names.next(), None | Some("get-url" | "show")),
        "stash" => matches!(names.next(), Some("list" | "show")),
        "worktree" => matches!(names.next(), Some("list")),
        // "expire" and "delete" change it.
        "reflog" => matches!(names.next(), None | Some("show")),
        _ => false,
    }
}

/// Result of an operation that succeeded, with the commands it ran.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Done<T> {
    pub data: T,
    pub commands: Vec<CommandLog>,
}

/// Failure of an operation: the message of git, and the commands run until then.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Failed {
    pub message: String,
    pub commands: Vec<CommandLog>,
}

/// Options of a git command. The default values suit most calls.
#[derive(Default, Clone, Copy)]
pub struct Opts<'a> {
    /// Written to the standard input of git.
    pub input: Option<&'a [u8]>,
    /// Exit codes to treat as successes, besides zero.
    pub accepted: &'a [i32],
    /// Environment variables added to those of Ramure.
    pub envs: &'a [(&'a str, &'a str)],
}

pub fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

pub fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_string()
}

/// Cleans up output meant for a terminal: git rewrites its progress line there with carriage
/// returns and erase sequences. Only the final state of each line is kept.
pub fn plain(bytes: &[u8]) -> String {
    let raw = String::from_utf8_lossy(bytes);
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            // `ESC [ … letter` sequence: a color or a line erase.
            chars.next();
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out.lines()
        .filter_map(|line| line.rsplit('\r').find(|part| !part.trim().is_empty()))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

/// Base `git` command: no console window, no question, no editor.
pub fn command() -> Command {
    let mut cmd = Command::new("git");
    // Never a question asked in an invisible terminal.
    cmd.env("GIT_TERMINAL_PROMPT", "0")
        // Nor an editor: `:` is git's “do nothing” editor, it keeps the proposed text.
        .env("GIT_EDITOR", ":")
        .env("GIT_SEQUENCE_EDITOR", ":");
    // The hooks, filters and helpers that git starts find the programs of the user's shell, such
    // as the Node of a version manager, even when Ramure was started from the desktop.
    if let Some(path) = crate::shell::path() {
        cmd.env("PATH", path);
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Starts `git` in `dir`, its outputs piped.
fn spawn(dir: &Path, args: &[&str], opts: Opts) -> Result<std::process::Child, String> {
    let mut cmd = command();
    cmd.arg("--no-optional-locks")
        .arg("-C")
        .arg(dir)
        .args(args)
        .envs(opts.envs.iter().copied())
        .stdin(if opts.input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd.spawn().map_err(|e| format!("Could not start git: {e}. Check that git is installed."))
}

/// Runs `git` in `dir` and returns its whole output, whatever the exit code.
pub fn exec(dir: &Path, args: &[&str], opts: Opts) -> Result<Output, String> {
    let mut child = spawn(dir, args, opts)?;
    if let (Some(input), Some(mut stdin)) = (opts.input, child.stdin.take()) {
        // If git stops before reading everything, its error message is more useful than ours.
        let _ = stdin.write_all(input);
    }
    child
        .wait_with_output()
        .map_err(|e| format!("Could not run git: {e}"))
}

fn failure(out: &Output) -> String {
    let stderr = plain(&out.stderr);
    let stdout = plain(&out.stdout);
    // A merge with conflicts explains itself on the standard output, a rebase on the error
    // output: both are kept.
    match (stdout.is_empty(), stderr.is_empty()) {
        (true, true) => match out.status.code() {
            Some(code) => format!("The git command stopped with code {code} and wrote no message."),
            None => "The git command was interrupted and wrote no message.".to_string(),
        },
        (true, false) => stderr,
        (false, true) => stdout,
        (false, false) => format!("{stdout}\n{stderr}"),
    }
}

/// What git wrote, standard output then error output: the progress of a push or a fetch goes
/// through the latter, even when it succeeds.
pub fn report(out: &Output) -> String {
    let mut report = plain(&out.stdout);
    let stderr = plain(&out.stderr);
    if !stderr.is_empty() {
        if !report.is_empty() {
            report.push('\n');
        }
        report.push_str(&stderr);
    }
    report
}

/// Runs `git` without logging it: for internal reads that would clutter the command log.
pub fn run(dir: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = exec(dir, args, Opts::default())?;
    if out.status.success() { Ok(out.stdout) } else { Err(failure(&out)) }
}

/// Runs git with options and records the command in the command log.
pub fn step_with(
    journal: &mut Vec<CommandLog>,
    dir: &Path,
    args: &[&str],
    opts: Opts,
) -> Result<Output, String> {
    let start = Instant::now();
    let result = exec(dir, args, opts).and_then(|out| {
        let fine = out.status.success() || out.status.code().is_some_and(|c| opts.accepted.contains(&c));
        if fine { Ok(out) } else { Err(failure(&out)) }
    });
    journal.push(CommandLog {
        command: format!("git {}", args.join(" ")),
        ms: ms(start),
        ok: result.is_ok(),
        read: reads(args),
    });
    result
}

/// Runs git, records the command in the command log, and returns at most `max` bytes of its
/// standard output, and whether it was cut. git is stopped there: a diff of hundreds of megabytes,
/// that of a stash holding large untracked files for instance, is not read whole only to be cut.
/// The output is cut at the end of a line.
pub fn step_capped(
    journal: &mut Vec<CommandLog>,
    dir: &Path,
    args: &[&str],
    opts: Opts,
    max: usize,
) -> Result<(Vec<u8>, bool), String> {
    let start = Instant::now();
    let result = capped(dir, args, opts, max);
    journal.push(CommandLog {
        command: format!("git {}", args.join(" ")),
        ms: ms(start),
        ok: result.is_ok(),
        read: reads(args),
    });
    result
}

fn capped(dir: &Path, args: &[&str], opts: Opts, max: usize) -> Result<(Vec<u8>, bool), String> {
    let mut child = spawn(dir, args, Opts { input: None, ..opts })?;
    // The error output is read beside, so that git never waits on a full pipe.
    let mut errors = child.stderr.take().ok_or("Could not read git.")?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = errors.read_to_end(&mut buf);
        buf
    });
    let mut stdout = Vec::new();
    let read = child.stdout.take().ok_or("Could not read git.")?.take(max as u64 + 1).read_to_end(&mut stdout);
    let cut = stdout.len() > max;
    if cut {
        // Its output is no longer read: git is stopped rather than left writing into the void.
        let _ = child.kill();
        stdout.truncate(stdout[..max].iter().rposition(|b| *b == b'\n').map_or(max, |n| n + 1));
    }
    let status = child.wait().map_err(|e| format!("Could not run git: {e}"))?;
    let stderr = reader.join().unwrap_or_default();
    read.map_err(|e| format!("Could not read git: {e}"))?;
    let fine = cut || status.success() || status.code().is_some_and(|c| opts.accepted.contains(&c));
    if fine { Ok((stdout, cut)) } else { Err(failure(&Output { status, stdout, stderr })) }
}

/// Runs git, records the command in the command log and returns the standard output.
pub fn step(journal: &mut Vec<CommandLog>, dir: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    step_with(journal, dir, args, Opts::default()).map(|out| out.stdout)
}

/// A name given by the user (branch, tag, commit) must never be able to pass for an option of
/// git.
pub fn check_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.starts_with('-') || name.chars().any(char::is_control) {
        Err(format!("Invalid name: “{name}”. A name cannot be empty, start with “-” or contain control characters."))
    } else {
        Ok(())
    }
}

/// Runs a git operation off the interface thread and attaches its command log to it.
pub async fn blocking<T, F>(op: F) -> Result<Done<T>, Failed>
where
    T: Send + 'static,
    F: FnOnce(&mut Vec<CommandLog>) -> Result<T, String> + Send + 'static,
{
    let joined = tauri::async_runtime::spawn_blocking(move || {
        let mut commands = Vec::new();
        let result = op(&mut commands);
        (result, commands)
    })
    .await;
    match joined {
        Ok((Ok(data), commands)) => Ok(Done { data, commands }),
        Ok((Err(message), commands)) => Err(Failed { message, commands }),
        Err(e) => Err(Failed { message: e.to_string(), commands: Vec::new() }),
    }
}

/// Loads the history of a repository, already laid out for the graph.
#[tauri::command]
pub async fn git_log(repo: String, limit: Option<u32>) -> Result<log::LogResult, String> {
    tauri::async_runtime::spawn_blocking(move || log::load(Path::new(&repo), limit))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;

    #[test]
    fn progress_lines_are_reduced_to_their_final_state() {
        let raw = b"Rebasing (1/3)\rRebasing (2/3)\rRebasing (3/3)\r\x1b[KSuccessfully rebased.\nremote: \x1b[32mok\x1b[0m\r\n\n";
        assert_eq!(plain(raw), "Successfully rebased.\nremote: ok");
        assert_eq!(plain(b""), "");
    }

    #[test]
    fn reads_are_told_from_the_commands_that_change_something() {
        for args in [
            &["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all"][..],
            &["log", "-1", "--format=%s"],
            &["diff", "--numstat", "-z", "-M", "8918368", "1de100d"],
            &["rev-parse", "--verify", "--quiet", "HEAD"],
            &["for-each-ref", "--format=%(refname)", "refs/heads"],
            &["symbolic-ref", "--short", "--quiet", "HEAD"],
            &["remote"],
            &["stash", "list", "--format=%gd"],
            &["stash", "show", "-p", "stash@{0}"],
            &["merge-tree", "--write-tree", "main", "feature"],
            &["worktree", "list", "--porcelain"],
            &["reflog", "show", "-n", "2", "--format=%H", "refs/heads/main"],
        ] {
            assert!(reads(args), "{args:?} only reads");
        }
        for args in [
            &["add", "--", "a.txt"][..],
            &["commit", "-q", "-F", "-"],
            &["fetch", "--all", "--prune"],
            &["tag", "v1", "1de100d"],
            &["symbolic-ref", "HEAD", "refs/heads/main"],
            &["symbolic-ref", "--delete", "HEAD"],
            &["remote", "add", "origin", "git@example.com:a/b.git"],
            &["remote", "set-url", "origin", "git@example.com:a/b.git"],
            &["stash", "push", "-u"],
            &["stash", "pop", "stash@{0}"],
            &["update-ref", "refs/remotes/origin/main", "1de100d"],
            &["worktree", "add", "../hotfix", "-b", "hotfix"],
            &["branch", "-D", "feature"],
            &["reflog", "expire", "--all"],
            &[],
        ] {
            assert!(!reads(args), "{args:?} changes something");
        }
    }

    #[test]
    fn a_long_output_is_cut_at_a_line_and_git_stopped() {
        let dir = std::env::temp_dir().join(format!("ramure-capped-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        run(&dir, &["init", "-q"]).unwrap();
        // About 6 MB of lines, to be read 1 KB at most.
        let big: String = (0..400_000).map(|n| format!("line {n}\n")).collect();
        std::fs::write(dir.join("big.txt"), &big).unwrap();
        let mut journal = Vec::new();
        let args = ["diff", "--no-color", "--no-index", "--", "/dev/null", "big.txt"];
        let opts = Opts { accepted: &[1], ..Opts::default() };
        let (out, cut) = step_capped(&mut journal, &dir, &args, opts, 1024).unwrap();
        assert!(cut && out.len() <= 1024 && out.ends_with(b"\n"), "{}", out.len());
        assert!(journal[0].ok);
        // A short output is whole, and a failure is one.
        let (out, cut) = step_capped(&mut journal, &dir, &["rev-parse", "--is-inside-work-tree"], Opts::default(), 1024).unwrap();
        assert_eq!((text(&out).as_str(), cut), ("true", false));
        assert!(step_capped(&mut journal, &dir, &["show", "nothing-here"], Opts::default(), 1024).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn option_like_names_are_refused() {
        assert!(check_name("feat/x").is_ok());
        assert!(check_name("--force").is_err());
        assert!(check_name("").is_err());
        assert!(check_name("a\nb").is_err());
    }

    #[test]
    fn the_json_is_frozen() {
        let log = || CommandLog { command: "git status".into(), ms: 12.5, ok: true, read: true };
        frozen::sent("git", "CommandLog", &[log()]);
        frozen::sent("git", "Done", &[Done { data: "output", commands: vec![log()] }]);
        frozen::sent("git", "Failed", &[Failed { message: "fatal: not a git repository".into(), commands: vec![log()] }]);
    }
}
