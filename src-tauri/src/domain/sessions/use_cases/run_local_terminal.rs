use std::collections::HashMap;
use std::io::Read;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use super::Logs;
use crate::sessions::model::local_terminal::{Closed, Opened};
use crate::sessions::model::log::JournalOpen;
use crate::sessions::model::terminal::Size;
use crate::sessions::ports::primary::{RunLocalTerminal, Show};
use crate::sessions::ports::secondary::{LocalShell, LocalTerminal, ShellProcess, StartedShell};
use crate::shared::model::user::User;

pub struct LocalTerminals {
    shell: Arc<dyn LocalShell>,
    logs: Arc<Logs>,
    user: User,
    terminals: Mutex<HashMap<u32, Box<dyn LocalTerminal>>>,
    /// What `relay` has still to read, and what `until_closed` has still to wait for. They are apart
    /// from the terminal: a shell may end before it was read.
    outputs: Mutex<HashMap<u32, Box<dyn Read + Send>>>,
    processes: Mutex<HashMap<u32, Box<dyn ShellProcess>>>,
    next_id: AtomicU32,
}

const UNAVAILABLE: &str = "The terminals are unavailable. Restart Ramure.";

/// Under which name the log of a terminal is known.
fn log_key(id: u32) -> String {
    format!("local:{id}")
}

fn keep<T>(all: &Mutex<HashMap<u32, T>>, id: u32, kept: T) -> Result<(), String> {
    all.lock().map_err(|_| UNAVAILABLE.to_string())?.insert(id, kept);
    Ok(())
}

fn take<T>(all: &Mutex<HashMap<u32, T>>, id: u32) -> Option<T> {
    all.lock().ok()?.remove(&id)
}

impl LocalTerminals {
    pub fn new(shell: Arc<dyn LocalShell>, logs: Arc<Logs>, user: User) -> Self {
        LocalTerminals {
            shell,
            logs,
            user,
            terminals: Mutex::default(),
            outputs: Mutex::default(),
            processes: Mutex::default(),
            next_id: AtomicU32::default(),
        }
    }

    fn with<T>(&self, id: u32, act: impl FnOnce(&mut dyn LocalTerminal) -> Result<T, String>) -> Result<T, String> {
        let mut terminals = self.terminals.lock().map_err(|_| UNAVAILABLE.to_string())?;
        let terminal = terminals.get_mut(&id).ok_or_else(|| "This terminal is closed.".to_string())?;
        act(terminal.as_mut())
    }
}

impl RunLocalTerminal for LocalTerminals {
    fn open(&self, cols: u16, rows: u16, cwd: Option<&str>, journal: Option<&JournalOpen>) -> Result<Opened, String> {
        let StartedShell { name, folder, terminal, output, process } = self.shell.start(Size::new(cols.into(), rows.into()), cwd)?;
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        keep(&self.terminals, id, terminal)?;
        keep(&self.outputs, id, output)?;
        keep(&self.processes, id, process)?;
        // The log opens before the first read: nothing escapes it.
        let journal_failed = journal.and_then(|open| self.logs.start(&log_key(id), open).err());
        Ok(Opened { id, shell: name, cwd: self.user.shorten(&folder), journal_failed })
    }

    fn relay(&self, id: u32, show: Show) {
        let Some(mut output) = take(&self.outputs, id) else { return };
        let key = log_key(id);
        let mut buffer = [0u8; 16 * 1024];
        while let Ok(n @ 1..) = output.read(&mut buffer) {
            self.logs.feed(&key, &buffer[..n]);
            if !show(buffer[..n].to_vec()) {
                break;
            }
        }
        self.logs.stop(&key);
    }

    fn until_closed(&self, id: u32) -> Option<Closed> {
        let end = take(&self.processes, id)?.wait();
        // Dropped once the others can be reached again: closing a terminal may take a moment.
        drop(take(&self.terminals, id));
        Some(Closed { id, exit_status: end.code, signal: end.signal })
    }

    fn write(&self, id: u32, data: &str) -> Result<(), String> {
        self.with(id, |terminal| terminal.write(data.as_bytes()))
    }

    fn resize(&self, id: u32, cols: u16, rows: u16) -> Result<(), String> {
        self.with(id, |terminal| terminal.resize(Size::new(cols.into(), rows.into())))
    }

    fn close(&self, id: u32) -> Result<(), String> {
        self.with(id, |terminal| terminal.stop())
    }

