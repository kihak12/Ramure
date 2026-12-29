//! The references: branches, tags, stashes, remotes and worktrees.

use std::collections::HashSet;
use std::fs;
use std::time::UNIX_EPOCH;

use ramure_domain::git::model::changes::Diff;
use ramure_domain::git::model::refs::{Branch, BranchRef, LastFetch, NamedRef, Refs, Stash};
use ramure_domain::git::ports::secondary::{References, Tip, Worktrees};

use super::run::{ENGLISH, Opts, quiet, run, text};
use super::{Repo, git_dir};

/// `[ahead 2, behind 1]`, `[ahead 2]`, `[gone]` or empty → (ahead, behind, gone).
fn parse_track(track: &str) -> (u32, u32, bool) {
    let inner = track.trim_matches(['[', ']']);
    let (mut ahead, mut behind, mut gone) = (0, 0, false);
    for part in inner.split(", ") {
        if part == "gone" {
            gone = true;
        } else if let Some(n) = part.strip_prefix("ahead ") {
            ahead = n.parse().unwrap_or(0);
        } else if let Some(n) = part.strip_prefix("behind ") {
            behind = n.parse().unwrap_or(0);
        }
    }
    (ahead, behind, gone)
}

/// Parses the output of `for-each-ref`, in the format of `refs`.
fn parse_refs(raw: &str, refs: &mut Refs) {
    for line in raw.lines() {
        let fields: Vec<&str> = line.split('\x1f').collect();
        let [full, object, peeled, upstream, track, head] = fields[..] else { continue };
        // Annotated tag: `*objectname` is the commit it points to.
        let sha = if peeled.is_empty() { object } else { peeled }.to_string();
        if let Some(name) = full.strip_prefix("refs/heads/") {
            let (ahead, behind, gone) = parse_track(track);
            refs.branches.push(Branch {
                name: name.into(),
                sha,
                upstream: (!upstream.is_empty()).then(|| upstream.to_string()),
                ahead,
                behind,
                gone,
                current: head == "*",
            });
        } else if let Some(name) = full.strip_prefix("refs/remotes/") {
            if !name.ends_with("/HEAD") {
                refs.remotes.push(NamedRef { name: name.into(), sha });
            }
        } else if let Some(name) = full.strip_prefix("refs/tags/") {
            refs.tags.push(NamedRef { name: name.into(), sha });
        }
    }
}

fn parse_stashes(raw: &str) -> Vec<Stash> {
    raw.lines()
        .filter_map(|line| {
            let mut fields = line.split('\x1f');
            let index = fields.next()?.strip_prefix("stash@{")?.strip_suffix('}')?.parse().ok()?;
            Some(Stash {
                index,
                sha: fields.next()?.to_string(),
                message: fields.next()?.to_string(),
                time: fields.next()?.parse().unwrap_or(0),
            })
        })
        .collect()
}

/// Parses the local branches, and the names of the remote ones, in the format of `branches`.
fn parse_branches(raw: &str) -> (Vec<Branch>, HashSet<String>) {
    let (mut locals, mut remotes) = (Vec::new(), HashSet::new());
    for line in raw.lines() {
        let fields: Vec<&str> = line.split('\x1f').collect();
        let [full, sha, upstream, track, head] = fields[..] else { continue };
        if let Some(name) = full.strip_prefix("refs/heads/") {
            let (ahead, behind, gone) = parse_track(track);
            locals.push(Branch {
                name: name.into(),
                sha: sha.into(),
                upstream: (!upstream.is_empty()).then(|| upstream.to_string()),
                ahead,
                behind,
                gone,
                current: head == "*",
            });
        } else if let Some(name) = full.strip_prefix("refs/remotes/") {
            remotes.insert(name.to_string());
        }
    }
    (locals, remotes)
}

/// Parses the output of `git worktree list --porcelain`: each branch, and where it is checked out.
fn parse_worktrees(raw: &str) -> Vec<(String, String)> {
    let (mut found, mut at) = (Vec::new(), "");
    for line in raw.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            at = path;
        } else if let Some(name) = line.strip_prefix("branch refs/heads/") {
            found.push((name.to_string(), at.to_string()));
        }
    }
    found
}

impl References for Repo {
    fn refs(&self) -> Result<Refs, String> {
        let mut refs = Refs::default();
        let format = "--format=%(refname)%1f%(objectname)%1f%(*objectname)%1f%(upstream:short)%1f%(upstream:track)%1f%(HEAD)";
        // git translates `upstream:track`: English is forced to read it.
        let opts = Opts { envs: &ENGLISH, ..Opts::default() };
        let raw = self.step_with(&["for-each-ref", format, "refs/heads", "refs/remotes", "refs/tags"], opts)?;
        parse_refs(&String::from_utf8_lossy(&raw.stdout), &mut refs);
        let stashes = self.step(&["stash", "list", "--format=%gd%x1f%H%x1f%gs%x1f%ct"])?;
        refs.stashes = parse_stashes(&String::from_utf8_lossy(&stashes));
        refs.remote_names = self.remotes()?;
        Ok(refs)
    }

