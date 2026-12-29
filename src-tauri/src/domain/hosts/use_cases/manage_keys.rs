use std::path::Path;
use std::sync::Arc;

use crate::hosts::model::key::{self, KeyInfo};
use crate::hosts::ports::primary::ManageKeys;
use crate::hosts::ports::secondary::KeyFiles;

pub struct Keys {
    pub files: Arc<dyn KeyFiles>,
}

impl ManageKeys for Keys {
    fn list(&self) -> Result<Vec<KeyInfo>, String> {
        self.files.list()
    }

    fn generate(&self, name: &str, passphrase: &str, comment: &str) -> Result<KeyInfo, String> {
        self.files.generate(key::name_typed(name)?, passphrase, comment.trim())
    }

    fn import(&self, path: &str) -> Result<KeyInfo, String> {
        let source = Path::new(path);
        self.files.import(source, key::name_of(source)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::hosts::MemoryKeys;

    #[test]
    fn a_key_is_added_under_a_plain_name_only() {
        let keys = Keys { files: Arc::new(MemoryKeys::default()) };
        let made = keys.generate(" id_web ", "passphrase", " me@laptop ").unwrap();
        assert_eq!((made.name.as_str(), made.comment.as_str(), made.encrypted), ("id_web", "me@laptop", true));
        assert_eq!(keys.import("/usb/server.ppk").unwrap().name, "server");
        assert!(keys.generate("../elsewhere", "", "").unwrap_err().starts_with("Use only letters"));
        assert!(keys.import("/usb/my key").unwrap_err().starts_with("Rename the file"));
        assert_eq!(keys.list().unwrap().iter().map(|k| k.name.as_str()).collect::<Vec<_>>(), ["id_web", "server"]);
    }
}
