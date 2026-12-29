//! Merge, rebase, cherry-pick, reset, and the operations stopped by a conflict.

use std::path::Path;
use std::process::Output;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::{CommandLog, ENGLISH, Opts, Reply, Status, blocking, check_name, check_sha, operation, report, run, status, step, step_with, text};

// --- History operations -------------------------------------------------------------------

/// Result of an operation that can stop on a conflict.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// What git wrote.
    pub output: String,
    /// Operation left stopped (`merge`, `rebase`, `cherry-pick`, `revert`): the conflicts must
    /// be resolved, then it continues, or it is aborted.
    pub stopped: Option<&'static str>,
}

/// A failure that leaves an operation stopped is not an error: it is a conflict.
pub fn guarded(repo: &Path, result: Result<Output, String>) -> Result<Outcome, String> {
    match result {
        Ok(out) => Ok(Outcome { output: report(&out), stopped: operation(repo) }),
        Err(message) => match operation(repo) {
            Some(op) => Ok(Outcome { output: message, stopped: Some(op) }),
            None => Err(message),
        },
    }
}

/// `YYYYMMDD-HHMMSS` in universal time, for an instant given in Unix seconds.
fn stamp_at(secs: i64) -> String {
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days → civil date conversion (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}{month:02}{day:02}-{:02}{:02}{:02}", rem / 3_600, rem % 3_600 / 60, rem % 60)
}

