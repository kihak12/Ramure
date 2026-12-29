//! Clones, with their progress and their cancellation.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use ramure_domain::git::ports::secondary::{Cloning, Found, NotCloned};

#[cfg(windows)]
use super::job::Job;
use super::run::{command, text};
#[cfg(unix)]
use super::session;

/// The clone in progress, if there is one. One at a time.
#[derive(Default)]
pub struct Clones {
    running: Mutex<Option<Running>>,
    stopped: AtomicBool,
}

/// The git that clones.
struct Running {
    git: Child,
    /// With the programs it starts: the real git when this one is only its launcher, then
    /// `git-remote-https` or `ssh`. `None` when Windows refused: git is then ended alone. Elsewhere,
    /// they are the session that git leads.
    #[cfg(windows)]
    job: Option<Job>,
}

impl Running {
    fn new(git: Child) -> Self {
        Self {
            #[cfg(windows)]
            job: Job::of(&git).inspect_err(|e| log::warn!("The clone may go on after being stopped: {e}")).ok(),
            git,
        }
    }

    fn end(&mut self) {
        #[cfg(windows)]
        if let Some(job) = &self.job {
            job.end();
        }
        #[cfg(unix)]
        session::end(&self.git);
        let _ = self.git.kill();
    }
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
        #[cfg(unix)]
        session::apart(&mut cmd);
        let mut git = cmd.spawn().map_err(|e| failed(format!("Could not start git: {e}. Check that git is installed.")))?;
        let mut stderr = git.stderr.take().ok_or_else(|| failed("The output of git is unavailable. Try again."))?;
        self.stopped.store(false, Ordering::SeqCst);
        *slot = Some(Running::new(git));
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

        let running = self.running.lock().map_err(unavailable)?.take();
        let success = running.and_then(|mut r| r.git.wait().ok()).is_some_and(|status| status.success());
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
            if let Some(running) = slot.as_mut() {
                self.stopped.store(true, Ordering::SeqCst);
                running.end();
            }
        }
    }

    fn delete(&self, folder: &Path) {
        let _ = fs::remove_dir_all(folder);
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::sync::{Mutex, mpsc};
    use std::time::Duration;
    #[cfg(windows)]
    use std::{path::Path, process::Command};

    use ramure_domain::git::ports::primary::CloneRepository;

    #[cfg(windows)]
    use crate::secondary::git_cli::run::{quiet, text};
    use crate::secondary::git_cli::scratch::{Scratch, creating};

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

    /// Clones from a server that takes the connection and never answers, then stops the clone: only
    /// its end can free what waits for it here.
    fn stop_a_clone_from(scheme: &str) {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("{scheme}://{}/shop.git", server.local_addr().unwrap());
        let parent = Scratch::new(&format!("clone-stop-{scheme}"));
        let dest = |name: &str| format!("{}/{name}", parent.at());
        let git = creating();
        let (end, ended) = mpsc::channel();
        std::thread::scope(|scope| {
            scope.spawn(|| end.send(git.clone_into(&url, &dest("copy"), &|_| {})));
            // Kept open until the clone has ended. A failure below closes it, and git then ends.
            let _connection = server.accept().unwrap();
            let second = git.clone_into(&url, &dest("second"), &|_| {});
            assert_eq!(second.unwrap_err().message, "A clone is already in progress. Wait for it to finish.");
            git.stop();
            let clone = ended.recv_timeout(Duration::from_secs(10)).expect("git goes on after being stopped");
            assert_eq!(clone.unwrap_err().message, "Clone stopped.");
        });
        assert!(!parent.0.join("copy").exists() && !parent.0.join("second").exists());
    }

    #[test]
    fn a_clone_in_progress_is_the_only_one_and_can_be_stopped() {
        stop_a_clone_from("git");
    }

    /// Over HTTP and SSH, another program holds the connection: `git-remote-http`, `ssh`.
    #[test]
    fn the_programs_that_git_starts_stop_with_it() {
        stop_a_clone_from("http");
        stop_a_clone_from("ssh");
    }

    /// The git that the installer of Git for Windows puts in the `PATH` only starts the real one. The
    /// two tests above run again with it, in a process of their own: the `PATH` is that of a process.
    #[cfg(windows)]
    #[test]
    fn the_git_behind_the_launcher_of_windows_stops_too() {
        use std::env;

        let core = quiet(Path::new("."), &["--exec-path"]).unwrap();
        let launcher = Path::new(&core).ancestors().nth(3).unwrap().join("cmd");
        assert!(launcher.join("git.exe").is_file(), "no launcher in {}", launcher.display());
        let folders = env::split_paths(&env::var_os("PATH").unwrap()).collect::<Vec<_>>();
        let path = env::join_paths([launcher].into_iter().chain(folders)).unwrap();
        let tests = ["a_clone_in_progress_is_the_only_one_and_can_be_stopped", "the_programs_that_git_starts_stop_with_it"];
        let run = Command::new(env::current_exe().unwrap()).args(tests).env("PATH", path).output().unwrap();
        let said = text(&run.stdout);
        assert!(run.status.success() && said.contains("2 passed"), "{said}");
    }
}
