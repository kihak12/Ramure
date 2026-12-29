//! Log of a terminal session: what was shown, as readable text, in a file.
//!
//! The stream of a session (SSH or local) goes through here before the interface: nothing makes
//! the round trip. Only what is shown is written; what the user types is never recorded on its
//! own, so a password typed without echo does not appear in it. The domain makes the text
//! (`render`).

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use ramure_domain::sessions::model::render::Render;
use ramure_domain::shared::model::user::User;
use serde::Deserialize;

/// What it takes to open or resume a log.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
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

/// An open log: its file and the rendering of its stream.
pub struct Journal {
    path: PathBuf,
    file: BufWriter<File>,
    render: Render,
}

impl Journal {
    pub fn open(open: &JournalOpen) -> Result<Self, String> {
        let path = PathBuf::from(&open.path);
        let shown = path.display().to_string();
        let failed = |e: std::io::Error| format!("{shown}: {}", explain(&e));
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(failed)?;
        }
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            // A log can hold sensitive data: readable by its owner only.
            options.mode(0o600);
        }
        let file = options.open(&path).map_err(failed)?;
        let fresh = file.metadata().map(|m| m.len() == 0).unwrap_or(true);
        let mut journal = Journal { path, file: BufWriter::new(file), render: Render::default() };
        let mut head = String::new();
        if fresh {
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
            journal.render.resume(last);
        }
        journal.file.write_all(head.as_bytes()).map_err(failed)?;
        journal.file.flush().map_err(failed)?;
        Ok(journal)
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        for line in self.render.feed(bytes) {
            let _ = writeln!(self.file, "{line}");
        }
        let _ = self.file.flush();
    }

    /// Writes the current line, even unfinished (a prompt), and closes the file.
    pub fn close(mut self) -> PathBuf {
        if let Some(line) = self.render.unfinished() {
            let _ = writeln!(self.file, "{line}");
        }
        let _ = self.file.flush();
        self.path
    }
}

/// Why a log does not open, and what to do, when the cause is known; otherwise the text of the
/// system, as it is.
fn explain(e: &std::io::Error) -> String {
    use std::io::ErrorKind;
    match e.kind() {
        ErrorKind::PermissionDenied => "Access denied. Choose a folder your account can write to in the settings.".into(),
        ErrorKind::ReadOnlyFilesystem => "The disk is read-only. Choose another folder in the settings.".into(),
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "The disk is full. Free up some space, or choose another folder.".into(),
        ErrorKind::NotADirectory | ErrorKind::AlreadyExists => {
            "There is a file where the folder should be. Rename it, or choose another folder in the settings.".into()
        }
        _ => e.to_string(),
    }
}

/// The open logs, by session: `ssh:3`, `local:2`.
static JOURNALS: LazyLock<Mutex<HashMap<String, Journal>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn start(key: &str, open: &JournalOpen) -> Result<String, String> {
    let journal = Journal::open(open)?;
    let path = journal.path.display().to_string();
    let mut journals = JOURNALS.lock().map_err(|_| "The logs are unavailable. Restart Ramure.".to_string())?;
    if let Some(previous) = journals.insert(key.to_string(), journal) {
        previous.close();
    }
    Ok(path)
}

/// Gives the log of `key` what the session has just shown, if there is one.
pub fn feed(key: &str, bytes: &[u8]) {
    if let Ok(mut journals) = JOURNALS.lock() {
        if let Some(journal) = journals.get_mut(key) {
            journal.feed(bytes);
        }
    }
}

/// Closes the log of `key`; returns its path if there was one.
pub fn stop(key: &str) -> Option<String> {
    let journal = JOURNALS.lock().ok()?.remove(key)?;
    Some(journal.close().display().to_string())
}

/// The default log folder, in view: `Documents/Ramure/Logs`, or `Ramure/Logs` in the home folder
/// when the system has no Documents folder.
pub fn default_dir(documents: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    documents.or(home).map(|base| base.join("Ramure").join("Logs"))
}

