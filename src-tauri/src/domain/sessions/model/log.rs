//! The log of a session: what was shown, as readable text.
//!
//! Only what is shown is written; what the user types is never recorded on its own, so a password
//! typed without echo does not appear in it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::render::Render;

/// What it takes to open or resume a log.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalOpen {
    pub path: String,
    /// First line of a new file: "Log of test-server, started Nov 11, 2026 at 11:05 PM".
    pub header: String,
    /// A line to write before what follows: the resumption after a reconnection.
    pub note: Option<String>,
    /// What the terminal showed already, when the log starts during a session.
    pub backlog: Option<String>,
}

/// The text of a log, as its session goes.
pub struct Transcript {
    render: Render,
}

impl Transcript {
    /// Starts a log, or resumes it. Also what comes first in the file; `new`: nothing was ever
    /// written there.
    pub fn begin(open: &JournalOpen, new: bool) -> (Self, String) {
        let mut render = Render::default();
        let mut head = String::new();
        if new {
            head.push_str(&format!("{}\n\n", open.header));
        }
        if let Some(note) = &open.note {
            head.push_str(&format!("\n{note}\n\n"));
        }
        if let Some(backlog) = open.backlog.as_deref().filter(|b| !b.trim().is_empty()) {
            // The last line shown is often the prompt: it stays open, and what is typed next
            // continues it, as on the screen.
            let mut lines: Vec<&str> = backlog.trim_end_matches('\n').split('\n').collect();
            let last = lines.pop().unwrap_or_default();
            for line in lines {
                head.push_str(line.trim_end());
                head.push('\n');
            }
            render.resume(last);
        }
        (Transcript { render }, head)
    }

    /// The lines that `bytes`, just shown, finish.
    pub fn add(&mut self, bytes: &[u8]) -> String {
        self.render.feed(bytes).into_iter().map(|line| line + "\n").collect()
    }

    /// The current line, even unfinished, such as a prompt: the last of the log.
    pub fn end(self) -> String {
        self.render.unfinished().map(|line| line + "\n").unwrap_or_default()
    }
}

/// The default log folder, in view: `Documents/Ramure/Logs`, or `Ramure/Logs` in the home folder
/// when the system has no Documents folder.
pub fn default_folder(documents: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    documents.or(home).map(|base| base.join("Ramure").join("Logs"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(note: Option<&str>, backlog: Option<&str>) -> JournalOpen {
        JournalOpen { path: "/logs/web.log".into(), header: "Log of web".into(), note: note.map(String::from), backlog: backlog.map(String::from) }
    }

    #[test]
    fn a_new_file_starts_with_its_title_and_a_resumed_one_with_a_note() {
        assert_eq!(Transcript::begin(&asked(None, None), true).1, "Log of web\n\n");
        assert_eq!(Transcript::begin(&asked(Some("resumed"), None), false).1, "\nresumed\n\n");
        // The file was deleted meanwhile: its title comes back too.
        assert_eq!(Transcript::begin(&asked(Some("resumed"), None), true).1, "Log of web\n\n\nresumed\n\n");
        assert_eq!(Transcript::begin(&asked(None, Some(" \n ")), false).1, "");
    }

    #[test]
    fn what_is_typed_next_continues_the_prompt_already_shown() {
        let (mut log, head) = Transcript::begin(&asked(None, Some("$ uptime  \n 3 days\n$ ")), false);
        assert_eq!(head, "$ uptime\n 3 days\n");
        assert_eq!(log.add(b"ls\r\nnotes.txt\r\n$ "), "$ ls\nnotes.txt\n");
        assert_eq!(log.add(b"exi"), "");
        assert_eq!(log.end(), "$ exi\n");
        assert_eq!(Transcript::begin(&asked(None, None), false).0.end(), "");
    }

    #[test]
    fn the_default_folder_is_in_view() {
        let docs = Path::new("/home/me/Documents");
        assert_eq!(default_folder(Some(docs), None).unwrap(), Path::new("/home/me/Documents/Ramure/Logs"));
        assert_eq!(default_folder(None, Some(Path::new("/home/me"))).unwrap(), Path::new("/home/me/Ramure/Logs"));
        assert_eq!(default_folder(None, None), None);
    }
}
