use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

use ramure_domain::git::model::changes::{Diff, FileChange, Lines, Status};
use ramure_domain::git::model::command_log::{CommandLog, Reply};
use ramure_domain::git::model::conflict::{Side, Version};
use ramure_domain::git::model::history::{Commit, RefLabel};
use ramure_domain::git::model::operations::{Operation, PullMode, ResetMode, Resume};
use ramure_domain::git::model::refs::{Branch, BranchRef, LastFetch, NamedRef, Refs};
use ramure_domain::git::model::rewriting::Replay;
use ramure_domain::git::model::undo::{FileSnap, Target};
use ramure_domain::git::ports::secondary::{
    Branching, Cloning, Commits, Conflicts, Found, Git, History, NotCloned, NotSwitched, Operations, References, Remotes, Replaying,
    Repository, Restoring, Staging, Tip, WorkingTree, Worktrees, Written,
};

/// What git would answer about a repository. What two branches have in common comes from its
/// commits, as in git.
#[derive(Clone, Default)]
pub struct MemoryRepo {
    /// The root of its working tree; none when the folder is in no repository.
    pub root: Option<String>,
    /// Each one before its parents.
    pub commits: Vec<Commit>,
    pub branch: Option<String>,
    /// The commit of HEAD, when it is on no branch.
    pub detached: Option<String>,
    pub locals: Vec<Branch>,
    pub remotes: Vec<String>,
    /// The remote branches: `origin/main`, and its commit.
    pub remote_branches: Vec<(String, String)>,
    /// The default branch that the remote names.
    pub default_branch: Option<String>,
    /// The commits whose merge would change nothing in another one: (into, commit).
    pub landed: Vec<(String, String)>,
    /// A git that cannot merge without the working tree.
    pub old_git: bool,
    /// The local branches that moved since they were created.
    pub moved: Vec<String>,
    /// The branches checked out, each with where.
    pub worktrees: Vec<(String, String)>,
    pub status: Status,
    /// What differs between HEAD and any branch.
    pub differing: Vec<String>,
    /// The files that any commit changes.
    pub changes: Vec<FileChange>,
    /// Their lines; none when git cannot count them.
    pub lines: Option<HashMap<String, Lines>>,
    /// What a conflict stopped. It is over once it is resumed, unless git refuses.
    pub operation: Option<Operation>,
    pub conflicts: Vec<InConflict>,
    /// The changes that git refuses: how the command log names them, and what git says.
    pub refuses: Vec<(&'static str, &'static str)>,
    /// The operation that such a refusal leaves stopped.
    pub stops: Option<Operation>,
    /// The changes in progress, as git names them when it keeps them.
    pub in_progress: Option<&'static str>,
    /// They prevent from switching.
    pub in_the_way: bool,
    /// The files of the working tree, each with the name of its content.
    pub files: Vec<(&'static str, &'static str)>,
}

/// A file in conflict, and its versions.
#[derive(Clone, Default)]
pub struct InConflict {
    pub path: &'static str,
    pub base: Option<Vec<u8>>,
    pub ours: Option<Vec<u8>>,
    pub theirs: Option<Vec<u8>>,
    /// The file in the working tree.
    pub merged: Option<Vec<u8>>,
    pub link: bool,
}

/// What an answer says was asked of git, in order.
pub fn asked<T>(reply: &Reply<T>) -> Vec<&str> {
    let commands = match reply {
        Ok(done) => &done.commands,
        Err(failed) => &failed.commands,
    };
    commands.iter().map(|log| log.command.as_str()).collect()
}

/// A commit, with the parents it names.
pub fn commit(sha: &str, parents: &[&str]) -> Commit {
    let parents = parents.iter().map(|p| p.to_string()).collect();
    Commit { sha: sha.into(), parents, author: "Ada".into(), time: 0, refs: Vec::new(), subject: format!("Subject of {sha}") }
}

/// A local branch that follows no other.
pub fn branch(name: &str, sha: &str) -> Branch {
    Branch { name: name.into(), sha: sha.into(), upstream: None, ahead: 0, behind: 0, gone: false, current: false }
}

/// A git that knows one repository, in whatever folder it is asked for.
#[derive(Default)]
pub struct MemoryGit {
    repo: MemoryRepo,
    opened: Mutex<Vec<String>>,
}

