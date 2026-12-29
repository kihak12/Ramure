//! The command log of each git operation, frozen: what the user reads there (guidelines, 9.13)
//! does not change while the code that runs git moves. Each test plays the commands of the
//! interface on repositories of its own, and compares what they log with a file of
//! `src-tauri/frozen/git/`: see `crate::frozen`.
//!
//! In these files, `reads` and `changes` tell the two kinds of command apart (`CommandLog::read`),
//! a SHA is numbered in the order it appears in for one operation, and the folders have names.

use ramure_domain::git::ports::primary::ReadRepository;
use tauri::async_runtime::block_on;

use super::branching::*;
use super::cleanup::git_branches_delete;
use super::clone::{git_init, logged_clone};
use super::conflict::{git_conflict_read, git_conflict_write};
use super::operations::*;
use super::ops::*;
use super::undo::*;
use super::work::*;
use super::*;
use crate::frozen;
use crate::secondary::git_cli::scratch::{Scratch, reading};

/// What the operations of a test logged, in the text of a file.
struct Logs {
    folders: Vec<(String, &'static str)>,
    text: String,
}

impl Logs {
    fn new(folders: &[(&Scratch, &'static str)]) -> Self {
        Logs { folders: folders.iter().map(|(repo, name)| (at(repo), *name)).collect(), text: String::new() }
    }

    /// Writes down what an operation logged. `what` starts with the command of the interface.
    fn note(&mut self, what: &str, done: bool, commands: &[CommandLog]) {
        let mut shas = Vec::new();
        if !self.text.is_empty() {
            self.text.push('\n');
        }
        self.text.push_str(&format!("{what}{}\n", if done { "" } else { " => fails" }));
        if commands.is_empty() {
            self.text.push_str("    nothing\n");
        }
        for log in commands {
            let mut command = log.command.clone();
            for (path, name) in &self.folders {
                command = command.replace(path, name);
            }
            let kind = if log.read { "reads  " } else { "changes" };
            let end = if log.ok { "" } else { "  => fails" };
            self.text.push_str(&format!("    {kind}  {}{end}\n", steady(&command, &mut shas)));
        }
    }

    /// Runs a command of the interface, and writes down what it logged.
    fn run<T>(&mut self, what: &str, reply: impl Future<Output = Reply<T>>) -> Option<T> {
        self.read(what, block_on(reply))
    }

    /// Writes down what the use case behind a command logged.
    fn read<T>(&mut self, what: &str, reply: Reply<T>) -> Option<T> {
        match reply {
            Ok(done) => {
                self.note(what, true, &done.commands);
                Some(done.data)
            }
            Err(failed) => {
                self.note(what, false, &failed.commands);
                None
            }
        }
    }

    fn freeze(self, name: &str) {
        frozen::text(&format!("git/{name}.txt"), &self.text);
    }
}

/// The command without what changes from one run to the next: the SHAs and the time of a backup.
fn steady(command: &str, shas: &mut Vec<String>) -> String {
    let mut out = String::new();
    let mut rest = command;
    while !rest.is_empty() {
        let word = rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len());
        let (token, after) = rest.split_at(word);
        if token.len() == 40 && token.bytes().all(|b| b.is_ascii_hexdigit()) {
            let known = shas.iter().position(|sha| sha == token).unwrap_or_else(|| {
                shas.push(token.to_string());
                shas.len() - 1
            });
            out.push_str(&format!("<sha {}>", known + 1));
        } else if out.contains("refs/ramure/backup/") && matches!(token.len(), 6 | 8) && token.bytes().all(|b| b.is_ascii_digit()) {
            out.push_str(if token.len() == 8 { "<date>" } else { "<time>" });
        } else {
            out.push_str(token);
        }
        let separator = after.chars().next().map_or(0, char::len_utf8);
        out.push_str(&after[..separator]);
        rest = &after[separator..];
    }
    out
}

fn at(repo: &Scratch) -> String {
    repo.0.to_str().unwrap().to_string()
}

fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn some(text: &str) -> Option<String> {
    Some(text.to_string())
}

fn sha(repo: &Scratch, rev: &str) -> String {
    repo.git(&["rev-parse", rev])
}

/// Writes a file and commits it. Returns the commit.
fn commit(repo: &Scratch, file: &str, content: &str, message: &str) -> String {
    repo.write(file, content);
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", message]);
    sha(repo, "HEAD")
}

/// A remote with one commit, and a repository that follows it.
fn pair(label: &str) -> (Scratch, Scratch) {
    let origin = Scratch::new(&format!("{label}-origin"));
    origin.git(&["config", "receive.denyCurrentBranch", "ignore"]);
    commit(&origin, "a.txt", "one\n", "one");
    let repo = Scratch::new(label);
    repo.git(&["remote", "add", "origin", &at(&origin)]);
    repo.git(&["fetch", "-q", "origin"]);
    repo.git(&["reset", "-q", "--hard", "origin/main"]);
    repo.git(&["branch", "-q", "--set-upstream-to=origin/main"]);
    (origin, repo)
}

#[test]
fn reading_a_repository_is_frozen() {
    let repo = Scratch::new("frozen-reading");
    let dir = || at(&repo);
    let mut logs = Logs::new(&[(&repo, "<repo>")]);
    let git = reading();
    let empty = git.history(&dir(), None).unwrap();
    logs.note("git_log: no commit yet", true, &empty.commands);
    logs.read("git_head_message: no commit yet", git.last_message(&dir()));

    let first = commit(&repo, "a.txt", "one\n", "one");
    repo.git(&["mv", "a.txt", "b.txt"]);
    let second = commit(&repo, "c.txt", "c\n", "two");
    let whole = git.history(&dir(), None).unwrap();
    logs.note("git_log: the whole history", true, &whole.commands);
    let latest = git.history(&dir(), Some(1)).unwrap();
    logs.note("git_log: the latest commits", true, &latest.commands);
    logs.read("git_status: nothing changed", git.status(&dir()));
    logs.read("git_refs: branches, tags and stashes", git.refs(&dir()));
    logs.read("git_head_message: the last commit", git.last_message(&dir()));

    logs.read("git_commit_detail: against its parent", git.commit_detail(&dir(), &second, Some(&first)));
    logs.read("git_commit_detail: the first commit", git.commit_detail(&dir(), &first, None));
    logs.read("git_commit_detail: not a SHA", git.commit_detail(&dir(), "--output=x", None));
    logs.read("git_diff_commit: a file", git.commit_diff(&dir(), &second, Some(&first), "c.txt", None));
    logs.read("git_diff_commit: a renamed file", git.commit_diff(&dir(), &second, Some(&first), "b.txt", Some("a.txt")));
    logs.read("git_diff_commit: a file of the first commit", git.commit_diff(&dir(), &first, None, "a.txt", None));

    repo.write("b.txt", "one\ntwo\n");
    repo.write("new.txt", "new\n");
    logs.read("git_diff_file: a changed file", git.file_diff(&dir(), "b.txt", None, false, false));
    logs.read("git_diff_file: a staged file", git.file_diff(&dir(), "b.txt", None, true, false));
    logs.read("git_diff_file: a staged file, renamed", git.file_diff(&dir(), "d.txt", Some("c.txt"), true, false));
    logs.read("git_diff_file: an untracked file", git.file_diff(&dir(), "new.txt", None, false, true));
    logs.freeze("reading");
}

#[test]
fn the_working_directory_is_frozen() {
    let repo = Scratch::new("frozen-working");
    let dir = || at(&repo);
    let mut logs = Logs::new(&[(&repo, "<repo>")]);
    commit(&repo, "a.txt", "1\n2\n3\n", "one");
    repo.write("a.txt", "1\nTWO\n3\n");
    repo.write("b c.txt", "new\n");

    logs.run("git_stage: two files", git_stage(dir(), strings(&["a.txt", "b c.txt"])));
    logs.run("git_stage: no file", git_stage(dir(), vec![]));
    logs.run("git_stage: a file that does not exist", git_stage(dir(), strings(&["missing.txt"])));
    logs.run("git_unstage: two files", git_unstage(dir(), strings(&["a.txt", "b c.txt"])));
    let diff = logs.read("git_diff_file: the lines to stage", reading().file_diff(&dir(), "a.txt", None, false, false)).unwrap().text;
    let lines = |diff: &str| diff.split('\n').enumerate().filter(|(_, l)| matches!(*l, "-2" | "+TWO")).map(|(i, _)| i).collect::<Vec<_>>();
    logs.run("git_apply_lines: stage lines", git_apply_lines(dir(), diff.clone(), lines(&diff), false));
    logs.run("git_apply_lines: unstage lines", git_apply_lines(dir(), diff.clone(), lines(&diff), true));
    logs.run("git_apply_lines: no line", git_apply_lines(dir(), diff, vec![], false));
    logs.run("git_discard: a tracked and an untracked file", git_discard(dir(), strings(&["a.txt"]), strings(&["b c.txt"])));

    logs.run("git_commit: an empty message", git_commit(dir(), "  \n".into(), false));
    logs.run("git_commit: nothing staged", git_commit(dir(), "two".into(), false));
    repo.write("a.txt", "1\n2\n3\n4\n");
    repo.git(&["add", "-A"]);
    logs.run("git_commit: the staged changes", git_commit(dir(), "two".into(), false));
    logs.run("git_commit: amend", git_commit(dir(), "two, said better".into(), true));
    logs.freeze("working-directory");
}

#[test]
fn remotes_are_frozen() {
    let (origin, repo) = pair("frozen-remotes");
    let dir = || at(&repo);
    let sync = |action: &str, mode: Option<&str>| git_sync(dir(), action.into(), mode.map(String::from));
    let mut logs = Logs::new(&[(&origin, "<origin>"), (&repo, "<repo>")]);

    commit(&origin, "b.txt", "b\n", "two");
    logs.run("git_sync: fetch", sync("fetch", None));
    logs.read("git_remote_relation: a remote branch that is ahead", reading().relation(&dir(), "origin/main"));
    logs.read("git_remote_relation: a remote branch without a local one", reading().relation(&dir(), "origin/other"));
    logs.run("git_sync: pull, fast-forward by default", sync("pull", None));
    logs.run("git_sync: pull, rebase", sync("pull", Some("rebase")));
    logs.run("git_sync: pull, merge", sync("pull", Some("merge")));
    logs.run("git_sync: pull, a mode that does not exist", sync("pull", Some("squash")));

    commit(&repo, "c.txt", "c\n", "three");
    logs.run("git_sync: push", sync("push", None));
    repo.git(&["commit", "-q", "--amend", "-m", "three, said better"]);
    logs.run("git_sync: push a rewritten branch", sync("push", None));
    logs.run("git_sync: push it with force", sync("push-force", None));
    repo.git(&["switch", "-q", "-c", "topic"]);
    logs.run("git_sync: push a new branch", sync("push", None));
    repo.git(&["switch", "-q", "--detach"]);
    logs.run("git_sync: push with HEAD detached", sync("push", None));
    logs.run("git_sync: an action that does not exist", sync("mirror", None));
    logs.freeze("remotes");
}

#[test]
fn branches_and_tags_are_frozen() {
    let (origin, repo) = pair("frozen-branches");
    let dir = || at(&repo);
    let first = sha(&repo, "HEAD");
    let mut logs = Logs::new(&[(&origin, "<origin>"), (&repo, "<repo>")]);
    let mut op = |what: &str, op: RefOp| logs.run(&format!("git_ref_op: {what}"), git_ref_op(dir(), op));
    let topic = || "topic".to_string();

    op("create a branch", RefOp::BranchCreate { name: topic(), start: "main".into(), switch: false });
    op("create a branch and switch to it", RefOp::BranchCreate { name: "feature".into(), start: "main".into(), switch: true });
    op("create a branch with an invalid name", RefOp::BranchCreate { name: "a..b".into(), start: "main".into(), switch: true });
    commit(&repo, "b.txt", "b\n", "two");
    op("switch to a branch", RefOp::Switch { name: topic() });
    op("switch to a branch that does not exist", RefOp::Switch { name: "missing".into() });
    op("switch to a commit", RefOp::Detach { sha: first.clone() });
    op("rename a branch", RefOp::BranchRename { name: topic(), new_name: "subject".into() });
    op("delete a merged branch", RefOp::BranchDelete { name: "subject".into(), force: false });
    op("delete a branch that is not merged", RefOp::BranchDelete { name: "feature".into(), force: false });
    op("delete it with force", RefOp::BranchDelete { name: "feature".into(), force: true });

    // The local branch follows a remote one that moved, then there is no local branch.
    commit(&origin, "c.txt", "c\n", "three");
    origin.git(&["branch", "-q", "remote-only"]);
    repo.git(&["fetch", "-q", "origin"]);
    op("switch to a remote branch whose local branch is behind", RefOp::SwitchRemote { name: "origin/main".into() });
    op("switch to a remote branch whose local branch is up to date", RefOp::SwitchRemote { name: "origin/main".into() });
    op("switch to a remote branch without a local one", RefOp::SwitchRemote { name: "origin/remote-only".into() });
    op("delete a remote branch", RefOp::RemoteBranchDelete { name: "origin/remote-only".into() });

    op("create a tag", RefOp::TagCreate { name: "v1".into(), sha: first.clone(), message: String::new() });
    op("create an annotated tag", RefOp::TagCreate { name: "v2".into(), sha: first, message: "Second".into() });
    op("push a tag", RefOp::TagPush { name: "v1".into() });
    op("delete a tag of the remote", RefOp::TagDeleteRemote { name: "v1".into() });
    op("delete a tag", RefOp::TagDelete { name: "v1".into() });

    repo.git(&["switch", "-q", "main"]);
    repo.git(&["branch", "-q", "before", "HEAD~1"]);
    logs.read("git_switch_blockers: nothing changed", reading().switch_blockers(&dir(), "before", false));
    repo.write("c.txt", "in progress\n");
    logs.read("git_switch_blockers: a local branch", reading().switch_blockers(&dir(), "before", false));
    logs.read("git_switch_blockers: a remote branch", reading().switch_blockers(&dir(), "origin/main", true));
    logs.freeze("branches-and-tags");
}

#[test]
fn stashes_are_frozen() {
    let repo = Scratch::new("frozen-stashes");
    let dir = || at(&repo);
    let mut logs = Logs::new(&[(&repo, "<repo>")]);
    commit(&repo, "a.txt", "one\n", "one");
    let op = |op: RefOp| git_ref_op(dir(), op);

    repo.write("a.txt", "two\n");
    logs.run("git_ref_op: stash", op(RefOp::StashPush { message: String::new() }));
    repo.write("new.txt", "new\n");
    logs.run("git_ref_op: stash with a message", op(RefOp::StashPush { message: "wip".into() }));
    logs.read("git_stash_show: untracked files included", reading().stash_diff(&dir(), 0));
    logs.read("git_stash_show: a stash that does not exist", reading().stash_diff(&dir(), 7));
    logs.run("git_ref_op: apply a stash", op(RefOp::StashApply { index: 1 }));
    logs.run("git_ref_op: pop a stash", op(RefOp::StashPop { index: 0 }));
    logs.run("git_ref_op: drop a stash", op(RefOp::StashDrop { index: 0 }));
    logs.freeze("stashes");
}

#[test]
fn rewriting_history_is_frozen() {
    let repo = Scratch::new("frozen-history");
    let dir = || at(&repo);
    let mut logs = Logs::new(&[(&repo, "<repo>")]);
    let first = commit(&repo, "a.txt", "one\n", "one");
    repo.git(&["switch", "-q", "-c", "topic"]);
    let on_topic = commit(&repo, "b.txt", "b\n", "two");
    repo.git(&["switch", "-q", "main"]);
    commit(&repo, "c.txt", "c\n", "three");
    let history = |op: HistoryOp| git_history(dir(), op);

    logs.run("git_history: cherry-pick", history(HistoryOp::CherryPick { sha: on_topic, mainline: false }));
    let picked = sha(&repo, "HEAD");
    logs.run("git_history: revert", history(HistoryOp::Revert { sha: picked.clone(), mainline: false }));
    repo.git(&["reset", "-q", "--hard", &format!("{picked}~1")]);
    logs.run("git_history: merge", history(HistoryOp::Merge { target: "topic".into() }));
    let merge = sha(&repo, "HEAD");
    logs.run("git_history: revert a merge", history(HistoryOp::Revert { sha: merge.clone(), mainline: true }));
    repo.git(&["reset", "-q", "--hard", &format!("{merge}~1")]);
    logs.run("git_history: cherry-pick a merge", history(HistoryOp::CherryPick { sha: merge, mainline: true }));
    logs.run("git_history: merge a branch that does not exist", history(HistoryOp::Merge { target: "missing".into() }));

    repo.git(&["switch", "-q", "topic"]);
    logs.run("git_history: rebase", history(HistoryOp::Rebase { onto: "main".into() }));
    for mode in ["soft", "mixed", "hard", "harder"] {
        logs.run(&format!("git_history: reset, {mode}"), history(HistoryOp::Reset { sha: first.clone(), mode: mode.into() }));
    }
    repo.git(&["switch", "-q", "--detach"]);
    logs.run("git_history: reset with HEAD detached", history(HistoryOp::Reset { sha: first, mode: "hard".into() }));
    logs.freeze("history");
}

/// The rebases that need a sequence editor start Ramure again: here, `cp` takes its place, so
/// they run one level under the command of the interface.
#[test]
fn choosing_what_a_rebase_does_is_frozen() {
    let repo = Scratch::new("frozen-rebase");
    let dir = || at(&repo);
    let mut logs = Logs::new(&[(&repo, "<repo>")]);
    let first = commit(&repo, "a.txt", "one\n", "one");
    let second = commit(&repo, "b.txt", "b\n", "two");
    let third = commit(&repo, "c.txt", "c\n", "three");
    let pick = |sha: &str| TodoItem { action: "pick".into(), sha: sha.into(), message: None };
    let rebase = |base: Option<String>, todo: Vec<TodoItem>| {
        let repo = repo.0.clone();
        blocking(move |j| rebase_interactive(j, &repo, base.as_deref(), &todo, Some("cp")))
    };
    let older = |sha: String| {
        let repo = repo.0.clone();
        blocking(move |j| reword(j, &repo, &sha, "Said better", Some("cp")))
    };

    logs.run("git_rebase_plan: from a commit", git_rebase_plan(dir(), second.clone()));
    logs.run("git_rebase_plan: from the first commit", git_rebase_plan(dir(), first.clone()));
    logs.run("git_rebase_interactive: after a commit", rebase(Some(first.clone()), vec![pick(&third), pick(&second)]));
    logs.run("git_rebase_interactive: every commit dropped", rebase(Some(first.clone()), vec![]));
    let (two, one) = (sha(&repo, "HEAD"), sha(&repo, "HEAD~2"));
    logs.run("git_rebase_interactive: from the first commit", rebase(None, vec![pick(&one), pick(&two)]));

    logs.run("git_reword: the last commit", git_reword(dir(), sha(&repo, "HEAD"), "Two".into()));
    logs.run("git_reword: an older commit", older(sha(&repo, "HEAD~1")));
    logs.run("git_reword: an empty message", git_reword(dir(), sha(&repo, "HEAD"), " ".into()));
    logs.run("git_reword: a commit of another branch", older(third));
    repo.write("a.txt", "changed\n");
    logs.run("git_reword: an older commit, with changes in the way", older(sha(&repo, "HEAD~1")));
    repo.git(&["restore", "a.txt"]);
    repo.git(&["switch", "-q", "--detach"]);
    logs.run("git_reword: an older commit, with HEAD detached", older(sha(&repo, "HEAD~1")));
    logs.freeze("rebase");
}

#[test]
fn conflicts_are_frozen() {
    let repo = Scratch::new("frozen-conflicts");
    let dir = || at(&repo);
    let mut logs = Logs::new(&[(&repo, "<repo>")]);
    commit(&repo, "a.txt", "one\n", "one");
    commit(&repo, "gone.txt", "one\n", "one more");
    repo.git(&["switch", "-q", "-c", "topic"]);
    repo.git(&["rm", "-q", "gone.txt"]);
    let theirs = commit(&repo, "a.txt", "theirs\n", "theirs");
    repo.git(&["switch", "-q", "main"]);
    repo.write("gone.txt", "ours\n");
    commit(&repo, "a.txt", "ours\n", "ours");
    let merge = || git_history(dir(), HistoryOp::Merge { target: "topic".into() });
    let operate = |action: &str| git_operate(dir(), action.into());
    let resolve = |file: &str, side: &str| git_resolve(dir(), file.into(), side.into());

    logs.run("git_history: a merge that stops", merge());
    logs.run("git_operate: continue a merge with a conflict left", operate("continue"));
    logs.run("git_operate: skip a merge", operate("skip"));
    logs.run("git_operate: abort a merge", operate("abort"));
    logs.run("git_operate: nothing in progress", operate("continue"));

    repo.git(&["checkout", "-q", "main"]);
    let _ = block_on(merge());
    logs.run("git_conflict_read: a file in conflict", git_conflict_read(dir(), "a.txt".into()));
    logs.run("git_conflict_read: a file that is not in conflict", git_conflict_read(dir(), "b.txt".into()));
    logs.run("git_conflict_read: a file outside the repository", git_conflict_read(dir(), "../a.txt".into()));
    logs.run("git_resolve: keep ours", resolve("a.txt", "ours"));
    logs.run("git_resolve: keep theirs, which deleted the file", resolve("gone.txt", "theirs"));
    logs.run("git_operate: continue a merge", operate("continue"));

    repo.git(&["reset", "-q", "--hard", "HEAD~1"]);
    let _ = block_on(merge());
    logs.run("git_resolve: keep theirs", resolve("a.txt", "theirs"));
    let _ = block_on(operate("abort"));
    let _ = block_on(merge());
    logs.run("git_conflict_write: a file resolved by hand", git_conflict_write(dir(), "a.txt".into(), "both\n".into()));
    let _ = block_on(operate("abort"));

    logs.run("git_history: a cherry-pick that stops", git_history(dir(), HistoryOp::CherryPick { sha: theirs, mainline: false }));
    logs.run("git_operate: skip a cherry-pick", operate("skip"));
    logs.run("git_history: a rebase that stops", git_history(dir(), HistoryOp::Rebase { onto: "topic".into() }));
    logs.run("git_operate: abort a rebase", operate("abort"));
    logs.freeze("conflicts");
}

#[test]
fn undoing_is_frozen() {
    let (origin, repo) = pair("frozen-undo");
    let dir = || at(&repo);
    let mut logs = Logs::new(&[(&origin, "<origin>"), (&repo, "<repo>")]);
    let main = || "main".to_string();
    let one = sha(&repo, "HEAD");
    let two = commit(&repo, "a.txt", "two\n", "two");
    let mut both = |what: &str, step: &Step| {
        logs.run(&format!("git_undo: {what}"), git_undo(dir(), step.clone(), false));
        logs.run(&format!("git_undo: {what}, redone"), git_undo(dir(), step.clone(), true));
    };

    both("a commit", &Step::Move { branch: main(), before: one.clone(), after: two.clone() });

    let index = block_on(git_undo_mark(dir(), true, false, None)).ok().unwrap().data.index.unwrap();
    repo.git(&["reset", "-q", "--mixed", &one]);
    both("a mixed reset", &Step::ResetMixed { branch: main(), before: two.clone(), after: one.clone(), index });
    repo.git(&["reset", "-q", "--hard", &two]);
    repo.write("a.txt", "in progress\n");
    let snapshot = block_on(git_undo_mark(dir(), false, true, None)).ok().unwrap().data.snapshot;
    repo.git(&["reset", "-q", "--hard", &one]);
    both("a hard reset, with changes", &Step::ResetHard { branch: main(), before: two.clone(), after: one.clone(), snapshot });
    both("a hard reset", &Step::ResetHard { branch: main(), before: two.clone(), after: one.clone(), snapshot: None });

    let (here, there) = (Target { branch: Some(main()), sha: one.clone() }, Target { branch: None, sha: two.clone() });
    repo.git(&["switch", "-q", "--detach", &two]);
    both("a switch to a commit", &Step::Switch { from: here.clone(), to: there });
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["branch", "-q", "topic"]);
    both("a new branch", &Step::BranchCreate { name: "topic".into(), sha: one.clone(), from: None });
    repo.git(&["switch", "-q", "topic"]);
    both("a new branch, switched to", &Step::BranchCreate { name: "topic".into(), sha: one.clone(), from: Some(here) });
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["branch", "-q", "-m", "topic", "subject"]);
    both("a renamed branch", &Step::BranchRename { from: "topic".into(), to: "subject".into() });
    repo.git(&["branch", "-q", "-D", "subject"]);
    both("a deleted branch", &Step::BranchDelete { name: "subject".into(), sha: one.clone(), upstream: None });
    // Followed on the remote, then followed there and gone.
    let deleted = |name: &str, upstream: &str| DeletedBranch { name: name.into(), sha: one.clone(), upstream: some(upstream) };
    both("deleted branches", &Step::BranchesDelete { branches: vec![deleted("kept", "origin/main"), deleted("lost", "origin/lost")] });

