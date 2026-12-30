use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::desktop::model::opening::{START, is_text, stamp};
use crate::desktop::ports::primary::OpenWithProgram;
use crate::desktop::ports::secondary::{LocalFiles, Programs};
use crate::shared::ports::secondary::{FileManager, Ids};

pub struct Opening {
    pub files: Arc<dyn LocalFiles>,
    pub programs: Arc<dyn Programs>,
    pub file_manager: Arc<dyn FileManager>,
    pub ids: Arc<dyn Ids>,
    /// Where the copies of the remote files go, each in a folder of its own.
    pub copies: PathBuf,
}

impl Opening {
    /// The program that opens this file: the one asked for, or the editor when the file is text; none
    /// for that of the system. A blank name is none.
    fn wanted<'a>(&self, file: &Path, program: Option<&'a str>, editor: Option<&'a str>) -> Option<&'a str> {
        let named = |name: Option<&'a str>| name.filter(|name| !name.trim().is_empty());
        let text = || self.files.start_of(file, START).is_ok_and(|start| is_text(&start));
        named(program).or_else(|| named(editor).filter(|_| text()))
    }

    /// Whether `folder` is one that `folder_for_a_copy` makes.
    fn is_of_a_copy(&self, folder: &Path) -> bool {
        // `copies/..` has `copies` for parent too, and no name.
        folder.parent() == Some(&self.copies) && folder.file_name().is_some()
    }
}

impl OpenWithProgram for Opening {
    fn show_folder(&self, path: &str) -> Result<(), String> {
        let folder = Path::new(path);
        if !self.files.is_folder(folder) {
            return Err(format!("The folder “{path}” no longer exists. It may have been moved or deleted."));
        }
        self.file_manager.show(folder)
    }

    fn open_file(&self, path: &str, program: Option<&str>, editor: Option<&str>) -> Result<(), String> {
        let file = Path::new(path);
        let name = file.file_name().map_or(path.into(), |name| name.to_string_lossy());
        if !self.files.is_file(file) {
            return Err(format!("{name} is no longer there. It may have been moved or deleted."));
        }
        let Some(program) = self.wanted(file, program, editor) else {
            let refused = |e| format!("No program of the system opens {name}. Choose one with “Open with…”. ({e})");
            return self.programs.open(file, None).map_err(refused);
        };
        let found = self.programs.find(program).ok_or_else(|| {
            format!("No program named {program} was found. Check its name or its path in the settings, or choose another with “Open with…”.")
        })?;
        self.programs
            .open(file, Some(&found))
            .map_err(|e| format!("{program} could not be started: {e}. Check that it can be run, or choose another with “Open with…”."))
    }

    fn open_web(&self, address: &str) -> Result<(), String> {
        let is_page = ["https://", "http://"].iter().any(|scheme| address.starts_with(scheme)) && !address.chars().any(|c| c.is_whitespace() || c.is_control());
        if !is_page {
            return Err("This is not the address of a web page.".into());
        }
        self.programs.browse(address).map_err(|e| format!("The browser could not be opened: {e}."))
    }

    fn finds(&self, program: &str) -> bool {
        self.programs.find(program).is_some()
    }

    fn folder_for_a_copy(&self) -> Result<String, String> {
        let folder = self.copies.join(self.ids.new_id());
        self.files.create_folder(&folder).map_err(|e| format!("No folder could be made for the copy: {e}."))?;
        Ok(folder.display().to_string())
    }

    fn stamp(&self, path: &str) -> Option<String> {
        let looked = self.files.look(Path::new(path)).ok()?;
        Some(stamp(looked.size, looked.modified?))
    }

