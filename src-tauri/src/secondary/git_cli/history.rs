//! The history: `git log` → parsed commits, what a commit changes, and what tells two branches
//! apart.

use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use ramure_domain::git::model::changes::{Diff, FileChange, Lines};
use ramure_domain::git::model::command_log::CommandLog;
use ramure_domain::git::model::history::{Commit, RefLabel};
use ramure_domain::git::model::refs::BranchRef;
use ramure_domain::git::ports::secondary::{Commits, History};

use super::Repo;
use super::run::{Opts, ms, run, step, text, utf8};
use super::working_tree::kind_of;

/// Fields separated by 0x1f, commits ended by 0x1e: neither of these bytes appears in a subject.
const FORMAT: &str = "--format=%H%x1f%P%x1f%an%x1f%at%x1f%D%x1f%s%x1e";

/// Decorations in the `--decorate=full` format:
/// `HEAD -> refs/heads/main, tag: refs/tags/v1, refs/remotes/origin/main`.
fn parse_refs(decorations: &str) -> Vec<RefLabel> {
    let mut refs = Vec::new();
    for item in decorations.split(", ") {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let (full, current) = match item.strip_prefix("HEAD -> ") {
            Some(rest) => (rest, true),
            None => (item, false),
        };
        if full == "HEAD" {
            refs.push(RefLabel { name: "HEAD".into(), kind: "detached" });
        } else if let Some(tag) = full.strip_prefix("tag: ") {
            let name = tag.strip_prefix("refs/tags/").unwrap_or(tag);
            refs.push(RefLabel { name: name.into(), kind: "tag" });
        } else if let Some(name) = full.strip_prefix("refs/heads/") {
            refs.push(RefLabel { name: name.into(), kind: if current { "head" } else { "local" } });
        } else if let Some(name) = full.strip_prefix("refs/remotes/") {
            // `origin/HEAD` adds nothing to the display.
            if !name.ends_with("/HEAD") {
                refs.push(RefLabel { name: name.into(), kind: "remote" });
            }
        }
    }
    refs
}