impl MemoryGit {
    pub fn of(repo: MemoryRepo) -> Arc<Self> {
        Arc::new(MemoryGit { repo, opened: Mutex::default() })
    }

    /// The folders it was asked for, in their order.
    pub fn opened(&self) -> Vec<String> {
        self.opened.lock().unwrap().clone()
    }
}

impl Git for MemoryGit {
    fn open(&self, folder: &str) -> Box<dyn Repository> {
        self.opened.lock().unwrap().push(folder.into());
        Box::new(Opened { repo: self.repo.clone(), operation: Cell::new(self.repo.operation), log: RefCell::default() })
    }
}

/// The command log says what was asked, in the words of the port. A change is only written there:
/// the repository stays the same.
struct Opened {
    repo: MemoryRepo,
    operation: Cell<Option<Operation>>,
    log: RefCell<Vec<CommandLog>>,
}

impl Repository for Opened {
    fn commands(&self) -> Vec<CommandLog> {
        self.log.borrow().clone()
    }

    fn init(&self) -> Result<(), String> {
        self.change("init".into()).map(drop)
    }
}

impl Opened {
    /// Changes something, unless git refuses it. git then says what it did.
    fn change(&self, command: String) -> Result<String, String> {
        let refused = self.repo.refuses.iter().find(|(what, _)| command.starts_with(what)).map(|(_, why)| why.to_string());
        self.log.borrow_mut().push(CommandLog { command: command.clone(), ms: 0.0, ok: refused.is_none(), read: false });
        if refused.is_some() && self.repo.stops.is_some() {
            self.operation.set(self.repo.stops);
        }
        refused.map_or(Ok(command), Err)
    }

    fn conflict(&self, path: &str) -> Option<&InConflict> {
        self.repo.conflicts.iter().find(|file| file.path == path)
    }

    fn log(&self, command: String) {
        self.log.borrow_mut().push(CommandLog { command, ms: 0.0, ok: true, read: true });
    }

    fn diff(&self, what: String) -> Result<Diff, String> {
        self.log(what.clone());
        Ok(Diff { text: what, truncated: false })
    }

    /// The commit of HEAD: that of the current branch, if there is one.
    fn at_head(&self) -> Option<String> {
        match &self.repo.branch {
            Some(branch) => self.sha(&BranchRef::Local(branch.clone())),
            None => self.repo.detached.clone(),
        }
    }

    /// The commits of HEAD that `sha` does not hold, the oldest first.
    fn after(&self, sha: Option<&str>) -> Vec<&Commit> {
        let mine = self.at_head().map(|head| self.reached(&head)).unwrap_or_default();
        let before = sha.map(|sha| self.reached(sha)).unwrap_or_default();
        self.repo.commits.iter().rev().filter(|c| mine.contains(&c.sha) && !before.contains(&c.sha)).collect()
    }

    fn known(&self, sha: &str) -> Result<&Commit, String> {
        self.repo.commits.iter().find(|c| c.sha == sha).ok_or_else(|| format!("fatal: bad object {sha}"))
    }

    fn sha(&self, branch: &BranchRef) -> Option<String> {
        match branch {
            BranchRef::Local(name) => self.repo.locals.iter().find(|b| b.name == *name).map(|b| b.sha.clone()),
            BranchRef::Remote(name) => self.repo.remote_branches.iter().find(|(b, _)| b == name).map(|(_, sha)| sha.clone()),
        }
    }

    /// `sha` and all its ancestors.
    fn reached(&self, sha: &str) -> HashSet<String> {
        let (mut found, mut next) = (HashSet::new(), vec![sha.to_string()]);
        while let Some(sha) = next.pop() {
            if let Some(commit) = self.repo.commits.iter().find(|c| c.sha == sha)
                && found.insert(sha)
            {
                next.extend(commit.parents.iter().cloned());
            }
        }
        found
    }

    fn reached_by(&self, branch: &BranchRef) -> Result<HashSet<String>, String> {
        self.sha(branch).map(|sha| self.reached(&sha)).ok_or_else(|| format!("fatal: bad revision '{}'", branch.full()))
    }
}

