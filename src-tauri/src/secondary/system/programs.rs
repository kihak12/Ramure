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

/// Where `program` is: a path as it is, if it is a file; a bare name, searched in the folders of
/// `PATH`, with the extensions of `PATHEXT` on Windows (`code` is `code.cmd` there).
fn find_program(program: &str) -> Option<PathBuf> {
    let program = program.trim();
    if program.is_empty() {
        return None;
    }
    let given = Path::new(program);
    if given.components().count() > 1 || given.is_absolute() {
        return given.is_file().then(|| given.to_path_buf());
    }
    let extensions: Vec<String> = if cfg!(windows) {
        let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
        std::iter::once(String::new()).chain(pathext.split(';').filter(|e| !e.is_empty()).map(str::to_string)).collect()
    } else {
        vec![String::new()]
    };
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).find_map(|dir| {
        extensions.iter().find_map(|ext| {
            let candidate = dir.join(format!("{program}{ext}"));
            candidate.is_file().then_some(candidate)
        })
    })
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
