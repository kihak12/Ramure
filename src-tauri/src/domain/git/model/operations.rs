//! Merge, rebase, cherry-pick, revert, reset: what brings commits together, or moves a branch.
//! All but the reset can stop on a conflict.

use serde::{Deserialize, Serialize, Serializer};

/// What a conflict can leave stopped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Operation {
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

impl Operation {
    /// Its name in git, in the messages, and for the interface.
    pub fn name(self) -> &'static str {
        match self {
            Operation::Merge => "merge",
            Operation::Rebase => "rebase",
            Operation::CherryPick => "cherry-pick",
            Operation::Revert => "revert",
        }
    }
}

impl Serialize for Operation {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

/// Result of an operation that can stop on a conflict.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// What git wrote.
    pub output: String,
    /// The operation left stopped: the conflicts must be resolved, then it continues, or it is
    /// aborted.
    pub stopped: Option<Operation>,
}

/// What can be asked of the history.
#[derive(Debug, Serialize, Deserialize)]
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

/// What a reset leaves as it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ResetMode {
    /// The index and the files.
    Soft,
    /// The files.
    Mixed,
    /// Nothing.
    Hard,
}

/// What to do with an operation that is stopped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Resume {
    Continue,
    /// Leaves out the commit it stopped on.
    Skip,
    Abort,
}

/// How a pull brings in the commits of the remote branch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PullMode {
    FastForward,
    Rebase,
    Merge,
}

/// Name of the backup of `branch`, taken at `now` (Unix milliseconds), before its history is
/// rewritten: `main-20231114-221320`, in universal time.
pub fn backup_name(branch: &str, now: i64) -> String {
    format!("{branch}-{}", stamp(now.div_euclid(1_000)))
}

/// `YYYYMMDD-HHMMSS` in universal time, for an instant given in Unix seconds.
fn stamp(secs: i64) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_are_utc_dates() {
        assert_eq!(stamp(0), "19700101-000000");
        assert_eq!(stamp(1_700_000_000), "20231114-221320");
        assert_eq!(stamp(951_782_400), "20000229-000000");
    }

    #[test]
    fn a_backup_bears_its_branch_and_its_date() {
        assert_eq!(backup_name("feat/x", 1_700_000_000_999), "feat/x-20231114-221320");
    }
}