impl History for Opened {
    fn root(&self) -> Result<String, String> {
        self.log("root".into());
        self.repo.root.clone().ok_or_else(|| "fatal: not a git repository".into())
    }

    fn head(&self) -> Option<String> {
        self.log("head".into());
        self.at_head()
    }

    fn branch(&self) -> Option<String> {
        self.log("branch".into());
        self.repo.branch.clone()
    }

    fn commits(&self, most: Option<usize>) -> Result<Commits, String> {
        self.log(format!("commits {most:?}"));
        let list = self.repo.commits.iter().take(most.unwrap_or(usize::MAX)).cloned().map(|mut commit| {
            let there = self.repo.remote_branches.iter().filter(|(_, sha)| *sha == commit.sha);
            commit.refs.extend(there.map(|(name, _)| RefLabel { name: name.clone(), kind: "remote" }));
            commit
        });
        Ok(Commits { list: list.collect(), git_ms: 2.0, parse_ms: 1.0 })
    }

    fn message(&self, sha: &str) -> Result<String, String> {
        self.log(format!("message {sha}"));
        Ok(format!("Subject of {sha}"))
    }

    fn last_message(&self) -> Result<String, String> {
        self.log("last_message".into());
        self.at_head().map(|sha| format!("Subject of {sha}")).ok_or_else(|| "fatal: your current branch does not have any commits yet".into())
    }

    fn changes(&self, sha: &str, parent: Option<&str>) -> Result<Vec<FileChange>, String> {
        self.log(format!("changes {sha} {parent:?}"));
        Ok(self.repo.changes.clone())
    }

    fn line_counts(&self, sha: &str, parent: Option<&str>) -> Result<HashMap<String, Lines>, String> {
        self.log(format!("line_counts {sha} {parent:?}"));
        self.repo.lines.clone().ok_or_else(|| "The git command was interrupted and wrote no message.".into())
    }

    fn commit_diff(&self, sha: &str, parent: Option<&str>, path: &str, old_path: Option<&str>) -> Result<Diff, String> {
        self.diff(format!("commit_diff {sha} {parent:?} {path} {old_path:?}"))
    }

    fn apart(&self, branch: &BranchRef, other: &BranchRef) -> Result<(u32, u32), String> {
        self.log(format!("apart {} {}", branch.full(), other.full()));
        let (here, there) = (self.reached_by(branch)?, self.reached_by(other)?);
        Ok((here.difference(&there).count() as u32, there.difference(&here).count() as u32))
    }

    fn merges_aside(&self) -> bool {
        !self.repo.old_git
    }

    fn merged_tree(&self, base: &str, sha: &str) -> Option<String> {
        self.log(format!("merged_tree {base} {sha}"));
        let nothing_new = self.repo.landed.iter().any(|(into, landed)| into == base && landed == sha);
        Some(if nothing_new { format!("tree of {base}") } else { "another tree".into() })
    }

    fn only_on(&self, name: &str, sha: &str) -> Result<(u32, Option<String>), String> {
        self.log(format!("only_on {name}"));
        let mine = self.reached(sha);
        let locals = self.repo.locals.iter().filter(|b| b.name != name).map(|b| b.sha.clone());
        let remotes = self.repo.remote_branches.iter().map(|(_, sha)| sha.clone());
        let held: HashSet<String> = locals.chain(remotes).chain(self.at_head()).flat_map(|sha| self.reached(&sha)).collect();
        let lost: Vec<&Commit> = self.repo.commits.iter().filter(|c| mine.contains(&c.sha) && !held.contains(&c.sha)).collect();
        Ok((lost.len() as u32, lost.first().map(|c| c.subject.clone())))
    }
}

impl WorkingTree for Opened {
    fn status(&self) -> Result<Status, String> {
        self.log("status".into());
        Ok(self.repo.status.clone())
    }

    fn count_changes(&self) -> Result<usize, String> {
        self.log("count_changes".into());
        Ok(self.repo.status.staged.len() + self.repo.status.unstaged.len())
    }

    fn file_diff(&self, path: &str, old_path: Option<&str>, staged: bool) -> Result<Diff, String> {
        self.diff(format!("file_diff {path} {old_path:?} {staged}"))
    }

