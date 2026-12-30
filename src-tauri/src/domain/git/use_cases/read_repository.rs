use std::path::Path;
use std::sync::Arc;

use super::audit_branches::audit;
use super::{on_repository, resolve_conflicts};
use crate::git::model::audit::Audit;
use crate::git::model::changes::{CommitDetail, Diff, Status};
use crate::git::model::command_log::{Reply, reply};
use crate::git::model::conflict::ConflictFile;
use crate::git::model::graph;
use crate::git::model::history::{CommitRow, LogResult, Timings, find_local_only};
use crate::git::model::names::{check_name, check_sha, split_remote};
use crate::git::model::refs::{BranchRef, LastFetch, Refs, Relation};
use crate::git::ports::primary::ReadRepository;
use crate::git::ports::secondary::{Commits, Git, Repository};
use crate::shared::ports::secondary::Clock;

pub struct Reading {
    pub git: Arc<dyn Git>,
    pub clock: Arc<dyn Clock>,
}

/// Beyond this number of files, the lines of a commit are not counted: the list stays quick.
const MAX_COUNTED_FILES: usize = 2000;

impl ReadRepository for Reading {
    fn history(&self, folder: &str, limit: Option<u32>) -> Result<LogResult, String> {
        let asked = self.git.open(folder);
        let root = asked.root().map_err(|e| format!("This folder is not a Git repository. {e}"))?;
        // The rest is read from the root, wherever `folder` is inside the repository.
        let repo = self.git.open(&root);
        let head = repo.head();
        let branch = repo.branch();

        // One commit more than the limit: that is what reveals a truncated history.
        let limit = limit.filter(|n| *n > 0).map(|n| n as usize);
        let Commits { mut list, git_ms, parse_ms } = repo.commits(limit.map(|n| n + 1))?;
        let truncated = limit.is_some_and(|n| list.len() > n);
        if let Some(n) = limit {
            list.truncate(n);
        }
        let local_only = find_local_only(&list);

        let wip_files = repo.count_changes().unwrap_or(0);
        // The parents of the row of the changes; without a commit yet, it has none.
        let wip_parents: Option<Vec<&str>> = (wip_files > 0).then(|| head.as_deref().into_iter().collect());

        let start = self.clock.now();
        let mut input: Vec<(&str, Vec<&str>)> = Vec::with_capacity(list.len() + 1);
        if let Some(parents) = &wip_parents {
            input.push(("WIP", parents.clone()));
        }
        for commit in &list {
            input.push((commit.sha.as_str(), commit.parents.iter().map(String::as_str).collect()));
        }
        let (layout, max_lanes) = graph::assign_lanes(&input);
        let layout_ms = self.clock.since(start);
        drop(input);

        let mut layout = layout.into_iter();
        let mut commits = Vec::with_capacity(list.len() + 1);
        if let Some(parents) = wip_parents
            && let Some(row) = layout.next()
        {
            commits.push(CommitRow {
                sha: "WIP".into(),
                parents: parents.into_iter().map(str::to_string).collect(),
                author: String::new(),
                time: 0,
                refs: Vec::new(),
                subject: String::new(),
                lane: row.lane,
                edges: row.edges,
                wip: true,
                local_only: false,
            });
        }
        for ((commit, row), local_only) in list.into_iter().zip(layout).zip(local_only) {
            commits.push(CommitRow {
                sha: commit.sha,
                parents: commit.parents,
                author: commit.author,
                time: commit.time,
                refs: commit.refs,
                subject: commit.subject,
                lane: row.lane,
                edges: row.edges,
                wip: false,
                local_only,
            });
        }

        let name = Path::new(&root).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| root.clone());
        let mut commands = asked.commands();
        commands.extend(repo.commands());
        Ok(LogResult {
            repo: root,
            name,
            branch,
            commits,
            max_lanes,
            truncated,
            wip_files,
            timings: Timings { git_ms, parse_ms, layout_ms },
            commands,
        })
    }

    fn status(&self, folder: &str) -> Reply<Status> {
        on_repository(&*self.git, folder, |repo| repo.status())
    }

    fn refs(&self, folder: &str) -> Reply<Refs> {
        on_repository(&*self.git, folder, |repo| repo.refs())
    }

    fn last_fetch(&self, folder: &str) -> Option<LastFetch> {
        self.git.open(folder).last_fetch()
    }

    fn last_message(&self, folder: &str) -> Reply<String> {
        on_repository(&*self.git, folder, |repo| repo.last_message())
    }

    fn commit_detail(&self, folder: &str, sha: &str, parent: Option<&str>) -> Reply<CommitDetail> {
        on_repository(&*self.git, folder, |repo| {
            check_sha(sha)?;
            parent.map_or(Ok(()), check_sha)?;
            let message = repo.message(sha)?;
            let mut files = repo.changes(sha, parent)?;
            // The counts are a help to read the list: without them, the files are still listed.
            if !files.is_empty()
                && files.len() <= MAX_COUNTED_FILES
                && let Ok(counts) = repo.line_counts(sha, parent)
            {
                for file in &mut files {
                    file.lines = counts.get(&file.path).copied();
                }
            }
            Ok(CommitDetail { message, files })
        })
    }

    fn commit_diff(&self, folder: &str, sha: &str, parent: Option<&str>, path: &str, old_path: Option<&str>) -> Reply<Diff> {
        on_repository(&*self.git, folder, |repo| {
            check_sha(sha)?;
            parent.map_or(Ok(()), check_sha)?;
            repo.commit_diff(sha, parent, path, old_path)
        })
    }

    fn file_diff(&self, folder: &str, path: &str, old_path: Option<&str>, staged: bool, untracked: bool) -> Reply<Diff> {
        on_repository(&*self.git, folder, |repo| if untracked { repo.new_file_diff(path) } else { repo.file_diff(path, old_path, staged) })
    }

    fn stash_diff(&self, folder: &str, index: u32) -> Reply<Diff> {
        on_repository(&*self.git, folder, |repo| repo.stash_diff(index))
    }

    fn conflict(&self, folder: &str, path: &str) -> Reply<ConflictFile> {
        on_repository(&*self.git, folder, |repo| resolve_conflicts::read(repo, path))
    }

    fn relation(&self, folder: &str, remote: &str) -> Reply<Relation> {
        on_repository(&*self.git, folder, |repo| relation(repo, remote))
    }

    fn switch_blockers(&self, folder: &str, name: &str, remote: bool) -> Reply<Vec<String>> {
        on_repository(&*self.git, folder, |repo| {
            check_name(name)?;
            let touched = repo.touched()?;
            if touched.is_empty() {
                return Ok(touched);
            }
            let branch = if remote { BranchRef::Remote(name.into()) } else { BranchRef::Local(name.into()) };
            // git carries along a change to a file that is the same on both sides.
            let differ = repo.differing(&branch)?;
            Ok(touched.into_iter().filter(|path| differ.contains(path)).collect())
        })
    }

    fn audit(&self, folder: &str, only: Option<&str>) -> Reply<Audit> {
        let repo = self.git.open(folder);
        let mut beside = Vec::new();
        let result = audit(&*self.git, folder, &*repo, only, &mut beside);
        let mut commands = repo.commands();
        commands.extend(beside);
        reply(result, commands)
    }
}