    fn busy(&self, ids: &[u32]) -> Result<Vec<Option<bool>>, String> {
        let terminals = self.terminals.lock().map_err(|_| UNAVAILABLE.to_string())?;
        Ok(ids.iter().map(|id| terminals.get(id).map_or(Some(false), |terminal| terminal.runs_a_program())).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::sessions::{MemoryLogs, MemoryShell};
    use crate::sessions::ports::secondary::ShellEnd;

    /// Ada's machine, with one shell.
    struct World {
        shell: MemoryShell,
        logs: MemoryLogs,
        terminals: LocalTerminals,
    }

    fn world() -> World {
        let (shell, logs) = (MemoryShell::default(), MemoryLogs::default());
        let user = User { name: "ada".into(), home: Some("/home/ada".into()) };
        let terminals = LocalTerminals::new(Arc::new(shell.clone()), Arc::new(Logs::new(Arc::new(logs.clone()))), user);
        World { shell, logs, terminals }
    }

    fn log(path: &str) -> JournalOpen {
        JournalOpen { path: path.into(), header: "Terminal".into(), note: None, backlog: None }
    }

    /// Keeps what a terminal shows, until `most` packets have come.
    fn screen(most: usize) -> (Show, Arc<Mutex<Vec<String>>>) {
        let shown: Arc<Mutex<Vec<String>>> = Arc::default();
        let seen = shown.clone();
        let show = move |data: Vec<u8>| {
            let mut shown = shown.lock().unwrap();
            shown.push(String::from_utf8(data).unwrap());
            shown.len() < most
        };
        (Box::new(show), seen)
    }

    #[test]
    fn a_terminal_opens_with_its_shell_and_its_folder() {
        let here = world();
        let opened = here.terminals.open(80, 0, Some("/home/ada/src"), None).unwrap();
        let cwd = here.terminals.user.shorten(std::path::Path::new("/home/ada/src"));
        assert!(cwd.starts_with('~'));
        assert_eq!(opened, Opened { id: 1, shell: "sh".into(), cwd, journal_failed: None });
        assert_eq!(here.shell.asked(), ["start 80x2 in /home/ada/src"]);
        here.shell.refuse("sh could not start.");
        assert_eq!(here.terminals.open(80, 24, None, None), Err("sh could not start.".into()));
    }

    #[test]
    fn what_a_terminal_shows_goes_to_its_log_and_to_the_screen() {
        let here = world();
        let opened = here.terminals.open(80, 24, None, Some(&log("here.log"))).unwrap();
        assert_eq!(opened.journal_failed, None);
        here.shell.shows("$ ls\r\n");
        here.shell.shows("notes.txt\r\n$ ");
        here.shell.ends(ShellEnd { code: Some(0), signal: None });
        let (show, seen) = screen(usize::MAX);
        here.terminals.relay(1, show);
        assert_eq!(*seen.lock().unwrap(), ["$ ls\r\n", "notes.txt\r\n$ "]);
        // The log ends with the output, prompt included.
        assert_eq!(here.logs.read("here.log"), "Terminal\n\n$ ls\nnotes.txt\n$\n");
    }

    #[test]
    fn a_shell_that_ends_before_it_was_read_is_read_all_the_same() {
        let here = world();
        here.terminals.open(80, 24, None, None).unwrap();
        here.shell.shows("bye");
        here.shell.ends(ShellEnd { code: None, signal: Some("Killed".into()) });
        assert_eq!(here.terminals.until_closed(1), Some(Closed { id: 1, exit_status: None, signal: Some("Killed".into()) }));
        let (show, seen) = screen(usize::MAX);
        here.terminals.relay(1, show);
        assert_eq!(*seen.lock().unwrap(), ["bye"]);
        // Each only once.
        assert_eq!(here.terminals.until_closed(1), None);
    }

    #[test]
    fn a_terminal_that_nobody_looks_at_any_more_is_not_read() {
        let here = world();
        here.terminals.open(80, 24, None, Some(&log("here.log"))).unwrap();
        here.shell.shows("one\r\n");
        here.shell.shows("two\r\n");
        let (show, seen) = screen(1);
        here.terminals.relay(1, show);
        assert_eq!(*seen.lock().unwrap(), ["one\r\n"]);
        assert_eq!(here.logs.read("here.log"), "Terminal\n\none\n");
    }

    #[test]
    fn what_is_typed_reaches_the_shell_until_it_ends() {
        let here = world();
        here.terminals.open(80, 24, None, None).unwrap();
        here.terminals.write(1, "ls\r").unwrap();
        here.terminals.resize(1, 1, 40).unwrap();
        here.terminals.close(1).unwrap();
        assert_eq!(here.shell.asked(), ["start 80x24 at home", "write ls\r", "resize 2x40", "stop"]);
        // Stopping it ended it.
        assert_eq!(here.terminals.until_closed(1).unwrap().signal.as_deref(), Some("Terminated"));
        let closed = Err("This terminal is closed.".to_string());
        assert_eq!(here.terminals.write(1, "ls\r"), closed);
        assert_eq!(here.terminals.resize(1, 80, 24), closed);
        assert_eq!(here.terminals.close(1), closed);
    }

    #[test]
    fn a_closed_terminal_runs_nothing_and_an_open_one_says_what_the_system_knows() {
        let here = world();
        here.terminals.open(80, 24, None, None).unwrap();
        assert_eq!(here.terminals.busy(&[1, 7]), Ok(vec![None, Some(false)]));
        here.shell.runs_a_program(Some(true));
        assert_eq!(here.terminals.busy(&[7, 1]), Ok(vec![Some(false), Some(true)]));
    }

    #[test]
    fn a_log_that_does_not_open_does_not_stop_the_terminal() {
        let here = world();
        here.logs.refuse("here.log: The disk is full.");
        let opened = here.terminals.open(80, 24, None, Some(&log("here.log"))).unwrap();
        assert_eq!(opened.journal_failed.as_deref(), Some("here.log: The disk is full."));
        here.terminals.write(1, "ls\r").unwrap();
    }
}
