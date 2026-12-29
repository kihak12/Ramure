//! The IDEs, which open the folder of a repository (guidelines, 9.2 and 9.18, "IDE").

use std::path::Path;

use serde::{Deserialize, Serialize};

/// The place of the folder among the arguments of an IDE.
pub const FOLDER: &str = "{folder}";

/// An IDE that can be opened.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ide {
    /// Its key, the same from one launch to the next: "webstorm"; a program added by hand is
    /// keyed by its path.
    pub id: String,
    /// Its full name, in the settings and the menu: "WebStorm", "Visual Studio Code".
    pub name: String,
    /// Its short name, the label of the toolbar: "WebStorm", "VS Code".
    pub short: String,
    /// The program and its arguments; one of them is `FOLDER`.
    pub command: Vec<String>,
    /// Where it was found, as the settings show it.
    pub path: String,
    /// Its own icon, read from the system, as a `data:` URL; none when it is not found, and the
    /// angle brackets of Ramure stand for it (guidelines, 7).
    pub icon: Option<String>,
}

impl Ide {
    /// A program chosen by hand ("Add another…"): keyed by its path, named by its file.
    pub fn by_hand(program: &Path, icon: Option<String>) -> Ide {
        let (name, path) = (name_of(program).to_string(), program.display().to_string());
        Ide { id: path.clone(), short: name.clone(), name, command: vec![path.clone(), FOLDER.into()], path, icon }
    }
}

/// The name of a program chosen by hand: that of its file, without the extension.
pub fn name_of(program: &Path) -> &str {
    program.file_stem().and_then(|stem| stem.to_str()).unwrap_or("IDE")
}

/// The program of a command and its arguments, `folder` at its place; none for an empty command.
pub fn with_folder<'a>(command: &'a [String], folder: &'a str) -> Option<(&'a str, Vec<&'a str>)> {
    let (program, arguments) = command.split_first()?;
    Some((program, arguments.iter().map(|a| if a == FOLDER { folder } else { a }).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_chosen_by_hand_is_named_by_its_file() {
        let ide = Ide::by_hand(Path::new("/opt/nova/nova.sh"), None);
        assert_eq!((ide.id.as_str(), ide.name.as_str(), ide.short.as_str(), ide.path.as_str()), ("/opt/nova/nova.sh", "nova", "nova", "/opt/nova/nova.sh"));
        assert_eq!(ide.command, ["/opt/nova/nova.sh", FOLDER]);
        assert_eq!(name_of(Path::new("/")), "IDE");
    }

    #[test]
    fn the_folder_replaces_its_place_wherever_it_is() {
        let command = ["code", "--new-window", FOLDER, "@@"].map(String::from);
        assert_eq!(with_folder(&command, "/src/shop"), Some(("code", vec!["--new-window", "/src/shop", "@@"])));
        assert_eq!(with_folder(&command[..1], "/src/shop"), Some(("code", vec![])));
        assert_eq!(with_folder(&[], "/src/shop"), None);
    }
}
