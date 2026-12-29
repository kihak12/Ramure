//! The local terminals: the shell of the user in a pseudo-terminal, which is ConPTY on Windows and
//! openpty elsewhere (crate `portable-pty`).

use std::io::Write;
use std::path::PathBuf;

use portable_pty::{Child, ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};
use ramure_domain::sessions::model::terminal::Size;
use ramure_domain::sessions::ports::secondary::{LocalShell, LocalTerminal, ShellEnd, ShellProcess, StartedShell};
use ramure_domain::shared::model::user::User;

/// The shell of this user.
pub struct Pty(pub User);

/// What is kept of an open terminal to talk to it.
struct Terminal {
    writer: Box<dyn Write + Send>,
    master: Box<dyn MasterPty + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    /// The process of the shell: used to know whether a program has taken the foreground.
    shell_pid: Option<u32>,
}

struct Process(Box<dyn Child + Send + Sync>);

/// The shell of the user: PowerShell on Windows, `$SHELL` elsewhere, `/bin/sh` for want of anything better.
fn default_shell() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from("powershell.exe")
    } else {
        std::env::var_os("SHELL").map(PathBuf::from).filter(|p| p.is_file()).unwrap_or_else(|| PathBuf::from("/bin/sh"))
    }
}

/// The short name of a shell: `/usr/bin/zsh` gives `zsh`, `powershell.exe` gives `powershell`.
fn shell_name(shell: &std::path::Path) -> String {
    shell.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| shell.display().to_string())
}

fn pty_size(size: Size) -> PtySize {
    let most = |n: u32| u16::try_from(n).unwrap_or(u16::MAX);
    PtySize { rows: most(size.rows), cols: most(size.cols), pixel_width: 0, pixel_height: 0 }
}

impl Pty {
    /// The home folder of the user.
    fn home(&self) -> Option<PathBuf> {
        self.0.home.clone().filter(|p| p.is_dir())
    }

    /// The folder to open the terminal in: `wanted` if it exists, otherwise the home folder.
    fn start_dir(&self, wanted: Option<&str>) -> PathBuf {
        wanted.map(PathBuf::from).filter(|p| p.is_dir()).or_else(|| self.home()).unwrap_or_else(|| PathBuf::from("."))
    }
}

impl LocalShell for Pty {
    fn start(&self, size: Size, cwd: Option<&str>) -> Result<StartedShell, String> {
        let pair = native_pty_system().openpty(pty_size(size)).map_err(|e| format!("The pseudo-terminal could not be opened: {e}."))?;

        let shell = default_shell();
        let folder = self.start_dir(cwd);
        let mut command = CommandBuilder::new(&shell);
        command.cwd(&folder);
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        if cfg!(windows) {
            command.arg("-NoLogo");
        }
        let child = pair.slave.spawn_command(command).map_err(|e| {
            let what = if cfg!(windows) { "Check that PowerShell is installed." } else { "Check the SHELL variable of your account." };
            format!("{} could not start: {e}. {what}", shell.display())
        })?;
        // The slave side now belongs to the shell: keeping it open would delay the end of reading.
        drop(pair.slave);

        let output = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
        let writer = pair.master.take_writer().map_err(|e| e.to_string())?;
        let (killer, shell_pid) = (child.clone_killer(), child.process_id());
        Ok(StartedShell {
            name: shell_name(&shell),
            folder,
            terminal: Box::new(Terminal { writer, master: pair.master, killer, shell_pid }),
            output,
            process: Box::new(Process(child)),
        })
    }
}

impl LocalTerminal for Terminal {
    fn write(&mut self, data: &[u8]) -> Result<(), String> {
        self.writer.write_all(data).and_then(|_| self.writer.flush()).map_err(|e| e.to_string())
    }

    fn resize(&self, size: Size) -> Result<(), String> {
        self.master.resize(pty_size(size)).map_err(|e| e.to_string())
    }

    fn stop(&mut self) -> Result<(), String> {
        self.killer.kill().map_err(|e| e.to_string())
    }

    fn runs_a_program(&self) -> Option<bool> {
        foreground_is_program(self.master.as_ref(), self.shell_pid)
    }
}

impl ShellProcess for Process {
    fn wait(&mut self) -> ShellEnd {
        let status = self.0.wait().ok();
        ShellEnd {
            code: status.as_ref().map(|status| status.exit_code()),
            signal: status.as_ref().and_then(|status| status.signal().map(str::to_string)),
        }
    }
}

/// Is a program other than the shell itself running in the foreground of the terminal?
///
/// On Unix, the pseudo-terminal says which process group is in the foreground: that of the shell
/// while it waits at its prompt, that of the program while it runs. `None` when there is no way
/// to know: ConPTY, on Windows, has no equivalent.
#[cfg(unix)]
fn foreground_is_program(master: &dyn MasterPty, shell_pid: Option<u32>) -> Option<bool> {
    let leader = master.process_group_leader()?;
    Some(i64::from(leader) != i64::from(shell_pid?))
}