    repo.write("a.txt", "edited\n");
    repo.write("new.txt", "untracked\n");
    let files = block_on(git_undo_files(dir(), strings(&["a.txt"]), strings(&["new.txt"]))).ok().unwrap().data;
    repo.git(&["restore", "a.txt"]);
    repo.git(&["clean", "-f", "-q", "--", "new.txt"]);
    both("discarded changes", &Step::Discard { files });

    logs.run("git_undo: a branch that moved since", git_undo(dir(), Step::Move { branch: main(), before: one.clone(), after: two }, false));
    logs.run("git_undo_mark: before an operation", git_undo_mark(dir(), true, true, some("main")));
    logs.run("git_undo_files: before a discard", git_undo_files(dir(), strings(&["a.txt"]), vec![]));
    logs.freeze("undo");
}

#[test]
fn cleaning_up_is_frozen() {
    let (origin, repo) = super::cleanup::tests::shop("frozen-cleanup");
    let dir = || at(&repo);
    let mut logs = Logs::new(&[(&origin, "<origin>"), (&repo, "<repo>")]);
    logs.read("git_branches_audit: every branch", reading().audit(&dir(), None));
    logs.read("git_branches_audit: one branch", reading().audit(&dir(), Some("feature/export")));
    logs.read("git_branches_audit: a branch that does not exist", reading().audit(&dir(), Some("missing")));
    let branch = |name: &str, sha: String| DeletedBranch { name: name.into(), sha, upstream: None };
    let chosen = vec![
        branch("old/spike", sha(&repo, "old/spike")),
        branch("feature/login", sha(&repo, "feature/login")),
        // Moved since the dialog read it: kept.
        branch("fix/typo", sha(&repo, "old/spike")),
    ];
    logs.run("git_branches_delete: two branches, and one that moved", git_branches_delete(dir(), chosen));
    logs.freeze("cleanup");
}

#[test]
fn getting_a_repository_is_frozen() {
    let origin = Scratch::new("frozen-clone-origin");
    commit(&origin, "a.txt", "one\n", "one");
    let parent = Scratch::new("frozen-clone");
    let mut logs = Logs::new(&[(&origin, "<origin>"), (&parent, "<folder>")]);
    // The separator of the system would tell the two apart.
    let dest = |name: &str| format!("{}/{name}", at(&parent));
    logs.run("git_clone: a repository", logged_clone(Default::default(), at(&origin), dest("copy"), |_| {}));
    logs.run("git_clone: a repository that does not exist", logged_clone(Default::default(), dest("absent"), dest("nothing"), |_| {}));
    logs.run("git_clone: an address with a password", logged_clone(Default::default(), "nowhere://ada:secret@example.org/shop.git".into(), dest("refused"), |_| {}));
    std::fs::create_dir(parent.0.join("empty")).unwrap();
    logs.run("git_init: a folder", git_init(dest("empty")));
    logs.run("git_init: a folder that does not exist", git_init(dest("missing")));
    logs.freeze("clone");
}