    fn new_file_diff(&self, path: &str) -> Result<Diff, String> {
        self.diff(format!("new_file_diff {path}"))
    }

    fn touched(&self) -> Result<Vec<String>, String> {
        self.log("touched".into());
        let Status { staged, unstaged, .. } = &self.repo.status;
        Ok(staged.iter().chain(unstaged).filter(|file| file.kind != "untracked").map(|file| file.path.clone()).collect())
    }

    fn differing(&self, branch: &BranchRef) -> Result<Vec<String>, String> {
        self.log(format!("differing {}", branch.full()));
        Ok(self.repo.differing.clone())
    }
}

impl References for Opened {
    fn refs(&self) -> Result<Refs, String> {
        self.log("refs".into());
        let remotes = self.repo.remote_branches.iter().map(|(name, sha)| NamedRef { name: name.clone(), sha: sha.clone() });
        Ok(Refs { branches: self.repo.locals.clone(), remotes: remotes.collect(), remote_names: self.repo.remotes.clone(), ..Refs::default() })
    }

    fn branches(&self) -> Result<(Vec<Branch>, HashSet<String>), String> {
        self.log("branches".into());
        Ok((self.repo.locals.clone(), self.repo.remote_branches.iter().map(|(name, _)| name.clone()).collect()))
    }

    fn remotes(&self) -> Result<Vec<String>, String> {
        self.log("remotes".into());
        Ok(self.repo.remotes.clone())
    }

    fn current_branch(&self) -> Option<String> {
        self.repo.branch.clone()
    }

    fn current_commit(&self) -> Option<String> {
        self.at_head()
    }

    fn branch_commit(&self, name: &str) -> Option<String> {
        self.sha(&BranchRef::Local(name.into()))
    }

    fn upstream(&self, name: &str) -> Option<String> {
        self.repo.locals.iter().find(|b| b.name == name)?.upstream.clone()
    }

    fn holds(&self, tip: &str, sha: &str) -> bool {
        let tip = self.sha(&BranchRef::Remote(tip.into())).unwrap_or_else(|| tip.into());
        self.reached(&tip).contains(sha)
    }

    fn default_branch(&self, _remote: &str) -> Option<String> {
        self.repo.default_branch.clone()
    }

    fn exists(&self, branch: &BranchRef) -> bool {
        self.sha(branch).is_some()
    }

    fn tip(&self, branch: &BranchRef) -> Option<Tip> {
        self.sha(branch).map(|sha| Tip { tree: format!("tree of {sha}"), sha })
    }

    fn merged_into(&self, base: &BranchRef) -> Result<HashSet<String>, String> {
        self.log(format!("merged_into {}", base.full()));
        let held = self.reached_by(base)?;
        Ok(self.repo.locals.iter().filter(|b| held.contains(&b.sha)).map(|b| b.name.clone()).collect())
    }

    fn has_moved(&self, name: &str) -> bool {
        self.log(format!("has_moved {name}"));
        self.repo.moved.iter().any(|moved| moved == name)
    }

    fn worktrees(&self) -> Result<Worktrees, String> {
        self.log("worktrees".into());
        Ok(Worktrees { here: self.repo.root.clone().unwrap_or_default(), branches: self.repo.worktrees.clone() })
    }

    fn stash_diff(&self, index: u32) -> Result<Diff, String> {
        self.diff(format!("stash_diff {index}"))
    }

    fn last_fetch(&self) -> Option<LastFetch> {
        None
    }
}

impl Staging for Opened {
    fn stage(&self, paths: &[String]) -> Result<(), String> {
        self.change(format!("stage {}", paths.join(" "))).map(drop)
    }

    fn unstage(&self, paths: &[String]) -> Result<(), String> {
        self.change(format!("unstage {}", paths.join(" "))).map(drop)
    }

    fn restore(&self, paths: &[String]) -> Result<(), String> {
        self.change(format!("restore {}", paths.join(" "))).map(drop)
    }

    fn delete_untracked(&self, paths: &[String]) -> Result<(), String> {
        self.change(format!("delete_untracked {}", paths.join(" "))).map(drop)
    }

    fn patch_index(&self, patch: &str, reverse: bool) -> Result<(), String> {
        self.change(format!("patch_index {reverse} {patch}")).map(drop)
    }