#[cfg(not(unix))]
fn foreground_is_program(_master: &dyn MasterPty, _shell_pid: Option<u32>) -> Option<bool> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::io::Read;

    #[test]
    fn a_shell_is_named_by_its_file_name() {
        assert_eq!(shell_name(std::path::Path::new("/usr/bin/zsh")), "zsh");
        assert_eq!(shell_name(std::path::Path::new("powershell.exe")), "powershell");
    }

    #[test]
    fn a_missing_folder_falls_back_to_the_home_folder() {
        let home = std::env::temp_dir();
        let ada = Pty(User { name: "ada".into(), home: Some(home.clone()) });
        assert_eq!(ada.start_dir(Some("/this/folder/does/not/exist")), home);
        assert_eq!(ada.start_dir(None), home);
        let here = std::env::current_dir().unwrap();
        assert_eq!(ada.start_dir(here.to_str()), here);
        // Without a home folder either, the one Ramure runs in.
        assert_eq!(Pty(User::default()).start_dir(None), PathBuf::from("."));
    }

    #[cfg(unix)]
    #[test]
    fn a_shell_runs_in_a_pseudo_terminal_and_its_output_comes_back() {
        let pair = native_pty_system()
            .openpty(PtySize { rows: 24, cols: 80, pixel_width: 0, pixel_height: 0 })
            .expect("pseudo-terminal");
        let mut command = CommandBuilder::new("/bin/sh");
        command.args(["-c", "echo ramure-$((40 + 2))"]);
        let mut child = pair.slave.spawn_command(command).expect("shell");
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().expect("reader");
        let mut output = String::new();
        let _ = reader.read_to_string(&mut output);
        assert!(child.wait().expect("exit").success());
        assert!(output.contains("ramure-42"), "output: {output:?}");
    }

    #[cfg(unix)]
    #[test]
    fn the_shell_of_the_user_is_written_to_read_and_waited_for() {
        let ada = Pty(User { name: "ada".into(), home: Some(std::env::temp_dir()) });
        let StartedShell { folder, mut terminal, mut output, mut process, .. } = ada.start(Size::new(80, 24), None).unwrap();
        assert_eq!(folder, std::env::temp_dir());
        let reading = std::thread::spawn(move || {
            let mut text = String::new();
            let _ = output.read_to_string(&mut text);
            text
        });
        terminal.resize(Size::new(120, 40)).unwrap();
        terminal.write(b"echo ramure-$((40 + 2)); exit 3\n").unwrap();
        assert_eq!(process.wait(), ShellEnd { code: Some(3), signal: None });
        drop(terminal);
        assert!(reading.join().unwrap().contains("ramure-42"));
    }

    /// Waits for `condition` to become true, two seconds at most.
    #[cfg(unix)]
    fn eventually(mut condition: impl FnMut() -> bool) -> bool {
        for _ in 0..100 {
            if condition() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        false
    }

    #[cfg(unix)]
    #[test]
    fn a_running_program_takes_the_foreground_and_gives_it_back() {
        let pair = native_pty_system()
            .openpty(PtySize { rows: 24, cols: 80, pixel_width: 0, pixel_height: 0 })
            .expect("pseudo-terminal");
        // An interactive shell: it is the one that puts each program in its own group.
        let mut command = CommandBuilder::new("/bin/sh");
        command.arg("-i");
        let mut child = pair.slave.spawn_command(command).expect("shell");
        drop(pair.slave);
        let shell_pid = child.process_id();
        let mut reader = pair.master.try_clone_reader().expect("reader");
        // The output must be read, otherwise the shell blocks while writing its prompt.
        std::thread::spawn(move || {
            let mut buffer = [0u8; 1024];
            while matches!(reader.read(&mut buffer), Ok(n) if n > 0) {}
        });
        let mut writer = pair.master.take_writer().expect("writer");
        let master = pair.master.as_ref();

        assert!(eventually(|| foreground_is_program(master, shell_pid) == Some(false)), "at the prompt, nothing runs");
        writer.write_all(b"sleep 30\n").expect("command");
        assert!(eventually(|| foreground_is_program(master, shell_pid) == Some(true)), "sleep runs in the foreground");
        // Ctrl + C stops the program: the shell takes the foreground back.
        writer.write_all(&[3]).expect("interrupt");
        assert!(eventually(|| foreground_is_program(master, shell_pid) == Some(false)), "the shell has taken over again");

        writer.write_all(b"exit\n").expect("exit");
        let _ = child.wait();
    }
}
