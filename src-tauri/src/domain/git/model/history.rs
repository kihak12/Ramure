//! The history: the commits, and the rows of the graph.

use std::collections::HashSet;

use serde::Serialize;

use super::command_log::CommandLog;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RefLabel {
    pub name: String,
    /// `head` (current branch), `local`, `remote`, `tag` or `detached`.
    pub kind: &'static str,
}

/// A commit, as git tells it.
#[derive(Clone, Debug, PartialEq)]
pub struct Commit {
    pub sha: String,
    pub parents: Vec<String>,
    pub author: String,
    /// Author date, in Unix seconds.
    pub time: i64,
    pub refs: Vec<RefLabel>,
    pub subject: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitRow {
    pub sha: String,
    pub parents: Vec<String>,
    pub author: String,
    /// Author date, in Unix seconds.
    pub time: i64,
    pub refs: Vec<RefLabel>,
    pub subject: String,
    pub lane: u16,
    pub edges: Vec<[u16; 3]>,
    /// The “work in progress” row, put at the top when the working tree is not clean. Its parent is
    /// the current commit; it has none on a branch without commits.
    pub wip: bool,
    /// True if no remote branch can reach the commit: it has not been pushed.
    /// Always false when the repository tracks no remote branch.
    pub local_only: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timings {
    pub git_ms: f64,
    pub parse_ms: f64,
    pub layout_ms: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogResult {
    /// Root of the repository.
    pub repo: String,
    pub name: String,
    pub branch: Option<String>,
    pub commits: Vec<CommitRow>,
    pub max_lanes: u16,
    /// True if the history goes beyond the limit asked for.
    pub truncated: bool,
    pub wip_files: usize,
    pub timings: Timings,
    /// git commands run, for the command log.
    pub commands: Vec<CommandLog>,
}

/// Finds the commits that no remote branch contains.
/// `commits` is in topological order: each commit comes before its parents.
pub fn find_local_only(commits: &[Commit]) -> Vec<bool> {
    let is_remote = |commit: &Commit| commit.refs.iter().any(|r| r.kind == "remote");
    if !commits.iter().any(is_remote) {
        // No remote branch known: the distinction has no meaning.
        return vec![false; commits.len()];
    }
    let mut pushed: HashSet<&str> = HashSet::new();
    commits
        .iter()
        .map(|commit| {
            let on_remote = is_remote(commit) || pushed.contains(commit.sha.as_str());
            if on_remote {
                // Every ancestor of a pushed commit is pushed too.
                pushed.extend(commit.parents.iter().map(String::as_str));
            }
            !on_remote
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(sha: &str, parents: &[&str], refs: &[(&str, &'static str)]) -> Commit {
        Commit {
            sha: sha.into(),
            parents: parents.iter().map(|p| p.to_string()).collect(),
            author: "Ada".into(),
            time: 0,
            refs: refs.iter().map(|(name, kind)| RefLabel { name: name.to_string(), kind }).collect(),
            subject: sha.into(),
        }
    }

    #[test]
    fn unpushed_commits_are_local_only() {
        // d (main, local) → c (origin/main) → a; e (topic, local) → a.
        let commits = [
            commit("d", &["c"], &[("main", "head")]),
            commit("e", &["a"], &[("topic", "local")]),
            commit("c", &["a"], &[("origin/main", "remote")]),
            commit("a", &[], &[]),
        ];
        assert_eq!(find_local_only(&commits), vec![true, true, false, false]);
    }

    #[test]
    fn nothing_is_local_only_without_a_remote() {
        let commits = [commit("b", &["a"], &[("main", "head")]), commit("a", &[], &[])];
        assert_eq!(find_local_only(&commits), vec![false, false]);
    }
}
