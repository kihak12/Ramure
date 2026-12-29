//! Ending a program together with those it started, on Linux: a session holds them all.

use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};

// Declared by the C library, which the standard library is already linked to.
unsafe extern "C" {
    safe fn setsid() -> i32;
    safe fn kill(pid: i32, signal: i32) -> i32;
}

const SIGKILL: i32 = 9;

/// Has `cmd` start in a session of its own, which what it starts joins.
///
/// A process group alone would be enough to end them. But when Ramure was started from a terminal,
/// `ssh` would then be suspended as it asks there whether to trust a server, and the clone would
/// wait without a word. Out of the session of the terminal, it fails and says why.
pub fn apart(cmd: &mut Command) {
    let start = || if setsid() == -1 { Err(io::Error::last_os_error()) } else { Ok(()) };
    // SAFETY: between the fork and the program, only `setsid` is called, which is allowed there.
    unsafe { cmd.pre_exec(start) };
}

/// Ends `child`, started `apart` and not waited for yet, and what it started.
pub fn end(child: &Child) {
    // The first process of a session gives its number to the group, and a negative one names it.
    kill(-(child.id() as i32), SIGKILL);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_started_apart_leads_its_session() {
        // In `/proc/self/stat`: the process, then its session.
        let mut cmd = Command::new("cut");
        cmd.args(["-d", " ", "-f", "1,6", "/proc/self/stat"]);
        let told = |cmd: &mut Command| {
            let out = String::from_utf8(cmd.output().unwrap().stdout).unwrap();
            let (process, session) = out.trim().split_once(' ').unwrap();
            process == session
        };
        assert!(!told(&mut cmd));
        apart(&mut cmd);
        assert!(told(&mut cmd));
    }
}
