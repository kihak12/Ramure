//! The `PATH` of the user's login shell, for the programs that git starts: hooks, filters such as
//! git-lfs, credential helpers. Started from the desktop, Ramure has the `PATH` of the session;
//! the version managers (nvm, fnm, volta, asdf…) add theirs in `~/.bashrc` or `~/.zshrc`, which
//! only a shell reads. A hook that needs their Node would find that of the system.
//!
//! On Windows, a program started from the desktop has the `PATH` of the user: nothing is read.

use std::ffi::OsString;
use std::sync::OnceLock;
#[cfg(unix)]
use std::time::Duration;

/// The `PATH` of the login shell, once read; `None` where Ramure keeps the one it was given.
static PATH: OnceLock<Option<OsString>> = OnceLock::new();

/// How long the shell may take to answer: past it, Ramure keeps its own `PATH`.
#[cfg(unix)]
const WAIT: Duration = Duration::from_secs(5);

/// What the shell prints before and after its environment, so that what it prints on its own
/// (a greeting, a message of the day) is not read.
const MARK: &str = "__RAMURE_ENV__";

/// Asks the shell for its `PATH`, apart: nothing waits for the answer.
pub fn start() {
    std::thread::spawn(|| {
        PATH.get_or_init(read);
    });
}

/// The `PATH` to give to `git`, once the shell has answered; until then, and where it did not,
/// `None`: git runs with the `PATH` Ramure was given.
pub fn path() -> Option<&'static OsString> {
    PATH.get().and_then(Option::as_ref)
}

#[cfg(unix)]
fn read() -> Option<OsString> {
    use std::io::IsTerminal;
    // Started from a terminal, Ramure already has the `PATH` of the shell.
    if std::io::stdin().is_terminal() {
        return None;
    }
    let shell = std::env::var_os("SHELL").filter(|shell| !shell.is_empty())?;
    let found = ask(&shell, WAIT);
    if found.is_none() {
        log::warn!("the PATH of {} could not be read: git keeps that of Ramure", shell.to_string_lossy());
    }
    found
}

#[cfg(not(unix))]
fn read() -> Option<OsString> {
    None
}

/// Runs `shell` as a login shell that reads the files of an interactive one, and returns the
/// `PATH` it prints; `None` when it fails, prints none, or takes longer than `wait`.
#[cfg(unix)]
fn ask(shell: &std::ffi::OsStr, wait: Duration) -> Option<OsString> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::sync::mpsc;

    let script = format!("echo {MARK}; env; echo {MARK}");
    let mut child = Command::new(shell)
        .args(["-i", "-l", "-c", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = stdout.read_to_end(&mut out);
        let _ = send.send(out);
    });
    match receive.recv_timeout(wait) {
        Ok(out) => {
            let status = child.wait().ok()?;
            if !status.success() {
                return None;
            }
            parse(&String::from_utf8_lossy(&out))
        }
        Err(_) => {
            // A shell that waits for something, or that starts another program in its place.
            let _ = child.kill();
            let _ = child.wait();
            None
        }
    }
}

/// The value of `PATH` between the two marks of `out`; `None` when they or it are missing.
fn parse(out: &str) -> Option<OsString> {
    let start = out.find(MARK)? + MARK.len();
    let end = start + out[start..].find(MARK)?;
    out[start..end]
        .lines()
        .find_map(|line| line.strip_prefix("PATH="))
        .filter(|path| !path.is_empty())
        .map(OsString::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_path_between_the_marks() {
        let out = format!("Welcome!\nPATH=/not/this\n{MARK}\nHOME=/home/a\nPATH=/home/a/.nvm/bin:/usr/bin\nSHLVL=1\n{MARK}\nBye\n");
        assert_eq!(parse(&out), Some(OsString::from("/home/a/.nvm/bin:/usr/bin")));
    }

    #[test]
    fn nothing_without_both_marks_or_a_path() {
        assert_eq!(parse("PATH=/usr/bin\n"), None);
        assert_eq!(parse(&format!("{MARK}\nPATH=/usr/bin\n")), None);
        assert_eq!(parse(&format!("{MARK}\nHOME=/home/a\n{MARK}\n")), None);
        assert_eq!(parse(&format!("{MARK}\nPATH=\n{MARK}\n")), None);
    }

    #[cfg(unix)]
    mod unix {
        use super::super::*;
        use std::os::unix::fs::PermissionsExt;
        use std::path::PathBuf;
        use std::time::Instant;

        /// A shell of its own, in a folder of its own: `body` is what it runs.
        fn shell(name: &str, body: &str) -> PathBuf {
            let dir = std::env::temp_dir().join(format!("ramure-shell-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("shell");
            std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path
        }

        #[test]
        fn reads_the_path_that_the_shell_gives() {
            // As a profile would: a PATH of its own, and a greeting around the environment.
            let shell = shell("gives", "echo Welcome\nPATH=/opt/node/bin:/usr/bin; export PATH\nshift 3\nexec /bin/sh -c \"$1\"");
            let found = ask(shell.as_os_str(), Duration::from_secs(5));
            assert_eq!(found, Some(OsString::from("/opt/node/bin:/usr/bin")));
        }

        #[test]
        fn nothing_from_a_shell_that_fails() {
            let shell = shell("fails", "echo Broken\nexit 1");
            assert_eq!(ask(shell.as_os_str(), Duration::from_secs(5)), None);
        }

        #[test]
        fn nothing_from_a_shell_that_does_not_answer_in_time() {
            let shell = shell("waits", "exec sleep 30");
            let began = Instant::now();
            assert_eq!(ask(shell.as_os_str(), Duration::from_millis(300)), None);
            assert!(began.elapsed() < Duration::from_secs(5), "it waited {:?}", began.elapsed());
        }

        #[test]
        fn nothing_from_a_shell_that_is_not_there() {
            assert_eq!(ask(std::ffi::OsStr::new("/nowhere/shell"), Duration::from_secs(5)), None);
        }
    }
}