/// Before rewriting the history, keeps the position of the branch in
/// `refs/ramure/backup/<branch>-<date>`: `git reset --hard <that reference>` goes back to it.
pub(super) fn backup(journal: &mut Vec<CommandLog>, repo: &Path) -> Result<(), String> {
    let Ok(branch) = run(repo, &["symbolic-ref", "--short", "--quiet", "HEAD"]) else {
        return Ok(()); // detached HEAD: no branch moves
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let name = format!("refs/ramure/backup/{}-{}", text(&branch), stamp_at(now));
    step(journal, repo, &["update-ref", &name, "HEAD"]).map(drop)
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(tag = "op", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum HistoryOp {
    /// Merges `target` into the current branch.
    Merge { target: String },
    /// Replays the current branch onto `onto`.
    Rebase { onto: String },
    /// `mainline`: the commit is a merge, its changes are taken relative to the first parent.
    CherryPick { sha: String, mainline: bool },
    Revert { sha: String, mainline: bool },
    /// `mode`: `soft`, `mixed` or `hard`.
    Reset { sha: String, mode: String },
}

pub fn history(journal: &mut Vec<CommandLog>, repo: &Path, op: &HistoryOp) -> Result<Outcome, String> {
    let args: Vec<&str> = match op {
        HistoryOp::Merge { target } => {
            check_name(target)?;
            vec!["merge", target]
        }
        HistoryOp::Rebase { onto } => {
            check_name(onto)?;
            backup(journal, repo)?;
            vec!["rebase", onto]
        }
        HistoryOp::CherryPick { sha, mainline } => {
            check_sha(sha)?;
            if *mainline { vec!["cherry-pick", "-m", "1", sha] } else { vec!["cherry-pick", sha] }
        }
        HistoryOp::Revert { sha, mainline } => {
            check_sha(sha)?;
            if *mainline { vec!["revert", "--no-edit", "-m", "1", sha] } else { vec!["revert", "--no-edit", sha] }
        }
        HistoryOp::Reset { sha, mode } => {
            check_sha(sha)?;
            let flag = match mode.as_str() {
                "soft" => "--soft",
                "mixed" => "--mixed",
                "hard" => "--hard",
                other => return Err(format!("Unknown reset mode: “{other}”. Use soft, mixed or hard.")),
            };
            backup(journal, repo)?;
            vec!["reset", flag, sha]
        }
    };
    let result = step_with(journal, repo, &args, Opts::default());
    guarded(repo, result)
}

/// Continues, skips or aborts the operation in progress. `action`: `continue`, `skip` or `abort`.
pub fn operate(journal: &mut Vec<CommandLog>, repo: &Path, action: &str) -> Result<Outcome, String> {
    let op = operation(repo).ok_or("No operation is in progress in this repository.")?;
    let flag = match action {
        "continue" => "--continue",
        "skip" => "--skip",
        "abort" => "--abort",
        other => return Err(format!("Unknown action: “{other}”.")),
    };
    let args: Vec<&str> = match (op, action) {
        // `git merge --continue` only exists since git 2.12; `git commit` does the same thing.
        ("merge", "continue") => vec!["commit", "--no-edit"],
        ("merge", "skip") => return Err("A merge cannot be skipped. Continue it or abort it.".into()),
        (op, _) => vec![op, flag],
    };
    let result = step_with(journal, repo, &args, Opts::default());
    guarded(repo, result)
}

/// Resolves a file in conflict by keeping a single side. `side`: `ours` or `theirs`.
pub fn resolve(journal: &mut Vec<CommandLog>, repo: &Path, file: &str, side: &str) -> Result<(), String> {
    let flag = match side {
        "ours" => "--ours",
        "theirs" => "--theirs",
        other => return Err(format!("Unknown side: “{other}”. Use ours or theirs.")),
    };
    let opts = Opts { envs: &ENGLISH, ..Opts::default() };
    match step_with(journal, repo, &["checkout", flag, "--", file], opts) {
        Ok(_) => step(journal, repo, &["add", "--", file]).map(drop),
        // This side deleted the file: keeping it means deleting the file.
        Err(message) if message.contains("does not have") => step(journal, repo, &["rm", "-q", "--", file]).map(drop),
        Err(message) => Err(message),
    }
}

#[tauri::command]
pub async fn git_history(repo: String, op: HistoryOp) -> Reply<Outcome> {
    blocking(move |j| history(j, Path::new(&repo), &op)).await
}

#[tauri::command]
pub async fn git_operate(repo: String, action: String) -> Reply<Outcome> {
    blocking(move |j| operate(j, Path::new(&repo), &action)).await
}

#[tauri::command]
pub async fn git_resolve(repo: String, path: String, side: String) -> Reply<Status> {
    blocking(move |j| {
        let repo = Path::new(&repo);
        resolve(j, repo, &path, &side)?;
        status(j, repo)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::branching::{RefOp, ref_op};
    use crate::git::ops::tests::three_commits;
    use crate::git::work::{commit, stage};
    use crate::secondary::git_cli::scratch::reading;
    use ramure_domain::git::ports::primary::ReadRepository;

    #[test]
    fn stamps_are_utc_dates() {
        assert_eq!(stamp_at(0), "19700101-000000");
        assert_eq!(stamp_at(1_700_000_000), "20231114-221320");
        assert_eq!(stamp_at(951_782_400), "20000229-000000");
    }

    #[test]
    fn conflicting_merge_is_resolved_or_aborted() {
        let repo = three_commits("merge");
        let dir = repo.0.as_path();
        let mut j = Vec::new();
        let base = repo.git(&["rev-parse", "HEAD~1"]);

        // `topic` starts from “two” and changes the same line as “three”.
        ref_op(&mut j, dir, &RefOp::BranchCreate { name: "topic".into(), start: base, switch: true }).unwrap();
        repo.write("a.txt", "1\n2\nTHREE\n");
        stage(&mut j, dir, &["a.txt".into()]).unwrap();
        commit(&mut j, dir, "three, differently", false).unwrap();
        ref_op(&mut j, dir, &RefOp::Switch { name: "main".into() }).unwrap();

        let merge = HistoryOp::Merge { target: "topic".into() };
        let outcome = history(&mut j, dir, &merge).unwrap();
        assert_eq!(outcome.stopped, Some("merge"));
        let s = status(&mut j, dir).unwrap();
        assert_eq!(s.operation, Some("merge"));
        assert_eq!(s.unstaged[0].kind, "conflict");

        // Continuing without resolving: git refuses, the operation stays stopped.
        assert_eq!(operate(&mut j, dir, "continue").unwrap().stopped, Some("merge"));
        assert!(operate(&mut j, dir, "skip").is_err());
        assert_eq!(operate(&mut j, dir, "abort").unwrap().stopped, None);
        assert_eq!(status(&mut j, dir).unwrap().operation, None);

        // Second try: keep the version of `topic`, then finish.
        history(&mut j, dir, &merge).unwrap();
        resolve(&mut j, dir, "a.txt", "theirs").unwrap();
        assert_eq!(operate(&mut j, dir, "continue").unwrap().stopped, None);
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "1\n2\nTHREE\n");
        assert_eq!(repo.git(&["rev-list", "--parents", "-n", "1", "HEAD"]).split(' ').count(), 3);
        assert!(operate(&mut j, dir, "continue").is_err());
    }

    #[test]
    fn rebase_cherry_pick_revert_and_reset() {
        let repo = three_commits("history");
        let dir = repo.0.as_path();
        let mut j = Vec::new();
        let first = repo.git(&["rev-parse", "HEAD~2"]);
        let third = repo.git(&["rev-parse", "HEAD"]);

        // Branch started from the first commit, with a file of its own.
        ref_op(&mut j, dir, &RefOp::BranchCreate { name: "topic".into(), start: first.clone(), switch: true }).unwrap();
        repo.write("b.txt", "b\n");
        stage(&mut j, dir, &["b.txt".into()]).unwrap();
        commit(&mut j, dir, "add b", false).unwrap();
        let on_topic = repo.git(&["rev-parse", "HEAD"]);

        // Rebase without conflict: the branch starts again from `main`, and a backup exists.
        assert_eq!(history(&mut j, dir, &HistoryOp::Rebase { onto: "main".into() }).unwrap().stopped, None);
        assert_eq!(repo.git(&["rev-parse", "HEAD~1"]), third);
        let backups = repo.git(&["for-each-ref", "--format=%(refname) %(objectname)", "refs/ramure/backup"]);
        assert!(backups.starts_with("refs/ramure/backup/topic-") && backups.ends_with(&on_topic));

        // Cherry-pick onto main, then revert.
        ref_op(&mut j, dir, &RefOp::Switch { name: "main".into() }).unwrap();
        let pick = HistoryOp::CherryPick { sha: on_topic.clone(), mainline: false };
        assert_eq!(history(&mut j, dir, &pick).unwrap().stopped, None);
        assert!(dir.join("b.txt").exists());
        let picked = repo.git(&["rev-parse", "HEAD"]);
        assert_eq!(history(&mut j, dir, &HistoryOp::Revert { sha: picked, mainline: false }).unwrap().stopped, None);
        assert!(!dir.join("b.txt").exists());

        // Reset: soft keeps the changes staged, hard throws them away.
        history(&mut j, dir, &HistoryOp::Reset { sha: third.clone(), mode: "soft".into() }).unwrap();
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), third);
        history(&mut j, dir, &HistoryOp::Reset { sha: first.clone(), mode: "hard".into() }).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "1\n");
        assert!(history(&mut j, dir, &HistoryOp::Reset { sha: first, mode: "harder".into() }).is_err());

        // The backups must not clutter the graph.
        let log = reading().history(&repo.at(), None).unwrap();
        assert!(log.commits.iter().all(|c| c.subject != "revert" && !c.refs.iter().any(|r| r.name.contains("ramure"))));
    }
}