    fn delete_copies(&self, folders: &[String]) {
        for folder in folders.iter().map(Path::new) {
            if self.is_of_a_copy(folder) && self.files.is_folder(folder) {
                self.files.delete_folder(folder);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::desktop::MemoryMachine;
    use crate::memory::shared::{Counter, MemoryFileManager};

    /// Two files, a text and an image, and two programs.
    fn machine() -> MemoryMachine {
        MemoryMachine::default()
            .file("/srv/nginx.conf", b"listen 80;", 1000)
            .file("/srv/logo.png", &[0x89, b'P', 0, 0], 1000)
            .program("gimp", "/usr/bin/gimp")
            .program("kate", "/usr/bin/kate")
    }

    fn opening(machine: MemoryMachine) -> (Opening, Arc<MemoryMachine>, MemoryFileManager) {
        let (machine, shown) = (Arc::new(machine), MemoryFileManager::default());
        let opening = Opening {
            files: machine.clone(),
            programs: machine.clone(),
            file_manager: Arc::new(shown.clone()),
            ids: Arc::new(Counter::default()),
            copies: "/tmp/ramure-open".into(),
        };
        (opening, machine, shown)
    }

    #[test]
    fn a_file_opens_in_the_program_asked_for_then_in_the_editor_then_in_that_of_the_system() {
        for (path, program, editor, opened) in [
            ("/srv/nginx.conf", Some("gimp"), Some("kate"), "open /srv/nginx.conf in /usr/bin/gimp"),
            ("/srv/nginx.conf", None, Some("kate"), "open /srv/nginx.conf in /usr/bin/kate"),
            ("/srv/nginx.conf", None, None, "open /srv/nginx.conf"),
            // The editor is for text only.
            ("/srv/logo.png", None, Some("kate"), "open /srv/logo.png"),
            ("/srv/logo.png", Some("kate"), None, "open /srv/logo.png in /usr/bin/kate"),
            // A blank name is no program.
            ("/srv/nginx.conf", Some(" "), Some("kate"), "open /srv/nginx.conf in /usr/bin/kate"),
            ("/srv/nginx.conf", Some(""), Some("  "), "open /srv/nginx.conf"),
        ] {
            let (opening, machine, _) = opening(machine());
            assert_eq!(opening.open_file(path, program, editor), Ok(()));
            assert_eq!(machine.asked(), [opened], "{path} with {program:?} and {editor:?}");
        }
    }

    #[test]
    fn a_file_that_cannot_be_opened_says_what_to_do() {
        let (opening, machine, _) = opening(machine().refusing("access denied"));
        assert_eq!(opening.open_file("/srv/gone.txt", None, None).unwrap_err(), "gone.txt is no longer there. It may have been moved or deleted.");
        // Never in another program than the one asked for.
        assert_eq!(
            opening.open_file("/srv/nginx.conf", Some("vim"), Some("kate")).unwrap_err(),
            "No program named vim was found. Check its name or its path in the settings, or choose another with “Open with…”."
        );
        assert!(machine.asked().is_empty());
        assert_eq!(
            opening.open_file("/srv/nginx.conf", None, Some("kate")).unwrap_err(),
            "kate could not be started: access denied. Check that it can be run, or choose another with “Open with…”."
        );
        assert_eq!(
            opening.open_file("/srv/logo.png", None, None).unwrap_err(),
            "No program of the system opens logo.png. Choose one with “Open with…”. (access denied)"
        );
        assert!(opening.finds("kate") && !opening.finds("vim"));
    }

    #[test]
    fn only_a_web_page_goes_to_the_browser() {
        let (opening, machine, _) = opening(machine());
        let page = "https://git.example.com/token?name=Ramure&scopes=read_api";
        assert_eq!(opening.open_web(page), Ok(()));
        assert_eq!(machine.asked(), [format!("browse {page}")]);
        for other in ["file:///etc/passwd", "/srv/nginx.conf", "--help", "javascript:alert(1)", "https://a.b/ c"] {
            assert_eq!(opening.open_web(other).unwrap_err(), "This is not the address of a web page.", "{other}");
        }
        assert_eq!(machine.asked().len(), 1);
        let (opening, ..) = self::opening(self::machine().refusing("not found"));
        assert_eq!(opening.open_web(page).unwrap_err(), "The browser could not be opened: not found.");
    }

    #[test]
    fn a_missing_folder_is_said() {
        let (opening, _, shown) = opening(machine().folder("/src/shop"));
        assert_eq!(opening.show_folder("/src/shop"), Ok(()));
        let error = opening.show_folder("/src/gone").unwrap_err();
        assert_eq!(error, "The folder “/src/gone” no longer exists. It may have been moved or deleted.");
        assert_eq!(shown.shown(), [PathBuf::from("/src/shop")]);
    }

    #[test]
    fn each_copy_has_a_folder_of_its_own() {
        let (opening, machine, _) = opening(machine());
        let (one, two) = (opening.folder_for_a_copy().unwrap(), opening.folder_for_a_copy().unwrap());
        assert_ne!(one, two);
        assert!([&one, &two].iter().all(|folder| machine.is_folder(Path::new(folder))));
        let (opening, ..) = self::opening(self::machine().refusing("disk full"));
        assert_eq!(opening.folder_for_a_copy().unwrap_err(), "No folder could be made for the copy: disk full.");
    }

    #[test]
    fn only_folders_of_copies_are_deleted() {
        let others = ["/tmp/ramure-open", "/tmp/ramure-open/..", "/tmp/ramure-open/id-1/deeper", "/tmp/other", "/src/shop"];
        let (opening, machine, _) = opening(others.iter().fold(machine(), |machine, folder| machine.folder(folder)));
        let copy = opening.folder_for_a_copy().unwrap();
        let folders: Vec<String> = others.iter().map(|folder| folder.to_string()).chain([copy.clone(), "/tmp/ramure-open/gone".into()]).collect();
        opening.delete_copies(&folders);
        assert_eq!(machine.asked(), [format!("delete {copy}")]);
    }

    #[test]
    fn a_save_changes_the_stamp() {
        let (opening, machine, _) = opening(machine());
        let stamp = || opening.stamp("/srv/nginx.conf");
        let mut seen = vec![stamp()];
        // Longer, then of the same size but later.
        for (bytes, modified) in [(b"listen 8080;".as_slice(), 1000), (b"listen 8081;", 2000)] {
            machine.write("/srv/nginx.conf", bytes, modified);
            seen.push(stamp());
        }
        assert_eq!(seen, [Some("10:1000".into()), Some("12:1000".into()), Some("12:2000".into())]);
        assert_eq!(opening.stamp("/srv/gone.txt"), None);
    }
}
