//! The files of the session logs: readable text, for their owner only.

use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::PathBuf;

use ramure_domain::sessions::ports::secondary::{LogFile, SessionLog};

pub struct LogFiles;

struct Opened {
    /// As it is shown.
    path: String,
    file: BufWriter<File>,
    new: bool,
}

impl SessionLog for LogFiles {
    fn open(&self, path: &str) -> Result<Box<dyn LogFile>, String> {
        let failed = |e: std::io::Error| format!("{path}: {}", explain(&e));
        let file = PathBuf::from(path);
        if let Some(dir) = file.parent() {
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
        let file = options.open(&file).map_err(failed)?;
        let new = file.metadata().map(|m| m.len() == 0).unwrap_or(true);
        Ok(Box::new(Opened { path: path.to_string(), file: BufWriter::new(file), new }))
    }

    fn create_folder(&self, path: &str) -> Result<(), String> {
        fs::create_dir_all(path).map_err(|e| format!("{path}: {e}"))
    }
}

impl LogFile for Opened {
    fn is_new(&self) -> bool {
        self.new
    }

    fn add(&mut self, text: &str) -> Result<(), String> {
        let written = self.file.write_all(text.as_bytes()).and_then(|()| self.file.flush());
        written.map_err(|e| format!("{}: {}", self.path, explain(&e)))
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

#[cfg(test)]
mod tests {
    use super::*;
    use ramure_domain::sessions::model::log::JournalOpen;
    use ramure_domain::sessions::use_cases::Logs;
    use std::sync::Arc;

    fn logs() -> Logs {
        Logs::new(Arc::new(LogFiles))
    }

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
        let logs = logs();
        logs.start("ssh:1", &open).unwrap();
        // What is typed after the start continues the prompt already shown.
        logs.feed("ssh:1", b"echo \x1b[1mok\x1b[0m\r\nok\r\nroot@vm:~# ");
        logs.feed("other", b"goes nowhere\n");
        assert!(logs.stop("ssh:1").unwrap().ends_with(".log"));
        assert_eq!(logs.stop("ssh:1"), None);

        // Resuming after a lost connection: the same file, a line that marks the resumption.
        let resumed = JournalOpen { note: Some("— connection lost, resumed at 11:07 PM —".into()), backlog: None, ..open };
        logs.start("ssh:2", &resumed).unwrap();
        logs.feed("ssh:2", b"root@vm:~# exit\r\n");
        logs.stop("ssh:2");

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
        let error = logs().start("refused", &open).unwrap_err();
        assert!(error.contains("There is a file where the folder should be"), "{error}");
        let _ = fs::remove_dir_all(&dir);
    }
}
