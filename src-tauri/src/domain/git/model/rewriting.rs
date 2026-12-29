//! Rewriting the history commit by commit: the interactive rebase, and the rewording of a commit.

use serde::{Deserialize, Serialize};

use super::names::check_sha;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanCommit {
    pub sha: String,
    pub subject: String,
    /// Whole message, to reword it without losing its description.
    pub message: String,
}

impl PlanCommit {
    /// `message`: as git keeps it.
    pub fn of(sha: String, message: &str) -> Self {
        let message = message.trim();
        PlanCommit { sha, subject: message.lines().next().unwrap_or("").into(), message: message.into() }
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RebasePlan {
    /// Commit to replay onto; absent if the range starts at the very first commit.
    pub base: Option<String>,
    /// Commits to replay, from the oldest to the most recent.
    pub commits: Vec<PlanCommit>,
    /// At least one commit of the range exists on a remote: a force push will be needed.
    pub pushed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoItem {
    /// `pick`, `reword`, `squash`, `fixup` or `drop`.
    pub action: String,
    pub sha: String,
    /// New message, for `reword`.
    pub message: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reworded {
    /// The new SHA of the reworded commit.
    pub sha: String,
    /// The commits after it, replayed with new SHAs.
    pub replayed: usize,
    /// It was on a remote: a force push will be needed to update it.
    pub pushed: bool,
}

/// What a rebase does with a commit it keeps.
#[derive(Clone, Debug, PartialEq)]
pub enum Replay {
    Pick,
    /// Gives it this message.
    Reword(String),
    /// Melds it into the one above, and keeps both messages.
    Squash,
    /// Melds it into the one above, without its message.
    Fixup,
}

/// Reads what the interface asks for each commit, or says why it cannot be done. Answers with the
/// commits to keep: a rebase drops the others.
pub fn replays(todo: &[TodoItem]) -> Result<Vec<(String, Replay)>, String> {
    let mut kept = Vec::new();
    for item in todo {
        check_sha(&item.sha)?;
        let replay = match item.action.as_str() {
            "drop" => continue,
            "pick" => Replay::Pick,
            "reword" => match item.message.as_deref().map(str::trim) {
                None | Some("") => return Err("A commit to reword has an empty message.".into()),
                Some(message) => Replay::Reword(message.into()),
            },
            "squash" | "fixup" if kept.is_empty() => {
                return Err("The first commit kept cannot be squashed or fixed up: there is no commit above it.".into());
            }
            "squash" => Replay::Squash,
            "fixup" => Replay::Fixup,
            other => return Err(format!("Unknown rebase action: “{other}”.")),
        };
        kept.push((item.sha.clone(), replay));
    }
    if kept.is_empty() { Err("Every commit would be dropped: use a reset instead.".into()) } else { Ok(kept) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(todo: &[(&str, Option<&str>)]) -> Result<Vec<Replay>, String> {
        let item = |(action, message): &(&str, Option<&str>)| TodoItem {
            action: action.to_string(),
            sha: "abcd1".into(),
            message: message.map(String::from),
        };
        let todo: Vec<TodoItem> = todo.iter().map(item).collect();
        replays(&todo).map(|kept| kept.into_iter().map(|(_, replay)| replay).collect())
    }

    #[test]
    fn the_subject_is_the_first_line_of_the_message() {
        let commit = PlanCommit::of("abcd1".into(), "\nAdd a page\n\nWith its style.\n\n");
        assert_eq!((commit.subject.as_str(), commit.message.as_str()), ("Add a page", "Add a page\n\nWith its style."));
        assert_eq!(PlanCommit::of("abcd1".into(), "\n").subject, "");
    }

    #[test]
    fn each_commit_is_kept_melded_or_dropped() {
        let all = read(&[("drop", None), ("reword", Some(" Said better\n")), ("pick", None), ("squash", None), ("fixup", None)]);
        assert_eq!(all.unwrap(), [Replay::Reword("Said better".into()), Replay::Pick, Replay::Squash, Replay::Fixup]);
    }

    #[test]
    fn what_cannot_be_replayed_is_refused() {
        // A dropped commit is not one to meld into.
        for todo in [[("squash", None), ("pick", None)], [("drop", None), ("fixup", None)]] {
            assert_eq!(read(&todo).unwrap_err(), "The first commit kept cannot be squashed or fixed up: there is no commit above it.");
        }
        assert_eq!(read(&[("reword", Some(" \n"))]).unwrap_err(), "A commit to reword has an empty message.");
        assert_eq!(read(&[("reword", None)]).unwrap_err(), "A commit to reword has an empty message.");
        assert_eq!(read(&[("edit", None)]).unwrap_err(), "Unknown rebase action: “edit”.");
        assert_eq!(read(&[("drop", None)]).unwrap_err(), "Every commit would be dropped: use a reset instead.");
        assert_eq!(read(&[]).unwrap_err(), "Every commit would be dropped: use a reset instead.");
        let option = TodoItem { action: "pick".into(), sha: "--exec".into(), message: None };
        assert!(replays(&[option]).unwrap_err().contains("Invalid commit SHA"));
    }
}