/// Compares the remote branch `remote` with the local branch of the same name.
fn relation(repo: &dyn Repository, remote: &str) -> Result<Relation, String> {
    check_name(remote)?;
    let (_, local) = split_remote(remote)?;
    let here = BranchRef::Local(local.into());
    if !repo.exists(&here) {
        return Ok(Relation { local: None, ahead: 0, behind: 0 });
    }
    let (ahead, behind) = repo.apart(&here, &BranchRef::Remote(remote.into()))?;
    Ok(Relation { local: Some(local.to_string()), ahead, behind })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::git::model::changes::{FileChange, Lines};
    use crate::memory::git::{MemoryGit, MemoryRepo, asked, branch, commit};
    use crate::memory::shared::Counter;

    const SHOP: &str = "/home/ada/shop";

    fn reading(repo: MemoryRepo) -> (Reading, Arc<MemoryGit>) {
        let git = MemoryGit::of(repo);
        (Reading { git: git.clone(), clock: Arc::new(Counter::default()) }, git)
    }

    /// c3 → c2 → c1 on `main`; the remote has c2.
    fn shop() -> MemoryRepo {
        MemoryRepo {
            root: Some(SHOP.into()),
            commits: vec![commit("c3", &["c2"]), commit("c2", &["c1"]), commit("c1", &[])],
            branch: Some("main".into()),
            locals: vec![branch("main", "c3")],
            remotes: vec!["origin".into()],
            remote_branches: vec![("origin/main".into(), "c2".into())],
            ..MemoryRepo::default()
        }
    }

    fn file(path: &str, kind: &'static str) -> FileChange {
        FileChange { path: path.into(), old_path: None, kind, lines: None, versions: None }
    }

    #[test]
    fn a_history_is_read_from_the_root_of_the_repository() {
        let (reading, git) = reading(shop());
        let log = reading.history("/home/ada/shop/src/lib", None).unwrap();
        assert_eq!((log.repo.as_str(), log.name.as_str(), log.branch.as_deref()), (SHOP, "shop", Some("main")));
        assert_eq!(git.opened(), ["/home/ada/shop/src/lib", SHOP]);
        // Everything that was run is in the command log, from the first question.
        let commands: Vec<_> = log.commands.iter().map(|c| c.command.as_str()).collect();
        assert_eq!(commands, ["root", "head", "branch", "commits None", "count_changes"]);
        // Only what the remote does not have is not pushed.
        let rows: Vec<_> = log.commits.iter().map(|c| (c.sha.as_str(), c.local_only)).collect();
        assert_eq!(rows, [("c3", true), ("c2", false), ("c1", false)]);
        assert!(!log.truncated);

        let (reading, _) = self::reading(MemoryRepo::default());
        let refused = reading.history("/tmp", None).unwrap_err();
        assert_eq!(refused, "This folder is not a Git repository. fatal: not a git repository");
    }

    #[test]
    fn a_history_longer_than_the_limit_says_it() {
        let read = |limit| {
            let log = reading(shop()).0.history(SHOP, limit).unwrap();
            (log.commits.len(), log.truncated)
        };
        assert_eq!(read(Some(2)), (2, true));
        assert_eq!(read(Some(3)), (3, false));
        assert_eq!(read(Some(0)), (3, false), "no limit");
    }

    #[test]
    fn work_in_progress_is_a_row_above_the_last_commit() {
        let changed = |repo: MemoryRepo| {
            let status = Status { staged: vec![file("a.rs", "added")], unstaged: vec![file("b.rs", "untracked")], ..Status::default() };
            reading(MemoryRepo { status, ..repo }).0.history(SHOP, Some(1)).unwrap()
        };
        let log = changed(shop());
        assert_eq!((log.wip_files, log.commits.len(), log.truncated), (2, 2, true));
        let row = &log.commits[0];
        assert!(row.wip && row.sha == "WIP" && row.parents == ["c3"] && !row.local_only);
        assert!(!log.commits[1].wip);
    }

    #[test]
    fn work_in_progress_is_a_row_before_the_first_commit_too() {
        let status = || Status { unstaged: vec![file("a.rs", "untracked")], ..Status::default() };
        let unborn = |status| MemoryRepo { commits: vec![], locals: vec![], remote_branches: vec![], status, ..shop() };
        let log = reading(unborn(status())).0.history(SHOP, None).unwrap();
        assert_eq!((log.wip_files, log.commits.len(), log.branch.as_deref()), (1, 1, Some("main")));
        // It is above nothing: no parent, and no line that would lead to it.
        let row = &log.commits[0];
        assert!(row.wip && row.sha == "WIP" && row.parents.is_empty() && row.edges.is_empty());
        assert!(reading(unborn(Status::default())).0.history(SHOP, None).unwrap().commits.is_empty(), "nothing changed");

        // A new branch without commits, beside others: the row is above theirs, linked to none.
        let orphan = MemoryRepo { branch: Some("pages".into()), status: status(), ..shop() };
        let log = reading(orphan).0.history(SHOP, None).unwrap();
        assert_eq!(log.commits.iter().map(|c| c.sha.as_str()).collect::<Vec<_>>(), ["WIP", "c3", "c2", "c1"]);
        assert!(log.commits[0].parents.is_empty() && log.commits[0].edges.is_empty());
    }

    #[test]
    fn the_files_of_a_commit_have_their_lines_when_git_counts_them() {
        let lines = Lines { added: 2, removed: 1, binary: false };
        let changes = vec![file("a.rs", "modified"), file("b.rs", "added")];
        let detail = |repo: MemoryRepo| reading(repo).0.commit_detail(SHOP, "abcd2", Some("abcd1"));
        let counted = detail(MemoryRepo { changes: changes.clone(), lines: Some(HashMap::from([("a.rs".to_string(), lines)])), ..shop() }).unwrap();
        assert_eq!(counted.data.message, "Subject of abcd2");
        assert_eq!(counted.data.files.iter().map(|f| f.lines).collect::<Vec<_>>(), [Some(lines), None]);
        // git could not count: the files are there all the same.
        let listed = detail(MemoryRepo { changes: changes.clone(), ..shop() }).unwrap();
        assert_eq!(listed.data.files, changes);

        let counts = |files: usize| {
            let changes = (0..files).map(|n| file(&format!("{n}.rs"), "added")).collect();
            asked(&detail(MemoryRepo { changes, ..shop() })).iter().any(|c| c.starts_with("line_counts"))
        };
        assert!(counts(MAX_COUNTED_FILES) && !counts(MAX_COUNTED_FILES + 1) && !counts(0));
    }

    #[test]
    fn what_is_not_a_commit_never_reaches_git() {
        let (reading, _) = reading(shop());
        let refused = reading.commit_detail(SHOP, "--output=x", None);
        assert!(asked(&refused).is_empty() && refused.unwrap_err().message.starts_with("Invalid commit SHA"));
        assert!(asked(&reading.commit_detail(SHOP, "abcd2", Some("-x"))).is_empty());
        assert!(asked(&reading.commit_diff(SHOP, "abcd2", Some("-x"), "a.rs", None)).is_empty());
        assert!(asked(&reading.relation(SHOP, "--all")).is_empty());
        assert!(asked(&reading.switch_blockers(SHOP, "-f", false)).is_empty());
        assert!(asked(&reading.audit(SHOP, Some("-D"))).is_empty());
    }

    #[test]
    fn a_file_that_git_does_not_know_is_all_new() {
        let (reading, _) = reading(shop());
        let diff = |staged, untracked| reading.file_diff(SHOP, "b.rs", Some("a.rs"), staged, untracked).unwrap().data.text;
        assert_eq!(diff(false, false), "file_diff b.rs Some(\"a.rs\") false");
        assert_eq!(diff(true, false), "file_diff b.rs Some(\"a.rs\") true");
        assert_eq!(diff(false, true), "new_file_diff b.rs");
    }

    #[test]
    fn a_remote_branch_is_compared_with_the_local_one_of_its_name() {
        let mut repo = shop();
        repo.remote_branches.push(("origin/feat/x".into(), "c1".into()));
        let (reading, _) = reading(repo);
        let main = reading.relation(SHOP, "origin/main").unwrap().data;
        assert_eq!(main, Relation { local: Some("main".into()), ahead: 1, behind: 0 });
        let none = reading.relation(SHOP, "origin/feat/x");
        assert!(asked(&none).is_empty());
        assert_eq!(none.unwrap().data, Relation { local: None, ahead: 0, behind: 0 });
        assert!(reading.relation(SHOP, "main").unwrap_err().message.contains("Name a remote and a branch"));
    }

    #[test]
    fn only_the_changes_that_a_switch_would_overwrite_block_it() {
        let status = Status { staged: vec![file("a.rs", "modified")], unstaged: vec![file("b.rs", "modified")], ..Status::default() };
        let (busy, _) = reading(MemoryRepo { status, differing: vec!["b.rs".into(), "c.rs".into()], ..shop() });
        let blocked = busy.switch_blockers(SHOP, "topic", false);
        assert_eq!(asked(&blocked), ["touched", "differing refs/heads/topic"]);
        assert_eq!(blocked.unwrap().data, ["b.rs"]);
        assert_eq!(asked(&busy.switch_blockers(SHOP, "origin/main", true))[1], "differing refs/remotes/origin/main");
        // Nothing changed here: the branch is not even looked at.
        let (clean, _) = reading(shop());
        let free = clean.switch_blockers(SHOP, "topic", false);
        assert_eq!(asked(&free), ["touched"]);
        assert!(free.unwrap().data.is_empty());
    }
}
