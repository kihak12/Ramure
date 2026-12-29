use std::path::Path;
use std::sync::Arc;

use crate::desktop::model::ide::{Ide, name_of, with_folder};
use crate::desktop::ports::primary::OpenInIde;
use crate::desktop::ports::secondary::{Ides, LocalFiles, Programs};

pub struct IdeOpening {
    pub ides: Arc<dyn Ides>,
    pub programs: Arc<dyn Programs>,
    pub files: Arc<dyn LocalFiles>,
}

impl OpenInIde for IdeOpening {
    fn installed(&self) -> Vec<Ide> {
        self.ides.installed()
    }

    fn chosen(&self, program: &str) -> Result<Ide, String> {
        let found = self.programs.find(program).ok_or_else(|| format!("No program named {} was found. Choose the program of your IDE.", program.trim()))?;
        let icon = self.ides.icon(&found, name_of(&found));
        Ok(Ide::by_hand(&found, icon))
    }

    fn open(&self, command: &[String], folder: &str) -> Result<(), String> {
        if !self.files.is_folder(Path::new(folder)) {
            return Err(format!("The folder “{folder}” no longer exists. Open the repository again from where it is now."));
        }
        let (program, arguments) = with_folder(command, folder).ok_or("This IDE has no command. Look again for the IDEs in the “Git” section of the settings.")?;
        self.programs
            .start(program, &arguments)
            .map_err(|e| format!("{program} could not be started: {e}. Look again for the IDEs in the “Git” section of the settings."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::model::ide::FOLDER;
    use crate::memory::desktop::MemoryMachine;

    fn opening(machine: MemoryMachine) -> (IdeOpening, Arc<MemoryMachine>) {
        let machine = Arc::new(machine);
        (IdeOpening { ides: machine.clone(), programs: machine.clone(), files: machine.clone() }, machine)
    }

    #[test]
    fn a_program_chosen_by_hand_is_looked_for_first() {
        let (ides, _) = opening(MemoryMachine::default().program("nova", "/opt/nova/nova.sh"));
        let ide = ides.chosen("nova").unwrap();
        assert_eq!((ide.id.as_str(), ide.name.as_str(), ide.icon.as_deref()), ("/opt/nova/nova.sh", "nova", Some("icon of nova")));
        assert_eq!(ides.chosen(" vim ").unwrap_err(), "No program named vim was found. Choose the program of your IDE.");
    }

    #[test]
    fn a_folder_opens_in_the_command_of_the_ide() {
        let command = ["code", "--new-window", FOLDER].map(String::from);
        let (ides, machine) = opening(MemoryMachine::default().folder("/src/shop"));
        assert_eq!(ides.open(&command, "/src/shop"), Ok(()));
        assert_eq!(machine.asked(), ["start code --new-window /src/shop"]);
    }

    #[test]
    fn a_folder_that_cannot_be_opened_says_what_to_do() {
        let command = ["code", FOLDER].map(String::from);
        let (ides, machine) = opening(MemoryMachine::default().folder("/src/shop").refusing("access denied"));
        assert_eq!(
            ides.open(&command, "/src/gone").unwrap_err(),
            "The folder “/src/gone” no longer exists. Open the repository again from where it is now."
        );
        assert_eq!(ides.open(&[], "/src/shop").unwrap_err(), "This IDE has no command. Look again for the IDEs in the “Git” section of the settings.");
        assert!(machine.asked().is_empty());
        assert_eq!(
            ides.open(&command, "/src/shop").unwrap_err(),
            "code could not be started: access denied. Look again for the IDEs in the “Git” section of the settings."
        );
    }
}
