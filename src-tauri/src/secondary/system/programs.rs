//! The programs of this machine: where they are, and starting them.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use ramure_domain::desktop::ports::secondary::Programs;

use super::System;

impl Programs for System {
    fn find(&self, program: &str) -> Option<PathBuf> {
        find_program(program)
    }

    fn open(&self, file: &Path, program: Option<&Path>) -> Result<(), String> {
        launch(file, program).map_err(|e| e.to_string())
    }

    /// On Windows, `explorer` opens a folder instead of the page when the address holds a query: the
    /// handler of the addresses is called by its name.
    fn browse(&self, address: &str) -> Result<(), String> {
        match () {
            () if cfg!(windows) => self.start("rundll32", &["url.dll,FileProtocolHandler", address]),
            () if cfg!(target_os = "macos") => self.start("open", &[address]),
            () => self.start("xdg-open", &[address]),
        }
    }

    /// Ramure waits for the program on a thread, so that no finished process lingers.
    fn start(&self, program: &str, arguments: &[&str]) -> Result<(), String> {
        let mut command = Command::new(program);
        command.args(arguments).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut child = command.spawn().map_err(|e| e.to_string())?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

/// Where `program` is: a path, or a bare name searched in the folders of `PATH`.
fn find_program(program: &str) -> Option<PathBuf> {
    let folders: Vec<PathBuf> = std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect()).unwrap_or_default();
    find_in(program, &folders)
}

fn find_in(program: &str, folders: &[PathBuf]) -> Option<PathBuf> {
    let program = program.trim();
    if program.is_empty() {
        return None;
    }
    let given = Path::new(program);
    if given.components().count() > 1 || given.is_absolute() {
        // The file itself last: it was named in full, and its own error says more than "not found".
        return program_at(given).or_else(|| existing(given.to_path_buf()));
    }
    folders.iter().find_map(|folder| program_at(&folder.join(given)))
}

/// The program that a terminal runs for `path`. On Windows a name with no extension is never the
/// file of that name, only one with an extension of `PATHEXT`: `code` is `code.cmd`, not the
/// script for other shells that stands beside it.
fn program_at(path: &Path) -> Option<PathBuf> {
    if !cfg!(windows) {
        return existing(path.to_path_buf());
    }
    let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
    let completed = || {
        pathext.split(';').filter(|extension| !extension.is_empty()).find_map(|extension| {
            let mut with_extension = path.as_os_str().to_owned();
            with_extension.push(extension);
            existing(with_extension.into())
        })
    };
    path.extension().and_then(|_| existing(path.to_path_buf())).or_else(completed)
}

fn existing(file: PathBuf) -> Option<PathBuf> {
    file.is_file().then_some(file)
}

/// Opens `file` in `program`, its only argument, or in the program of the system when there is
/// none: File Explorer on Windows, `open` on macOS, `xdg-open` elsewhere.
fn launch(file: &Path, program: Option<&Path>) -> std::io::Result<()> {
    let mut command = match program {
        // A batch file of Windows too, never through a `cmd /C` of our own: the standard library
        // quotes its arguments for `cmd`, and refuses those it cannot quote.
        Some(found) => Command::new(found),
        None if cfg!(windows) => Command::new("explorer"),
        None if cfg!(target_os = "macos") => Command::new("open"),
        None => Command::new("xdg-open"),
    };
    let target = if cfg!(windows) { PathBuf::from(file.display().to_string().replace('/', "\\")) } else { file.to_path_buf() };
    command.arg(target).spawn().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_found_by_its_name_or_its_path() {
        let shell = if cfg!(windows) { "cmd" } else { "sh" };
        let found = find_program(shell).expect("the shell is on the PATH");
        assert!(found.is_file());
        assert_eq!(find_program(&found.display().to_string()), Some(found));
        assert_eq!(find_program("ramure-no-such-program-8f3a"), None);
        assert_eq!(find_program("  "), None);
    }

    /// Two folders of a `PATH`: `scripts` holds `tool`, `bin` holds `tool`, `tool.cmd` and
    /// `tool-1.2.cmd`. The program found, from their parent, in lower case: an extension found by
    /// Windows is written as in `PATHEXT`.
    fn found_among_two_folders(label: &str, asked: &[&str]) -> Vec<Option<String>> {
        let dir = std::env::temp_dir().join(format!("ramure-find-{label}-{}", std::process::id()));
        let folders = ["scripts", "bin"].map(|folder| dir.join(folder));
        for (folder, name) in [(0, "tool"), (1, "tool"), (1, "tool.cmd"), (1, "tool-1.2.cmd")] {
            std::fs::create_dir_all(&folders[folder]).unwrap();
            std::fs::write(folders[folder].join(name), "").unwrap();
        }
        let find = |name: &&str| {
            // A path is asked for in full.
            let name = if name.contains('/') { name.split('/').fold(dir.clone(), |path, part| path.join(part)).display().to_string() } else { name.to_string() };
            let found = find_in(&name, &folders)?;
            Some(found.strip_prefix(&dir).unwrap().display().to_string().replace('\\', "/").to_lowercase())
        };
        let found = asked.iter().map(find).collect();
        std::fs::remove_dir_all(&dir).unwrap();
        found
    }

    #[cfg(windows)]
    #[test]
    fn windows_finds_a_name_with_no_extension_as_a_terminal_does() {
        let cases = [
            // Never `tool` itself, a script for another shell, even in a folder that comes first.
            ("tool", Some("bin/tool.cmd")),
            ("tool.cmd", Some("bin/tool.cmd")),
            // What follows the dot is no extension of a program.
            ("tool-1.2", Some("bin/tool-1.2.cmd")),
            ("tool.exe", None),
            // A path reads the same way, but a file that is alone is taken as it is.
            ("bin/tool", Some("bin/tool.cmd")),
            ("bin/tool.cmd", Some("bin/tool.cmd")),
            ("scripts/tool", Some("scripts/tool")),
            ("scripts/tool.cmd", None),
        ];
        let found = found_among_two_folders("windows", &cases.map(|(asked, _)| asked));
        assert_eq!(found, cases.map(|(_, expected)| expected.map(str::to_string)));
    }

    #[cfg(unix)]
    #[test]
    fn a_name_is_that_of_the_file_and_nothing_is_added() {
        let cases = [("tool", Some("scripts/tool")), ("tool.cmd", Some("bin/tool.cmd")), ("tool-1.2", None), ("bin/tool", Some("bin/tool")), ("bin/tool-1.2", None)];
        let found = found_among_two_folders("unix", &cases.map(|(asked, _)| asked));
        assert_eq!(found, cases.map(|(_, expected)| expected.map(str::to_string)));
    }

    #[test]
    fn a_program_that_is_not_there_is_not_started() {
        assert!(System.start("ramure-no-such-program-8f3a", &[]).is_err());
        assert!(System.open(Path::new("file"), Some(Path::new("/nowhere/ramure-8f3a"))).is_err());
    }

    /// What a batch file, written in `folder`, receives as its first two arguments.
    #[cfg(windows)]
    fn received(folder: &Path, batch: &str, file: &Path) -> String {
        use std::fs;

        fs::create_dir_all(folder).unwrap();
        let (batch, out) = (folder.join(batch), folder.join("received.txt"));
        fs::write(&batch, "@set \"received=%~1|%~2\"\r\n@set received> \"%~dp0received.txt\"\r\n").unwrap();
        System.open(file, Some(&batch)).unwrap();
        for _ in 0..500 {
            let written = fs::read(&out).unwrap_or_default();
            if written.ends_with(b"\n") {
                return String::from_utf8_lossy(&written).trim_end().to_string();
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("{} never received {}", batch.display(), file.display());
    }

    #[cfg(windows)]
    #[test]
    fn a_batch_file_receives_the_path_of_the_file_and_nothing_else() {
        let dir = std::env::temp_dir().join(format!("ramure-batch-{}", std::process::id()));
        let names = ["plain.txt", "two words.txt", "a&b.txt", "a & b.txt", "%OS%.txt", "100% %OS%.txt", "a^b.txt", "a ^& b.txt", "(a),b;c=d!e!.txt"];
        for (case, name) in names.iter().enumerate() {
            for (folder, batch) in [("plain", "editor.cmd"), ("with spaces", "editor.cmd"), ("with spaces", "editor.BAT")] {
                // A folder for each case: `cmd` may still hold the files of the last one.
                let (file, folder) = (dir.join(name), dir.join(format!("{case}{folder}{batch}")));
                assert_eq!(received(&folder, batch, &file), format!("received={}|", file.display()), "{name} in {}", folder.display());
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn a_name_that_a_batch_file_cannot_receive_is_refused() {
        assert!(System.open(Path::new("C:\\a\nb.txt"), Some(Path::new("C:\\editor.cmd"))).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn the_folder_takes_its_place_among_the_arguments() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;

        use ramure_domain::desktop::model::ide::{FOLDER, with_folder};

        let dir = std::env::temp_dir().join(format!("ramure-start-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (out, script) = (dir.join("args"), dir.join("ide.sh"));
        fs::write(&script, format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n", out.display())).unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        let command = [script.display().to_string(), "--new-window".into(), FOLDER.into(), "@@".into()];
        let (program, arguments) = with_folder(&command, "/some folder").unwrap();
        System.start(program, &arguments).unwrap();
        for _ in 0..50 {
            if out.exists() && fs::read_to_string(&out).unwrap().lines().count() == 3 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(fs::read_to_string(&out).unwrap(), "--new-window\n/some folder\n@@\n");
        fs::remove_dir_all(&dir).unwrap();
    }
}
