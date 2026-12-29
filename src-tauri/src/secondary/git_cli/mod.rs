//! Git, as the program installed on the machine: its arguments, its output and its messages. What is
//! read of a repository, and what it means, is in the domain.

mod branching;
#[cfg(test)]
mod cleanup;
pub mod cloning;
mod conflicts;
#[cfg(test)]
mod frozen;
mod history;
#[cfg(windows)]
mod job;
mod operations;
mod refs;
mod remotes;
mod replaying;
mod restoring;
mod run;
#[cfg(test)]
pub mod scratch;
#[cfg(unix)]
mod session;
pub mod shell;
mod staging;
mod working_tree;

use std::cell::{OnceCell, RefCell};
use std::path::{Path, PathBuf};
use std::process::Output;

use ramure_domain::git::model::changes::Diff;
use ramure_domain::git::model::command_log::CommandLog;
use ramure_domain::git::model::operations::Operation;
use ramure_domain::git::ports::secondary::{Git, Repository};

use run::{Opts, quiet, report, run as unlogged, step, step_capped, step_with, text, utf8};

/// Beyond this, the diff is cut: the interface would not show more anyway.
const MAX_DIFF_BYTES: usize = 1_000_000;

#[derive(Default)]
pub struct GitCli {
    /// What replaces the list of a rebase with the file it is given; none for Ramure itself, which
    /// the tests are not.
    pub sequence_editor: Option<&'static str>,
}

impl Git for GitCli {
    fn open(&self, folder: &str) -> Box<dyn Repository> {
        let GitCli { sequence_editor } = *self;
        Box::new(Repo { dir: folder.into(), sequence_editor, log: RefCell::default(), has_head: OnceCell::new() })
    }
}

/// A folder to run git in, and what was run there.
struct Repo {
    dir: PathBuf,
    sequence_editor: Option<&'static str>,
    log: RefCell<Vec<CommandLog>>,
    /// Whether HEAD has a commit: some commands fail when it is named and has none. Read once.
    has_head: OnceCell<bool>,
}

impl Repository for Repo {
    fn commands(&self) -> Vec<CommandLog> {
        self.log.borrow().clone()
    }

    fn init(&self) -> Result<(), String> {
        self.step(&["init"]).map(drop)
    }
}

impl Repo {
    fn step(&self, args: &[&str]) -> Result<Vec<u8>, String> {
        step(&mut self.log.borrow_mut(), &self.dir, args)
    }

    fn step_with(&self, args: &[&str], opts: Opts) -> Result<Output, String> {
        step_with(&mut self.log.borrow_mut(), &self.dir, args, opts)
    }

    /// Runs a git command, and returns what it wrote.
    fn say(&self, args: &[&str]) -> Result<String, String> {
        self.step_with(args, Opts::default()).map(|out| report(&out))
    }

    /// Runs a git command that reads `input`, a message or a patch: no length limit, no escaping.
    fn feed(&self, args: &[&str], input: &str) -> Result<String, String> {
        self.step_with(args, Opts { input: Some(input.as_bytes()), ..Opts::default() }).map(|out| report(&out))
    }

    /// Runs a git command that writes a diff, and reads it up to `MAX_DIFF_BYTES`: git is stopped
    /// beyond.
    fn diff(&self, args: &[&str], opts: Opts) -> Result<Diff, String> {
        let (raw, truncated) = step_capped(&mut self.log.borrow_mut(), &self.dir, args, opts, MAX_DIFF_BYTES)?;
        Ok(Diff { text: utf8(&raw), truncated })
    }

    fn has_head(&self) -> bool {
        *self.has_head.get_or_init(|| quiet(&self.dir, &["rev-parse", "--verify", "-q", "HEAD"]).is_some())
    }
}

fn git_dir(repo: &Path) -> Option<PathBuf> {
    unlogged(repo, &["rev-parse", "--absolute-git-dir"]).ok().map(|out| PathBuf::from(text(&out)))
}

/// Operation in progress in the repository, from the files that git leaves in `.git`.
fn operation(repo: &Path) -> Option<Operation> {
    let dir = git_dir(repo)?;
    // A rebase stopped on a commit also leaves CHERRY_PICK_HEAD: it is tested first.
    if dir.join("rebase-merge").is_dir() || dir.join("rebase-apply").is_dir() {
        Some(Operation::Rebase)
    } else if dir.join("CHERRY_PICK_HEAD").exists() {
        Some(Operation::CherryPick)
    } else if dir.join("REVERT_HEAD").exists() {
        Some(Operation::Revert)
    } else if dir.join("MERGE_HEAD").exists() {
        Some(Operation::Merge)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use ramure_domain::git::ports::primary::ReadRepository;

    use super::run::ms;
    use super::scratch::reading;

    /// Measures a real repository: `RAMURE_TEST_REPO=/path cargo test real_repo -- --nocapture`.
    #[test]
    fn real_repo_loads() {
        let Ok(path) = std::env::var("RAMURE_TEST_REPO") else { return };
        let limit = std::env::var("RAMURE_TEST_LIMIT").ok().and_then(|v| v.parse().ok());
        let start = Instant::now();
        let result = reading().history(&path, limit).expect("loading the repository");
        println!(
            "{}: {} commits, {} lanes, truncated = {}, WIP = {} files",
            result.name,
            result.commits.len(),
            result.max_lanes,
            result.truncated,
            result.wip_files
        );
        println!(
            "git {:.0} ms, parse {:.0} ms, lanes {:.0} ms, total {:.0} ms",
            result.timings.git_ms,
            result.timings.parse_ms,
            result.timings.layout_ms,
            ms(start)
        );
        let json = serde_json::to_string(&result).unwrap();
        println!("IPC payload: {:.1} MB", json.len() as f64 / 1_048_576.0);
        // `RAMURE_TEST_DUMP=file.json`: writes the reply, to test the interface outside Tauri.
        if let Ok(dump) = std::env::var("RAMURE_TEST_DUMP") {
            std::fs::write(dump, &json).expect("writing the test file");
        }
        assert!(!result.commits.is_empty());
    }
}