    fn commit(&self, message: &str, amend: bool) -> Result<(), String> {
        self.change(format!("commit {amend} {message}")).map(drop)
    }
}

impl Branching for Opened {
    fn switch(&self, branch: &str) -> Result<String, String> {
        self.change(format!("switch {branch}"))
    }

    fn switch_tracking(&self, remote_branch: &str) -> Result<String, String> {
        self.change(format!("switch_tracking {remote_branch}"))
    }

    fn detach(&self, sha: &str) -> Result<String, String> {
        self.change(format!("detach {sha}"))
    }

    fn fast_forward(&self, branch: &BranchRef) -> Result<String, String> {
        self.change(format!("fast_forward {}", branch.full()))
    }

    fn is_branch_name(&self, name: &str) -> bool {
        self.change(format!("is_branch_name {name}")).is_ok()
    }

    fn create_branch(&self, name: &str, start: &str, switch: bool) -> Result<String, String> {
        self.change(format!("create_branch {name} {start} {switch}"))
    }

    fn rename_branch(&self, name: &str, new_name: &str) -> Result<String, String> {
        self.change(format!("rename_branch {name} {new_name}"))
    }

    fn delete_branch(&self, name: &str, force: bool) -> Result<String, String> {
        self.change(format!("delete_branch {name} {force}"))
    }

    fn is_tag_name(&self, name: &str) -> bool {
        self.change(format!("is_tag_name {name}")).is_ok()
    }

    fn create_tag(&self, name: &str, sha: &str, message: Option<&str>) -> Result<String, String> {
        self.change(format!("create_tag {name} {sha} {message:?}"))
    }

    fn delete_tag(&self, name: &str) -> Result<String, String> {
        self.change(format!("delete_tag {name}"))
    }

    fn stash(&self, message: Option<&str>) -> Result<String, String> {
        self.change(format!("stash {message:?}"))
    }

    fn apply_stash(&self, index: u32) -> Result<String, String> {
        self.change(format!("apply_stash {index}"))
    }

    fn pop_stash(&self, index: u32) -> Result<String, String> {
        self.change(format!("pop_stash {index}"))
    }

    fn drop_stash(&self, index: u32) -> Result<String, String> {
        self.change(format!("drop_stash {index}"))
    }
}

impl Remotes for Opened {
    fn fetch(&self) -> Result<String, String> {
        self.change("fetch".into())
    }

    fn pull(&self, mode: PullMode) -> Result<String, String> {
        self.change(format!("pull {mode:?}"))
    }

    fn push(&self, force: bool, publish_on: Option<&str>) -> Result<String, String> {
        self.change(format!("push {force} {publish_on:?}"))
    }

    fn delete_remote_branch(&self, remote: &str, branch: &str) -> Result<String, String> {
        self.change(format!("delete_remote_branch {remote} {branch}"))
    }

    fn push_tag(&self, remote: &str, name: &str) -> Result<String, String> {
        self.change(format!("push_tag {remote} {name}"))
    }

    fn delete_remote_tag(&self, remote: &str, name: &str) -> Result<String, String> {
        self.change(format!("delete_remote_tag {remote} {name}"))
    }
}

impl Operations for Opened {
    fn operation(&self) -> Option<Operation> {
        self.operation.get()
    }

    fn merge(&self, target: &str) -> Result<String, String> {
        self.change(format!("merge {target}"))
    }

    fn rebase(&self, onto: &str) -> Result<String, String> {
        self.change(format!("rebase {onto}"))
    }

    fn cherry_pick(&self, sha: &str, mainline: bool) -> Result<String, String> {
        self.change(format!("cherry_pick {sha} {mainline}"))
    }

    fn revert(&self, sha: &str, mainline: bool) -> Result<String, String> {
        self.change(format!("revert {sha} {mainline}"))
    }

    fn reset(&self, sha: &str, mode: ResetMode) -> Result<String, String> {
        self.change(format!("reset {sha} {mode:?}"))
    }

    fn resume(&self, operation: Operation, how: Resume) -> Result<String, String> {
        let done = self.change(format!("resume {operation:?} {how:?}"))?;
        self.operation.set(None);
        Ok(done)
    }