fn parse_log(raw: &str) -> Vec<Commit> {
    let mut commits = Vec::new();
    for record in raw.split('\x1e') {
        let record = record.trim_start_matches(['\n', '\r']);
        if record.is_empty() {
            continue;
        }
        let mut fields = record.splitn(6, '\x1f');
        let (Some(sha), Some(parents), Some(author), Some(time), Some(decorations), Some(subject)) = (
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
        ) else {
            continue;
        };
        commits.push(Commit {
            sha: sha.to_string(),
            parents: parents.split_whitespace().map(str::to_string).collect(),
            author: author.to_string(),
            time: time.parse().unwrap_or(0),
            refs: parse_refs(decorations),
            subject: subject.to_string(),
        });
    }
    commits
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

/// How many commits `branch` holds that `other` does not, then the reverse.
pub fn apart(journal: &mut Vec<CommandLog>, repo: &Path, branch: &BranchRef, other: &BranchRef) -> Result<(u32, u32), String> {
    let range = format!("{}...{}", branch.full(), other.full());
    let out = text(&step(journal, repo, &["rev-list", "--left-right", "--count", &range])?);
    let mut counts = out.split_whitespace().map(|n| n.parse::<u32>().unwrap_or(0));
    Ok((counts.next().unwrap_or(0), counts.next().unwrap_or(0)))
}

impl Repo {
    /// What `sha` changes relative to `parent`, listed in `format`.
    fn compare(&self, format: &str, sha: &str, parent: Option<&str>) -> Result<Vec<u8>, String> {
        match parent {
            Some(parent) => self.step(&["diff", format, "-z", "-M", parent, sha]),
            // First commit: all of its content is an addition.
            None => self.step(&["diff-tree", "--root", "--no-commit-id", "-r", format, "-z", "-M", sha]),
        }
    }
}

impl History for Repo {
    fn root(&self) -> Result<String, String> {
        self.step(&["rev-parse", "--show-toplevel"]).map(|out| text(&out))
    }

    fn head(&self) -> Option<String> {
        let head = self.step(&["rev-parse", "--verify", "--quiet", "HEAD"]).ok().map(|out| text(&out)).filter(|s| !s.is_empty());
        let _ = self.has_head.set(head.is_some());
        head
    }

    fn branch(&self) -> Option<String> {
        self.step(&["symbolic-ref", "--short", "--quiet", "HEAD"]).ok().map(|out| text(&out)).filter(|s| !s.is_empty())
    }

    fn commits(&self, most: Option<usize>) -> Result<Commits, String> {
        let max_count = most.map(|n| format!("--max-count={n}"));
        let mut args = vec!["log", "--topo-order", "--decorate=full", FORMAT];
        args.extend(max_count.as_deref());
        // Neither the stash nor the backups Ramure creates before it rewrites history.
        args.extend(["--exclude=refs/stash", "--exclude=refs/ramure/*", "--all"]);
        if self.has_head() {
            args.push("HEAD");
        }
        let start = Instant::now();
        let raw = match self.step(&args) {
            Ok(raw) => raw,
            // A repository with no commit at all: git log fails, and the history is simply empty.
            Err(_) if !self.has_head() => Vec::new(),
            Err(e) => return Err(e),
        };
        let git_ms = ms(start);
        let start = Instant::now();
        let list = parse_log(&String::from_utf8_lossy(&raw));
        Ok(Commits { list, git_ms, parse_ms: ms(start) })
    }

    fn message(&self, sha: &str) -> Result<String, String> {
        self.step(&["show", "-s", "--format=%B", sha]).map(|out| text(&out))
    }

    fn last_message(&self) -> Result<String, String> {
        self.step(&["log", "-1", "--format=%B"]).map(|out| text(&out))
    }

    fn changes(&self, sha: &str, parent: Option<&str>) -> Result<Vec<FileChange>, String> {
        self.compare("--name-status", sha, parent).map(|raw| parse_name_status(&raw))
    }

    fn line_counts(&self, sha: &str, parent: Option<&str>) -> Result<HashMap<String, Lines>, String> {
        self.compare("--numstat", sha, parent).map(|raw| parse_numstat(&raw))
    }

    fn commit_diff(&self, sha: &str, parent: Option<&str>, path: &str, old_path: Option<&str>) -> Result<Diff, String> {
        let mut args = match parent {
            Some(parent) => vec!["diff", "--no-color", "--no-ext-diff", "-M", parent, sha, "--"],
            None => vec!["diff-tree", "--root", "--no-commit-id", "-p", "--no-color", "--no-ext-diff", "-M", sha, "--"],
        };
        // Both paths are needed for git to recognize the rename.
        args.extend(old_path);
        args.push(path);
        self.diff(&args, Opts::default())
    }

    fn apart(&self, branch: &BranchRef, other: &BranchRef) -> Result<(u32, u32), String> {
        apart(&mut self.log.borrow_mut(), &self.dir, branch, other)
    }

    /// git 2.38 or later, which has `merge-tree --write-tree`.
    fn merges_aside(&self) -> bool {
        let Ok(out) = run(&self.dir, &["version"]) else { return false };
        let version = text(&out);
        let mut parts = version.split_whitespace().nth(2).unwrap_or("").split('.').map(|n| n.parse::<u32>().unwrap_or(0));
        (parts.next().unwrap_or(0), parts.next().unwrap_or(0)) >= (2, 38)
    }

    fn merged_tree(&self, base: &str, sha: &str) -> Option<String> {
        // Exit code 1: the merge has conflicts.
        let opts = Opts { accepted: &[1], ..Opts::default() };
        let out = self.step_with(&["merge-tree", "--write-tree", base, sha], opts).ok().filter(|out| out.status.success())?;
        text(&out.stdout).lines().next().map(str::to_string)
    }

    fn only_on(&self, name: &str, sha: &str) -> Result<(u32, Option<String>), String> {
        // `--exclude` takes the name without `refs/heads/`, and applies to the `--branches` after it.
        let exclude = format!("--exclude={name}");
        let mut args = vec![sha, "--not", exclude.as_str(), "--branches", "--remotes", "--tags"];
        if self.has_head() {
            args.push("HEAD");
        }
        let count = text(&self.step(&[&["rev-list", "--count"][..], &args].concat())?).parse().unwrap_or(0);
        if count == 0 {
            return Ok((0, None));
        }
        let last = text(&self.step(&[&["log", "-1", "--format=%s"][..], &args].concat())?);
        Ok((count, Some(last)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secondary::git_cli::scratch::{Scratch, reading};
    use ramure_domain::git::ports::primary::ReadRepository;

    #[test]
    fn refs_are_classified() {
        let refs = parse_refs(
            "HEAD -> refs/heads/main, tag: refs/tags/v0.2.0, refs/remotes/origin/main, refs/remotes/origin/HEAD, refs/heads/fix/known-hosts",
        );
        let pairs: Vec<(&str, &str)> = refs.iter().map(|r| (r.name.as_str(), r.kind)).collect();
        assert_eq!(
            pairs,
            vec![
                ("main", "head"),
                ("v0.2.0", "tag"),
                ("origin/main", "remote"),
                ("fix/known-hosts", "local"),
            ]
        );
    }

    #[test]
    fn detached_head_is_reported() {
        let refs = parse_refs("HEAD, refs/heads/main");
        assert_eq!(refs[0], RefLabel { name: "HEAD".into(), kind: "detached" });
        assert_eq!(refs[1].kind, "local");
    }

    #[test]
    fn log_records_are_parsed() {
        let raw = "aaa\x1fbbb ccc\x1fJane\x1f1730000000\x1fHEAD -> refs/heads/main\x1fMerge: subject, with a comma\x1e\nbbb\x1f\x1fPaul\x1f1720000000\x1f\x1finit\x1e\n";
        let commits = parse_log(raw);
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].parents, vec!["bbb", "ccc"]);
        assert_eq!(commits[0].subject, "Merge: subject, with a comma");
        assert_eq!(commits[0].refs[0].kind, "head");
        assert!(commits[1].parents.is_empty());
        assert_eq!(commits[1].time, 1_720_000_000);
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
        let dir = repo.at();
        repo.write("a.txt", "one\ntwo\nthree\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-qm", "first"]);
        let first = repo.git(&["rev-parse", "HEAD"]);
        repo.write("a.txt", "one\nTWO\nthree\nfour\n");
        repo.write("b.txt", "new\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-qm", "second"]);
        let second = repo.git(&["rev-parse", "HEAD"]);

        let git = reading();
        let detail = git.commit_detail(&dir, &second, Some(&first)).unwrap().data;
        let lines = |path: &str| detail.files.iter().find(|f| f.path == path).and_then(|f| f.lines);
        assert_eq!(lines("a.txt"), Some(Lines { added: 2, removed: 1, binary: false }));
        assert_eq!(lines("b.txt"), Some(Lines { added: 1, removed: 0, binary: false }));

        // The first commit: counted against nothing.
        let root = git.commit_detail(&dir, &first, None).unwrap().data;
        assert_eq!(root.files[0].lines, Some(Lines { added: 3, removed: 0, binary: false }));
    }
}