    fn current_branch(&self) -> Option<String> {
        quiet(&self.dir, &["symbolic-ref", "--short", "--quiet", "HEAD"])
    }

    fn current_commit(&self) -> Option<String> {
        quiet(&self.dir, &["rev-parse", "--verify", "-q", "HEAD"])
    }

    fn branch_commit(&self, name: &str) -> Option<String> {
        quiet(&self.dir, &["rev-parse", "--verify", "-q", &format!("refs/heads/{name}^{{commit}}")])
    }

    /// `for-each-ref` names it even when it is gone, where `@{upstream}` fails.
    fn upstream(&self, name: &str) -> Option<String> {
        quiet(&self.dir, &["for-each-ref", "--format=%(upstream:short)", &format!("refs/heads/{name}")])
    }

    fn holds(&self, tip: &str, sha: &str) -> bool {
        run(&self.dir, &["merge-base", "--is-ancestor", sha, tip]).is_ok()
    }

    fn branches(&self) -> Result<(Vec<Branch>, HashSet<String>), String> {
        let format = "--format=%(refname)%1f%(objectname)%1f%(upstream:short)%1f%(upstream:track)%1f%(HEAD)";
        // git translates `upstream:track`: English is forced to read it.
        let opts = Opts { envs: &ENGLISH, ..Opts::default() };
        let raw = self.step_with(&["for-each-ref", format, "refs/heads", "refs/remotes"], opts)?;
        Ok(parse_branches(&String::from_utf8_lossy(&raw.stdout)))
    }

    fn remotes(&self) -> Result<Vec<String>, String> {
        Ok(text(&self.step(&["remote"])?).lines().map(str::to_string).collect())
    }

    /// It is what `origin/HEAD` points to.
    fn default_branch(&self, remote: &str) -> Option<String> {
        let head = quiet(&self.dir, &["symbolic-ref", "-q", "--short", &format!("refs/remotes/{remote}/HEAD")])?;
        head.strip_prefix(&format!("{remote}/")).map(str::to_string)
    }

    fn exists(&self, branch: &BranchRef) -> bool {
        run(&self.dir, &["show-ref", "--verify", "--quiet", &branch.full()]).is_ok()
    }