    fn back_up(&self, name: &str) -> Result<(), String> {
        self.change(format!("back_up {name}")).map(drop)
    }
}

impl Conflicts for Opened {
    /// Each version is named by its content.
    fn versions(&self, path: &str) -> Result<Option<String>, String> {
        self.log(format!("versions {path}"));
        let name = |version: &Option<Vec<u8>>| version.as_deref().map_or("-".into(), String::from_utf8_lossy).into_owned();
        Ok(self.conflict(path).map(|file| [&file.base, &file.ours, &file.theirs].map(name).join(" ")))
    }

    fn version(&self, path: &str, version: Version) -> Option<Vec<u8>> {
        let file = self.conflict(path)?;
        match version {
            Version::Ancestor => file.base.clone(),
            Version::Ours => file.ours.clone(),
            Version::Theirs => file.theirs.clone(),
        }
    }

    fn content(&self, path: &str) -> Option<Vec<u8>> {
        self.conflict(path)?.merged.clone()
    }

    fn is_link(&self, path: &str) -> bool {
        self.conflict(path).is_some_and(|file| file.link)
    }

    fn write(&self, path: &str, content: &str) -> Result<(), String> {
        self.change(format!("write {path} {content}")).map(drop)
    }

    fn take(&self, path: &str, side: Side) -> Result<bool, String> {
        self.change(format!("take {path} {side:?}"))?;
        let version = if side == Side::Ours { Version::Ours } else { Version::Theirs };
        Ok(self.version(path, version).is_some())
    }

    fn mark_resolved(&self, path: &str) -> Result<(), String> {
        self.change(format!("mark_resolved {path}")).map(drop)
    }

    fn delete(&self, path: &str) -> Result<(), String> {
        self.change(format!("delete {path}")).map(drop)
    }
}

impl Replaying for Opened {
    fn commit_named(&self, sha: &str) -> Result<String, String> {
        self.log(format!("commit_named {sha}"));
        self.known(sha).map(|commit| commit.sha.clone())
    }

    fn before_head(&self, steps: usize) -> Result<String, String> {
        self.log(format!("before_head {steps}"));
        let mut at = self.at_head().ok_or("fatal: bad revision 'HEAD'")?;
        for _ in 0..steps {
            at = self.known(&at)?.parents.first().cloned().ok_or_else(|| format!("fatal: bad revision 'HEAD~{steps}'"))?;
        }
        Ok(at)
    }

    fn is_on_current_branch(&self, sha: &str) -> bool {
        self.log(format!("is_on_current_branch {sha}"));
        self.at_head().is_some_and(|head| self.reached(&head).contains(sha))
    }

    fn is_on_a_remote(&self, sha: &str) -> Result<bool, String> {
        self.log(format!("is_on_a_remote {sha}"));
        Ok(self.repo.remote_branches.iter().any(|(_, tip)| self.reached(tip).contains(sha)))
    }

    fn parents(&self, sha: &str) -> Result<Vec<String>, String> {
        self.log(format!("parents {sha}"));
        self.known(sha).map(|commit| commit.parents.clone())
    }

    fn written_after(&self, sha: Option<&str>) -> Result<Vec<Written>, String> {
        self.log(format!("written_after {sha:?}"));
        let written = |c: &Commit| Written { sha: c.sha.clone(), message: c.subject.clone(), is_merge: c.parents.len() > 1 };
        Ok(self.after(sha).into_iter().map(written).collect())
    }

    fn commits_after(&self, sha: &str) -> Result<Vec<String>, String> {
        self.log(format!("commits_after {sha}"));
        Ok(self.after(Some(sha)).into_iter().map(|commit| commit.sha.clone()).collect())
    }

    fn has_merge_after(&self, sha: &str) -> Result<bool, String> {
        self.log(format!("has_merge_after {sha}"));
        Ok(self.after(Some(sha)).iter().any(|commit| commit.parents.len() > 1))
    }

    fn is_detached(&self) -> bool {
        self.log("is_detached".into());
        self.repo.branch.is_none()
    }

    fn has_changes(&self) -> Result<bool, String> {
        self.log("has_changes".into());
        Ok(!self.is_clean())
    }

