//! What an import and an export of hosts read and write on this machine: the file or the folder the
//! user chose, and the keys that the hosts point to.

use std::io::ErrorKind;
use std::path::Path;

use ramure_domain::hosts::model::hostfile::{Found, plan_key};
use ramure_domain::hosts::ports::secondary::HostFiles;
use ramure_domain::shared::model::user::User;

/// The disk of this machine, as this user names its files.
pub struct SystemHostFiles(pub User);

/// The hosts found that open with a key.
fn with_key(found: &mut [Found]) -> impl Iterator<Item = &mut Found> {
    found.iter_mut().filter(|item| item.host.auth == "keyFile" && !item.host.key_path.trim().is_empty())
}

impl HostFiles for SystemHostFiles {
    fn read_text(&self, path: &str) -> Result<String, String> {
        std::fs::read_to_string(path).map_err(|e| match e.kind() {
            ErrorKind::NotFound => "This file was not found: choose it again.".to_string(),
            ErrorKind::InvalidData => "This file is not a text file.".to_string(),
            _ => format!("This file could not be read: {e}."),
        })
    }

    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        std::fs::read(path).map_err(|e| format!("This file could not be read: {e}."))
    }

    fn write_text(&self, path: &str, text: &str) -> Result<(), String> {
        std::fs::write(path, text).map_err(|e| format!("The file could not be written: {e}."))
    }

    fn is_folder(&self, path: &str) -> bool {
        Path::new(path).is_dir()
    }

    fn texts_of(&self, folder: &str) -> Result<Vec<(String, String)>, String> {
        let entries = std::fs::read_dir(folder).map_err(|e| format!("This folder could not be read: {e}."))?;
        let mut files = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
            if !path.is_file() || name.starts_with('.') {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            files.push((name.to_string(), text));
        }
        Ok(files)
    }

    fn find_keys(&self, found: &mut [Found]) {
        for item in with_key(found) {
            item.key_here = self.0.expand(item.host.key_path.trim()).exists();
        }
    }

    fn plan_keys(&self, found: &mut [Found]) {
        for item in with_key(found) {
            let path = item.host.key_path.trim();
            let full = self.0.expand(path);
            let text = std::fs::read_to_string(&full).ok();
            item.key = plan_key(path, &full, text.as_deref(), |other| self.0.expand(other).exists());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ramure_domain::hosts::model::host::Host;
    use ramure_domain::hosts::model::hostfile::KeyPlan;

    struct Folder(std::path::PathBuf);

    impl Folder {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("ramure-imports-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&dir).unwrap();
            Folder(dir)
        }

        fn file(&self, name: &str, text: impl AsRef<[u8]>) -> String {
            let path = self.0.join(name);
            std::fs::write(&path, text).unwrap();
            path.to_string_lossy().to_string()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn with(key_path: &str) -> Found {
        let host = Host { auth: "keyFile".into(), key_path: key_path.into(), ..Host::default() };
        Found { host, refused: None, password: None, key: None, key_here: false }
    }

    #[test]
    fn the_keys_are_looked_for_on_this_machine() {
        let dir = Folder::new();
        let open = dir.file("id_open_test_key.ppk", "PuTTY-User-Key-File-3: ssh-ed25519\nEncryption: none\n");
        let locked = dir.file("id_locked.ppk", "PuTTY-User-Key-File-3: ssh-ed25519\nEncryption: aes256-cbc\n");
        let plain = dir.file("id_plain", "-----BEGIN OPENSSH PRIVATE KEY-----\n");
        let mut found: Vec<Found> = [&open, &locked, &plain, "/nowhere/id.ppk", " "].into_iter().map(with).collect();
        SystemHostFiles(User::default()).find_keys(&mut found);
        SystemHostFiles(User::default()).plan_keys(&mut found);
        assert_eq!(found.iter().map(|f| f.key_here).collect::<Vec<_>>(), [true, true, true, false, false]);
        assert_eq!(found[0].key, Some(KeyPlan::Convert { source: open.into(), into: "~/.ssh/id_open_test_key".into() }));
        assert_eq!(found[1].key, Some(KeyPlan::Protected { name: "id_locked.ppk".into() }));
        assert_eq!(found[2].key, None);
        assert_eq!(found[3].key, Some(KeyPlan::Missing { path: "/nowhere/id.ppk".into() }));
        assert_eq!(found[4].key, None);
        // A host that opens without a key: nothing to look for.
        let mut agent = [Found { host: Host { auth: "auto".into(), ..with("/nowhere/id.ppk").host }, ..with("") }];
        SystemHostFiles(User::default()).plan_keys(&mut agent);
        assert_eq!(agent[0].key, None);
    }

    #[test]
    fn the_texts_of_a_folder_leave_out_the_hidden_files_and_the_folders() {
        let dir = Folder::new();
        dir.file("db%20server", "HostName=10.0.0.7\n");
        dir.file(".hidden", "HostName=10.0.0.8\n");
        dir.file("binary", [0xFF, 0xFE, 0x00, 0xD8]);
        std::fs::create_dir(dir.0.join("folder")).unwrap();
        let path = dir.0.to_string_lossy().to_string();
        assert!(SystemHostFiles(User::default()).is_folder(&path));
        assert_eq!(SystemHostFiles(User::default()).texts_of(&path).unwrap(), [("db%20server".to_string(), "HostName=10.0.0.7\n".to_string())]);
        drop(dir);
        assert!(!SystemHostFiles(User::default()).is_folder(&path));
        assert!(SystemHostFiles(User::default()).texts_of(&path).unwrap_err().starts_with("This folder could not be read"));
    }

    #[test]
    fn a_file_that_cannot_be_read_says_why() {
        let dir = Folder::new();
        assert_eq!(SystemHostFiles(User::default()).read_text("/nowhere/hosts.json").unwrap_err(), "This file was not found: choose it again.");
        assert_eq!(SystemHostFiles(User::default()).read_text(&dir.file("binary", [0xFF, 0xFE, 0x00, 0xD8])).unwrap_err(), "This file is not a text file.");
    }
}