    fn tip(&self, branch: &BranchRef) -> Option<Tip> {
        let sha = quiet(&self.dir, &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", branch.full())])?;
        let tree = quiet(&self.dir, &["rev-parse", "--verify", "-q", &format!("{sha}^{{tree}}")])?;
        Some(Tip { sha, tree })
    }

    fn merged_into(&self, base: &BranchRef) -> Result<HashSet<String>, String> {
        let merged = format!("--merged={}", base.full());
        let out = self.step(&["for-each-ref", "--format=%(refname)", &merged, "refs/heads"])?;
        Ok(text(&out).lines().filter_map(|l| l.strip_prefix("refs/heads/")).map(str::to_string).collect())
    }

    /// Its reflog then holds more than one entry.
    fn has_moved(&self, name: &str) -> bool {
        let out = self.step(&["reflog", "show", "-n", "2", "--format=%H", &format!("refs/heads/{name}")]);
        out.is_ok_and(|out| text(&out).lines().count() > 1)
    }

    fn worktrees(&self) -> Result<Worktrees, String> {
        let out = self.step(&["worktree", "list", "--porcelain"])?;
        let here = quiet(&self.dir, &["rev-parse", "--show-toplevel"]).unwrap_or_default();
        Ok(Worktrees { here, branches: parse_worktrees(&String::from_utf8_lossy(&out)) })
    }

    /// Its untracked files are there when git allows it (2.32 or later).
    fn stash_diff(&self, index: u32) -> Result<Diff, String> {
        let name = format!("stash@{{{index}}}");
        let common = ["stash", "show", "-p", "--no-color", "--no-ext-diff"];
        let full = [&common[..], &["--include-untracked", &name]].concat();
        // `--include-untracked` came with git 2.32: without it, the stash shows its tracked files.
        self.diff(&full, Opts::default()).or_else(|_| self.diff(&[&common[..], &[&name]].concat(), Opts::default()))
    }

    /// Read from `.git/FETCH_HEAD`, which every fetch writes: its time is that of the fetch. A fetch
    /// empties it first and lists what it fetched, so an empty one is a fetch that failed.
    fn last_fetch(&self) -> Option<LastFetch> {
        let head = fs::metadata(git_dir(&self.dir)?.join("FETCH_HEAD")).ok()?;
        let at = head.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis() as i64;
        Some(LastFetch { at, ok: head.len() > 0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secondary::git_cli::scratch::{Scratch, reading};
    use ramure_domain::git::ports::primary::ReadRepository;

    #[test]
    fn track_is_parsed() {
        assert_eq!(parse_track("[ahead 2, behind 1]"), (2, 1, false));
        assert_eq!(parse_track("[behind 7]"), (0, 7, false));
        assert_eq!(parse_track("[gone]"), (0, 0, true));
        assert_eq!(parse_track(""), (0, 0, false));
    }

    #[test]
    fn for_each_ref_is_parsed() {
        let raw = "refs/heads/main\x1faaa\x1f\x1forigin/main\x1f[ahead 1]\x1f*\n\
refs/heads/topic\x1fbbb\x1f\x1f\x1f\x1f \n\
refs/remotes/origin/HEAD\x1faaa\x1f\x1f\x1f\x1f \n\
refs/remotes/origin/main\x1fccc\x1f\x1f\x1f\x1f \n\
refs/tags/v1\x1fddd\x1feee\x1f\x1f\x1f \n";
        let mut refs = Refs::default();
        parse_refs(raw, &mut refs);
        assert_eq!(refs.branches.len(), 2);
        assert!(refs.branches[0].current && refs.branches[0].ahead == 1);
        assert_eq!(refs.branches[0].upstream.as_deref(), Some("origin/main"));
        assert!(!refs.branches[1].current && refs.branches[1].upstream.is_none());
        assert_eq!(refs.remotes, vec![NamedRef { name: "origin/main".into(), sha: "ccc".into() }]);
        // Annotated tag: what counts is the commit it points to.
        assert_eq!(refs.tags, vec![NamedRef { name: "v1".into(), sha: "eee".into() }]);
    }

    #[test]
    fn local_branches_are_told_from_the_remote_ones() {
        let raw = "refs/heads/main\x1faaa\x1forigin/main\x1f[ahead 1]\x1f*\n\
refs/heads/topic\x1fbbb\x1forigin/topic\x1f[gone]\x1f \n\
refs/remotes/origin/main\x1fccc\x1f\x1f\x1f \n";
        let (locals, remotes) = parse_branches(raw);
        let read: Vec<_> = locals.iter().map(|b| (b.name.as_str(), b.upstream.as_deref(), b.gone, b.current)).collect();
        assert_eq!(read, [("main", Some("origin/main"), false, true), ("topic", Some("origin/topic"), true, false)]);
        assert_eq!(remotes, HashSet::from(["origin/main".to_string()]));
    }

    #[test]
    fn worktrees_say_where_a_branch_is_checked_out() {
        let raw = "worktree /home/ada/shop\nHEAD aaa\nbranch refs/heads/main\n\n\
worktree /home/ada/look\nHEAD bbb\ndetached\n\n\
worktree /home/ada/shop hotfix\nHEAD ccc\nbranch refs/heads/hotfix/x\n\n";
        let at = |name: &str, path: &str| (name.to_string(), path.to_string());
        assert_eq!(parse_worktrees(raw), [at("main", "/home/ada/shop"), at("hotfix/x", "/home/ada/shop hotfix")]);
    }
    #[test]
    fn the_last_fetch_is_read_from_fetch_head() {
        let origin = Scratch::new("fetched-origin");
        origin.write("a.txt", "one\n");
        origin.git(&["add", "-A"]);
        origin.git(&["commit", "-q", "-m", "init"]);
        let clone = Scratch::new("fetched-clone");
        clone.git(&["remote", "add", "origin", origin.0.to_str().unwrap()]);
        let git = reading();
        // Never fetched: nothing to read.
        assert_eq!(git.last_fetch(&clone.at()), None);
        let before = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
        clone.git(&["fetch", "-q", "origin"]);
        let last = git.last_fetch(&clone.at()).expect("a fetch writes FETCH_HEAD");
        // Within a few seconds of the fetch (file times may be coarser than the clock).
        assert!((last.at - before).abs() < 5_000, "{} vs {before}", last.at);
        assert!(last.ok);
        // A fetch that fails empties FETCH_HEAD: it is the last fetch, and it failed.
        clone.git(&["remote", "set-url", "origin", "/nowhere/at/all"]);
        let failed = std::process::Command::new("git").args(["fetch", "-q", "--all"]).current_dir(&clone.0).output().unwrap();
        assert!(!failed.status.success());
        assert!(!git.last_fetch(&clone.at()).expect("still there").ok);
    }
}