    fn reword_last(&self, message: &str) -> Result<(), String> {
        self.change(format!("reword_last {message}")).map(drop)
    }

    fn replay(&self, onto: Option<&str>, commits: &[(String, Replay)]) -> Result<String, String> {
        self.change(format!("replay {onto:?} {commits:?}"))
    }
}

impl Restoring for Opened {
    fn keep_index(&self) -> Option<String> {
        Some(if self.nothing_staged() { format!("tree of {}", self.at_head()?) } else { "tree of the index".into() })
    }

    fn keep_changes(&self) -> Option<String> {
        self.repo.in_progress.map(String::from)
    }

    fn keep_file(&self, path: &str, tracked: bool) -> Result<FileSnap, String> {
        Ok(FileSnap { path: path.into(), blob: self.content_name(path), exec: false, tracked })
    }

    fn nothing_staged(&self) -> bool {
        self.repo.status.staged.is_empty()
    }

    fn is_clean(&self) -> bool {
        self.nothing_staged() && self.repo.status.unstaged.iter().all(|file| file.kind == "untracked")
    }

    fn same_changes(&self, kept: &str, other: &str) -> bool {
        kept == other
    }

    fn is_unchanged(&self, path: &str) -> bool {
        !self.repo.status.unstaged.iter().any(|file| file.path == path)
    }

    fn is_there(&self, path: &str) -> bool {
        self.content_name(path).is_some()
    }

    fn content_name(&self, path: &str) -> Option<String> {
        self.repo.files.iter().find(|(at, _)| *at == path).map(|(_, content)| content.to_string())
    }

    fn move_branch(&self, sha: &str, mode: ResetMode) -> Result<(), String> {
        self.change(format!("move_branch {sha} {mode:?}")).map(drop)
    }

    fn restore_index(&self, kept: &str) -> Result<(), String> {
        self.change(format!("restore_index {kept}")).map(drop)
    }

    fn restore_changes(&self, kept: &str) -> Result<(), String> {
        self.change(format!("restore_changes {kept}")).map(drop)
    }

    fn restore_file(&self, file: &FileSnap) -> Result<(), String> {
        self.change(format!("restore_file {} {:?}", file.path, file.blob)).map(drop)
    }

    fn go_to(&self, target: &Target) -> Result<(), NotSwitched> {
        if self.repo.in_the_way {
            return Err(NotSwitched::Changes);
        }
        self.change(format!("go_to {}", target.branch.as_ref().unwrap_or(&target.sha))).map(drop).map_err(NotSwitched::Failed)
    }

    fn restore_branch(&self, name: &str, sha: &str) -> Result<(), String> {
        self.change(format!("restore_branch {name} {sha}")).map(drop)
    }

    fn remove_branch(&self, name: &str) -> Result<(), String> {
        self.change(format!("remove_branch {name}")).map(drop)
    }

    fn follow(&self, name: &str, upstream: &str) {
        let _ = self.change(format!("follow {name} {upstream}"));
    }
}

/// Clones that end as they are told, one progress line later.
pub struct MemoryCloning {
    /// What is on this machine: there is nothing anywhere else.
    pub found: Vec<(&'static str, Found)>,
    pub end: Result<(), NotCloned>,
    pub done: Mutex<Vec<String>>,
}

impl MemoryCloning {
    /// What was run and deleted, in order.
    pub fn done(&self) -> Vec<String> {
        self.done.lock().unwrap().clone()
    }

    fn note(&self, what: String) {
        self.done.lock().unwrap().push(what);
    }
}

impl Cloning for MemoryCloning {
    fn command(&self, url: &str, dest: &str) -> String {
        format!("clone {url} {dest}")
    }

    fn look(&self, path: &Path) -> Found {
        self.found.iter().find(|(at, _)| Path::new(at) == path).map_or(Found::Nothing, |(_, found)| *found)
    }

    fn run(&self, url: &str, dest: &Path, progress: &dyn Fn(String)) -> Result<(), NotCloned> {
        self.note(format!("run {url} {}", dest.display()));
        progress("Receiving objects: 100%".into());
        self.end.clone()
    }

    fn stop(&self) {
        self.note("stop".into());
    }

    fn delete(&self, folder: &Path) {
        self.note(format!("delete {}", folder.display()));
    }
}