/// The log folder when the setting is empty.
#[tauri::command]
pub fn journal_default_dir(app: tauri::AppHandle, user: tauri::State<'_, User>) -> Option<String> {
    use tauri::Manager;
    let documents = app.path().document_dir().ok();
    default_dir(documents.as_deref(), user.home.as_deref()).map(|dir| dir.display().to_string())
}

/// Opens the log folder in the file manager of the system, creating it if needed.
#[tauri::command]
pub fn journal_open_dir(path: String) -> Result<(), String> {
    let dir = PathBuf::from(&path);
    fs::create_dir_all(&dir).map_err(|e| format!("{path}: {e}"))?;
    crate::system::show_folder(&dir)
}

#[tauri::command]
pub fn journal_start(key: String, open: JournalOpen) -> Result<String, String> {
    start(&key, &open)
}

#[tauri::command]
pub fn journal_stop(key: String) -> Option<String> {
    stop(&key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;

    #[test]
    fn writes_a_readable_file_and_resumes_after_a_reconnection() {
        let dir = std::env::temp_dir().join(format!("ramure-journal-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("Logs").join("test-server_2026-11-11_23-05-12.log");
        let open = JournalOpen {
            path: path.display().to_string(),
            header: "Log of test-server, started Nov 11, 2026 at 11:05 PM".into(),
            note: None,
            backlog: Some("root@vm:~# uptime\n 23:05:01 up 3 days\nroot@vm:~# ".into()),
        };
        start("ssh:1", &open).unwrap();
        // What is typed after the start continues the prompt already shown.
        feed("ssh:1", b"echo \x1b[1mok\x1b[0m\r\nok\r\nroot@vm:~# ");
        feed("other", b"goes nowhere\n");
        assert!(stop("ssh:1").unwrap().ends_with(".log"));
        assert_eq!(stop("ssh:1"), None);

        // Resuming after a lost connection: the same file, a line that marks the resumption.
        let resumed = JournalOpen { note: Some("— connection lost, resumed at 11:07 PM —".into()), backlog: None, ..open };
        start("ssh:2", &resumed).unwrap();
        feed("ssh:2", b"root@vm:~# exit\r\n");
        stop("ssh:2");

        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "Log of test-server, started Nov 11, 2026 at 11:05 PM\n\n\
             root@vm:~# uptime\n 23:05:01 up 3 days\n\
             root@vm:~# echo ok\nok\nroot@vm:~#\n\
             \n— connection lost, resumed at 11:07 PM —\n\n\
             root@vm:~# exit\n"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn says_why_a_log_does_not_open() {
        let dir = std::env::temp_dir().join(format!("ramure-journal-refused-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // A file in place of the log folder.
        fs::write(dir.join("Logs"), b"").unwrap();
        let open = JournalOpen { path: dir.join("Logs").join("a.log").display().to_string(), header: "x".into(), note: None, backlog: None };
        let error = start("refused", &open).unwrap_err();
        assert!(error.contains("There is a file where the folder should be"), "{error}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_default_folder_is_in_view() {
        let docs = Path::new("/home/me/Documents");
        assert_eq!(default_dir(Some(docs), None).unwrap(), Path::new("/home/me/Documents/Ramure/Logs"));
        assert_eq!(default_dir(None, Some(Path::new("/home/me"))).unwrap(), Path::new("/home/me/Ramure/Logs"));
    }

    #[test]
    fn the_json_is_frozen() {
        frozen::received("sessions", "JournalOpen", &[
            JournalOpen { path: "/logs/web.log".into(), header: "web".into(), note: Some("Resumed.".into()), backlog: Some("$ ls\r\n".into()) },
            JournalOpen { path: "/logs/web.log".into(), header: "web".into(), note: None, backlog: None },
        ]);
    }
}
