use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::Logs;
use crate::sessions::model::log::{JournalOpen, default_folder};
use crate::sessions::ports::primary::KeepSessionLog;
use crate::sessions::ports::secondary::SessionLog;
use crate::shared::model::user::User;
use crate::shared::ports::secondary::FileManager;

pub struct KeepLogs {
    pub logs: Arc<Logs>,
    pub files: Arc<dyn SessionLog>,
    pub file_manager: Arc<dyn FileManager>,
    /// The Documents folder of the user; none when the system has none.
    pub documents: Option<PathBuf>,
    pub user: User,
}

impl KeepSessionLog for KeepLogs {
    fn start(&self, key: &str, open: &JournalOpen) -> Result<String, String> {
        self.logs.start(key, open)
    }

    fn stop(&self, key: &str) -> Option<String> {
        self.logs.stop(key)
    }

    fn default_folder(&self) -> Option<String> {
        default_folder(self.documents.as_deref(), self.user.home.as_deref()).map(|folder| folder.display().to_string())
    }

    fn show_folder(&self, path: &str) -> Result<(), String> {
        self.files.create_folder(path)?;
        self.file_manager.show(Path::new(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::sessions::MemoryLogs;
    use crate::memory::shared::MemoryFileManager;

    #[test]
    fn the_folder_of_the_logs_is_created_before_it_is_shown() {
        let (files, shown) = (MemoryLogs::default(), MemoryFileManager::default());
        let keep = KeepLogs {
            logs: Arc::new(Logs::new(Arc::new(files.clone()))),
            files: Arc::new(files.clone()),
            file_manager: Arc::new(shown.clone()),
            documents: None,
            user: User { name: "ada".into(), home: Some("/home/ada".into()) },
        };
        let folder = keep.default_folder().unwrap();
        assert_eq!(Path::new(&folder), Path::new("/home/ada/Ramure/Logs"));
        assert_eq!(keep.show_folder(&folder), Ok(()));
        assert_eq!((files.folders(), shown.shown()), (vec![folder.clone()], vec![PathBuf::from(&folder)]));
        // Without the folder, there is nothing to show.
        files.refuse("/logs: Access denied.");
        assert_eq!(keep.show_folder("/logs"), Err("/logs: Access denied.".into()));
        assert_eq!(shown.shown(), vec![PathBuf::from(&folder)]);
    }
}
