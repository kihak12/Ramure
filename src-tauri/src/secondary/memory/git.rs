use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use ramure_domain::git::model::changes::{Diff, FileChange, Lines, Status};
use ramure_domain::git::model::command_log::CommandLog;
use ramure_domain::git::model::history::{Commit, RefLabel};
use ramure_domain::git::model::refs::{Branch, BranchRef, LastFetch, NamedRef, Refs};
use ramure_domain::git::ports::secondary::{Commits, Git, History, References, Repository, Tip, WorkingTree, Worktrees};

/// What git would answer about a repository. What two branches have in common comes from its
/// commits, as in git.
#[derive(Clone, Default)]
pub struct MemoryRepo {
    /// The root of its working tree; none when the folder is in no repository.
    pub root: Option<String>,
    /// Each one before its parents.
    pub commits: Vec<Commit>,
    pub branch: Option<String>,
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
        Box::new(Opened { repo: self.repo.clone(), log: RefCell::default() })
    }
}

/// The command log says what was asked, in the words of the port.
struct Opened {
    repo: MemoryRepo,
    log: RefCell<Vec<CommandLog>>,
}

impl Repository for Opened {
    fn commands(&self) -> Vec<CommandLog> {
        self.log.borrow().clone()
    }
}

impl Opened {
    fn log(&self, command: String) {
        self.log.borrow_mut().push(CommandLog { command, ms: 0.0, ok: true, read: true });
    }

    fn diff(&self, what: String) -> Result<Diff, String> {
        self.log(what.clone());
        Ok(Diff { text: what, truncated: false })
    }

    /// The commit of HEAD: that of the current branch.
    fn at_head(&self) -> Option<String> {
        self.sha(&BranchRef::Local(self.repo.branch.clone()?))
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
