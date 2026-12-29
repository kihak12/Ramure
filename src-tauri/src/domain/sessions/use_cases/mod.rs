//! What Ramure does with its sessions. Only `compose` names these: the others use the primary ports.

pub mod keep_session_log;
pub mod run_local_terminal;
pub mod run_ssh_session;
pub mod run_tunnels;
pub mod sign_in;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::sessions::model::log::{JournalOpen, Transcript};
use crate::sessions::ports::secondary::{LogFile, SessionLog};

/// The open logs, by the key of their session: `ssh:3`, `local:2`. What a terminal shows goes
/// through here before the interface: nothing makes the round trip.
pub struct Logs {
    files: Arc<dyn SessionLog>,
    open: Mutex<HashMap<String, Log>>,
}

struct Log {
    path: String,
    file: Box<dyn LogFile>,
    text: Transcript,
}

impl Log {
    /// Writes the current line, even unfinished (a prompt), and closes the file.
    fn close(mut self) -> String {
        let _ = self.file.add(&self.text.end());
        self.path
    }
}

impl Logs {
    pub fn new(files: Arc<dyn SessionLog>) -> Self {
        Logs { files, open: Mutex::default() }
    }

    /// Starts the log of `key`, in the place of the one it has, if any. The path of its file.
    pub fn start(&self, key: &str, open: &JournalOpen) -> Result<String, String> {
        let mut file = self.files.open(&open.path)?;
        let (text, head) = Transcript::begin(open, file.is_new());
        file.add(&head)?;
        let log = Log { path: open.path.clone(), file, text };
        let mut logs = self.open.lock().map_err(|_| "The logs are unavailable. Restart Ramure.".to_string())?;
        if let Some(previous) = logs.insert(key.to_string(), log) {
            previous.close();
        }
        Ok(open.path.clone())
    }

    /// Gives the log of `key` what the session has just shown, if there is one. A line that cannot
    /// be written does not stop the session.
    pub fn feed(&self, key: &str, bytes: &[u8]) {
        if let Ok(mut logs) = self.open.lock()
            && let Some(log) = logs.get_mut(key)
        {
            let lines = log.text.add(bytes);
            let _ = log.file.add(&lines);
        }
    }

    /// Closes the log of `key`; the path of its file, if there was one.
    pub fn stop(&self, key: &str) -> Option<String> {
        let log = self.open.lock().ok()?.remove(key)?;
        Some(log.close())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::sessions::MemoryLogs;

    fn asked(path: &str) -> JournalOpen {
        JournalOpen { path: path.into(), header: "Log of web".into(), note: None, backlog: None }
    }

    #[test]
    fn each_session_writes_in_its_own_log() {
        let files = MemoryLogs::default();
        let logs = Logs::new(Arc::new(files.clone()));
        assert_eq!(logs.start("ssh:1", &asked("web.log")), Ok("web.log".into()));
        logs.start("local:1", &asked("here.log")).unwrap();
        logs.feed("ssh:1", b"$ \x1b[1muptime\x1b[0m\r\n3 days\r\n$ ");
        logs.feed("ssh:2", b"goes nowhere\n");
        // A line is in the file as soon as it is finished, and the prompt once the log ends.
        assert_eq!(files.read("web.log"), "Log of web\n\n$ uptime\n3 days\n");
        assert_eq!(logs.stop("ssh:1").as_deref(), Some("web.log"));
        assert_eq!(files.read("web.log"), "Log of web\n\n$ uptime\n3 days\n$\n");
        assert_eq!(files.read("here.log"), "Log of web\n\n");
        // Once stopped, it takes nothing more.
        logs.feed("ssh:1", b"exit\r\n");
        assert_eq!(logs.stop("ssh:1"), None);
        assert_eq!(files.read("web.log"), "Log of web\n\n$ uptime\n3 days\n$\n");
    }

    #[test]
    fn a_new_log_closes_the_one_the_session_had() {
        let files = MemoryLogs::default();
        let logs = Logs::new(Arc::new(files.clone()));
        logs.start("ssh:1", &asked("first.log")).unwrap();
        logs.feed("ssh:1", b"$ ");
        logs.start("ssh:1", &asked("second.log")).unwrap();
        logs.feed("ssh:1", b"ls\r\n");
        assert_eq!(files.read("first.log"), "Log of web\n\n$\n");
        assert_eq!(files.read("second.log"), "Log of web\n\nls\n");
    }

    #[test]
    fn a_log_that_does_not_open_says_why_and_leaves_none() {
        let files = MemoryLogs::default();
        files.refuse("web.log: The disk is full.");
        let logs = Logs::new(Arc::new(files));
        assert_eq!(logs.start("ssh:1", &asked("web.log")), Err("web.log: The disk is full.".into()));
        assert_eq!(logs.stop("ssh:1"), None);
    }
}
