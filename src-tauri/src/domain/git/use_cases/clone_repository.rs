use std::path::Path;
use std::sync::Arc;

use super::on_repository;
use crate::git::model::address::redact;
use crate::git::model::command_log::{CommandLog, Reply, reply};
use crate::git::model::names::check_name;
use crate::git::ports::primary::CloneRepository;
use crate::git::ports::secondary::{Cloning, Found, Git, NotCloned};
use crate::shared::ports::secondary::Clock;

/// A new repository: a clone, with its progress, or a folder that becomes one.
pub struct Creating {
    pub cloning: Arc<dyn Cloning>,
    pub git: Arc<dyn Git>,
    pub clock: Arc<dyn Clock>,
}

impl Creating {
    fn attempt(&self, url: &str, dest: &str, progress: &dyn Fn(String)) -> Result<(), String> {
        check_name(url)?;
        let folder = Path::new(dest);
        if !folder.parent().is_some_and(|parent| self.cloning.look(parent).is_folder()) {
            return Err("The parent folder does not exist. Choose an existing folder.".into());
        }
        let before = self.cloning.look(folder);
        if matches!(before, Found::Folder | Found::File) {
            return Err(format!("The folder “{dest}” already exists and is not empty. Choose another folder name."));
        }
        self.cloning.run(url, folder, progress).map_err(|why| {
            // Only what this clone created is removed; one that was not started created nothing, and
            // the folder may be that of the clone in progress.
            if before == Found::Nothing && why != NotCloned::Busy {
                self.cloning.delete(folder);
            }
            match why {
                NotCloned::Busy => "A clone is already in progress. Wait for it to finish.".into(),
                NotCloned::Stopped => "Clone stopped.".into(),
                NotCloned::Failed(message) => message,
            }
        })
    }
}

impl CloneRepository for Creating {
    /// The command log shows the clone even when it is refused before git starts.
    fn clone_into(&self, url: &str, dest: &str, progress: &dyn Fn(String)) -> Reply<String> {
        let start = self.clock.now();
        let result = self.attempt(url.trim(), dest, progress);
        let command = self.cloning.command(&redact(url), dest);
        let log = CommandLog { command, ms: self.clock.since(start), ok: result.is_ok(), read: false };
        reply(result.map(|()| dest.to_string()), vec![log])
    }

    fn stop(&self) {
        self.cloning.stop();
    }

    fn init(&self, folder: &str) -> Reply<String> {
        on_repository(&*self.git, folder, |repo| {
            if !self.cloning.look(Path::new(folder)).is_folder() {
                return Err(format!("The folder “{folder}” does not exist."));
            }
            repo.init()?;
            Ok(folder.to_string())
        })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::memory::git::{MemoryCloning, MemoryGit, MemoryRepo, asked};
    use crate::memory::shared::Counter;

    const URL: &str = "https://example.org/shop.git";
    const DEST: &str = "/home/ada/shop";

    /// `/home/ada` is there, with what `found` adds.
    fn creating(found: &[(&'static str, Found)], end: Result<(), NotCloned>) -> (Creating, Arc<MemoryCloning>) {
        let found = [&[("/home/ada", Found::Folder)], found].concat();
        let cloning = Arc::new(MemoryCloning { found, end, done: Default::default() });
        let git = MemoryGit::of(MemoryRepo::default());
        (Creating { cloning: cloning.clone(), git, clock: Arc::new(Counter::default()) }, cloning)
    }

    fn failed() -> Result<(), NotCloned> {
        Err(NotCloned::Failed("fatal: repository not found".into()))
    }

    #[test]
    fn a_clone_answers_with_its_folder_and_tells_its_progress() {
        let (creating, cloning) = creating(&[], Ok(()));
        let lines = RefCell::new(Vec::new());
        let done = creating.clone_into(&format!(" {URL}\n"), DEST, &|line| lines.borrow_mut().push(line)).unwrap();
        assert_eq!(done.data, DEST);
        assert_eq!(cloning.done(), [format!("run {URL} {DEST}")]);
        assert_eq!(*lines.borrow(), ["Receiving objects: 100%"]);
        assert!(done.commands[0].ok && !done.commands[0].read);
    }

    #[test]
    fn a_password_is_given_to_git_and_not_to_the_command_log() {
        let (creating, cloning) = creating(&[], failed());
        let reply = creating.clone_into("https://ada:secret@example.org/shop.git", DEST, &|_| {});
        assert_eq!(asked(&reply), [format!("clone https://***@example.org/shop.git {DEST}")]);
        assert_eq!(cloning.done()[0], format!("run https://ada:secret@example.org/shop.git {DEST}"));
    }

    #[test]
    fn a_clone_never_goes_over_what_is_there() {
        for there in [Found::Folder, Found::File] {
            let (creating, cloning) = creating(&[(DEST, there)], Ok(()));
            let refused = creating.clone_into(URL, DEST, &|_| {}).unwrap_err();
            assert_eq!(refused.message, format!("The folder “{DEST}” already exists and is not empty. Choose another folder name."));
            assert!(cloning.done().is_empty());
            assert!(!refused.commands[0].ok, "the command log shows it");
        }
        let (creating, cloning) = creating(&[], Ok(()));
        let nowhere = creating.clone_into(URL, "/nowhere/shop", &|_| {}).unwrap_err();
        assert_eq!(nowhere.message, "The parent folder does not exist. Choose an existing folder.");
        assert!(creating.clone_into("--upload-pack=x", DEST, &|_| {}).is_err());
        assert!(cloning.done().is_empty());
    }

    #[test]
    fn a_clone_that_fails_only_deletes_what_it_created() {
        let after = |found: &[(&'static str, Found)], end| {
            let (creating, cloning) = creating(found, end);
            let message = creating.clone_into(URL, DEST, &|_| {}).unwrap_err().message;
            (message, cloning.done().contains(&format!("delete {DEST}")))
        };
        assert_eq!(after(&[], failed()), ("fatal: repository not found".into(), true));
        assert_eq!(after(&[], Err(NotCloned::Stopped)), ("Clone stopped.".into(), true));
        // The folder was there, empty: it stays.
        assert!(!after(&[(DEST, Found::EmptyFolder)], failed()).1);
        // The folder may be the one that the clone in progress is filling.
        assert_eq!(after(&[], Err(NotCloned::Busy)), ("A clone is already in progress. Wait for it to finish.".into(), false));
    }

    #[test]
    fn only_a_folder_that_exists_becomes_a_repository() {
        let (creating, _) = creating(&[("/home/ada/empty", Found::EmptyFolder), ("/home/ada/notes.md", Found::File)], Ok(()));
        for folder in ["/home/ada", "/home/ada/empty"] {
            let done = creating.init(folder);
            assert_eq!(asked(&done), ["init"]);
            assert_eq!(done.unwrap().data, folder);
        }
        for folder in ["/home/ada/missing", "/home/ada/notes.md"] {
            let refused = creating.init(folder);
            assert!(asked(&refused).is_empty());
            assert_eq!(refused.unwrap_err().message, format!("The folder “{folder}” does not exist."));
        }
    }
}
