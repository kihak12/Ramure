//! Clones, with their progress and their cancellation.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use ramure_domain::git::ports::secondary::{Cloning, Found, NotCloned};

use super::run::{command, text};

/// The clone in progress, if there is one. One at a time.
#[derive(Default)]
pub struct Clones {
    running: Mutex<Option<Child>>,
    stopped: AtomicBool,
}

fn failed(message: impl Into<String>) -> NotCloned {
    NotCloned::Failed(message.into())
}

fn unavailable<E>(_: E) -> NotCloned {
    failed("The clone state is unavailable. Restart Ramure.")
}

impl Cloning for Clones {
    fn command(&self, url: &str, dest: &str) -> String {
        format!("git clone --progress -- {url} {dest}")
    }

    fn look(&self, path: &Path) -> Found {
        if !path.exists() {
            Found::Nothing
        } else if !path.is_dir() {
            Found::File
        } else if fs::read_dir(path).map(|mut entries| entries.next().is_some()).unwrap_or(true) {
            Found::Folder
        } else {
            Found::EmptyFolder
        }
    }

    fn run(&self, url: &str, dest: &Path, progress: &dyn Fn(String)) -> Result<(), NotCloned> {
        let mut slot = self.running.lock().map_err(unavailable)?;
        if slot.is_some() {
            return Err(NotCloned::Busy);
        }
        let mut cmd = command();
        // `--`: the URL and the folder cannot be taken for options.
        cmd.args(["clone", "--progress", "--", url])
            .arg(dest)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        if let Some(parent) = dest.parent() {
            cmd.current_dir(parent);
        }
        let mut child = cmd.spawn().map_err(|e| failed(format!("Could not start git: {e}. Check that git is installed.")))?;
        let mut stderr = child.stderr.take().ok_or_else(|| failed("The output of git is unavailable. Try again."))?;
        self.stopped.store(false, Ordering::SeqCst);
        *slot = Some(child);
        drop(slot);

        // git rewrites its progress line with carriage returns: each fragment is a state.
        let mut tail: Vec<String> = Vec::new();
        let mut pending: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 4096];
        let mut emit = |bytes: &[u8]| {
            let line = text(bytes);
            if line.is_empty() {
                return;
            }
            // Progress lines (“Receiving objects: 42%”) are not used as the error message.
            if !line.contains('%') {
                tail.push(line.clone());
                if tail.len() > 12 {
                    tail.remove(0);
                }
            }
            progress(line);
        };
        loop {
            match stderr.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    for &byte in &chunk[..n] {
                        if byte == b'\r' || byte == b'\n' {
                            emit(&pending);
                            pending.clear();
                        } else {
                            pending.push(byte);
                        }
                    }
                }
            }
        }
        emit(&pending);

        let child = self.running.lock().map_err(unavailable)?.take();
        let success = child.and_then(|mut c| c.wait().ok()).is_some_and(|status| status.success());
        if success {
            Ok(())
        } else if self.stopped.load(Ordering::SeqCst) {
            Err(NotCloned::Stopped)
        } else if tail.is_empty() {
            Err(failed("The clone failed."))
        } else {
            Err(failed(tail.join("\n")))
        }
    }

    fn stop(&self) {
        if let Ok(mut slot) = self.running.lock() {
            if let Some(child) = slot.as_mut() {
                self.stopped.store(true, Ordering::SeqCst);
                let _ = child.kill();
            }
        }
    }

    fn delete(&self, folder: &Path) {
        let _ = fs::remove_dir_all(folder);
    }
}

#[cfg(test)]
mod tests {
    use crate::secondary::git_cli::scratch::{Scratch, creating};
    use ramure_domain::git::ports::primary::CloneRepository;
    use std::sync::Mutex;

    #[test]
    fn clone_reports_progress_and_cleans_up_after_a_failure() {
        let origin = Scratch::new("clone-origin");
        origin.commit("a.txt", "one\n", "init");

        let parent = Scratch::new("clone-dest");
        let git = creating();
        let clone = |url: &str, name: &str| git.clone_into(url, &format!("{}/{name}", parent.at()), &|_| {}).map_err(|failed| failed.message);
        let lines = Mutex::new(Vec::new());
        let dest = parent.0.join("copy");
        let done = git.clone_into(&origin.at(), dest.to_str().unwrap(), &|line| lines.lock().unwrap().push(line)).unwrap();
        assert_eq!(done.data, dest.to_str().unwrap());
        assert!(dest.join("a.txt").exists());
        assert!(lines.lock().unwrap().iter().any(|l| l.starts_with("Cloning into")));

        // Destination taken: refused, with nothing touched.
        assert!(clone(&origin.at(), "copy").unwrap_err().contains("is not empty"));
        assert!(clone(&origin.at(), "copy/a.txt").unwrap_err().contains("is not empty"));
        assert!(dest.join("a.txt").exists());

        // Missing source: the message of git comes back, and the folder created goes away. One that
        // was there, empty, stays.
        let absent = format!("{}/absent", parent.at());
        assert!(clone(&absent, "nothing").unwrap_err().contains("absent"));
        assert!(!parent.0.join("nothing").exists());
        std::fs::create_dir(parent.0.join("empty")).unwrap();
        assert!(clone(&absent, "empty").is_err());
        assert!(parent.0.join("empty").is_dir());

        assert!(clone("--upload-pack=x", "nothing").is_err());
        assert!(clone(&origin.at(), "missing/copy").unwrap_err().contains("parent folder does not exist"));
        git.stop(); // no clone in progress: no effect
        assert!(clone(&origin.at(), "again").is_ok());
    }

    /// The server takes the connection and does not answer: the clone waits for it.
    #[test]
    fn a_clone_in_progress_is_the_only_one_and_can_be_stopped() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("git://{}/shop.git", server.local_addr().unwrap());
        let parent = Scratch::new("clone-stop");
        let dest = |name: &str| format!("{}/{name}", parent.at());
        let git = creating();
        std::thread::scope(|scope| {
            let clone = scope.spawn(|| git.clone_into(&url, &dest("copy"), &|_| {}));
            let connection = server.accept().unwrap();
            let second = git.clone_into(&url, &dest("second"), &|_| {});
            assert_eq!(second.unwrap_err().message, "A clone is already in progress. Wait for it to finish.");
            git.stop();
            // On Windows, the git of the PATH can be a launcher: the one behind it only ends with
            // its connection.
            drop(connection);
            assert_eq!(clone.join().unwrap().unwrap_err().message, "Clone stopped.");
        });
        assert!(!parent.0.join("copy").exists() && !parent.0.join("second").exists());
    }
}
