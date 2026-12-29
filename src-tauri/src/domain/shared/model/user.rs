//! The user of this machine.

use std::path::{MAIN_SEPARATOR, Path, PathBuf};

/// Read once, as Ramure starts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct User {
    /// Their name here: the user of a host that names none.
    pub name: String,
    /// Their home folder; none when the system does not name one.
    pub home: Option<PathBuf>,
}

impl User {
    /// `~/.ssh`, where OpenSSH keeps its files, or what to do when it cannot be found.
    pub fn ssh_folder(&self) -> Result<PathBuf, String> {
        self.home.as_ref().map(|home| home.join(".ssh")).ok_or_else(|| {
            "Home folder not found: neither USERPROFILE (Windows) nor HOME (Linux) is set. Set one, then restart Ramure."
                .to_string()
        })
    }

    /// Replaces a leading `~/` with the home folder.
    pub fn expand(&self, path: &str) -> PathBuf {
        let rest = path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\"));
        match (rest, &self.home) {
            (Some(rest), Some(home)) => home.join(rest),
            _ => PathBuf::from(path),
        }
    }

    /// A folder as it is shown: the home folder is written `~`.
    pub fn shorten(&self, folder: &Path) -> String {
        match self.home.as_ref().and_then(|home| folder.strip_prefix(home).ok()) {
            Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
            Some(rest) => format!("~{MAIN_SEPARATOR}{}", rest.display()),
            None => folder.display().to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_of_the_home_folder_is_written_in_full() {
        let ada = User { name: "ada".into(), home: Some("/home/ada".into()) };
        assert_eq!(ada.expand("~/.ssh/id"), PathBuf::from("/home/ada").join(".ssh/id"));
        assert_eq!(ada.expand("~\\.ssh\\id"), PathBuf::from("/home/ada").join(".ssh\\id"));
        assert_eq!(ada.expand("/srv/~/id"), PathBuf::from("/srv/~/id"));
        assert_eq!(ada.ssh_folder(), Ok(PathBuf::from("/home/ada").join(".ssh")));
        let nobody = User::default();
        assert_eq!(nobody.expand("~/.ssh/id"), PathBuf::from("~/.ssh/id"));
        assert!(nobody.ssh_folder().unwrap_err().starts_with("Home folder not found"));
    }

    #[test]
    fn a_folder_of_the_home_folder_is_shown_with_a_tilde() {
        let ada = User { name: "ada".into(), home: Some("/home/ada".into()) };
        assert_eq!(ada.shorten(Path::new("/home/ada")), "~");
        assert_eq!(ada.shorten(&Path::new("/home/ada").join("src")), format!("~{MAIN_SEPARATOR}src"));
        assert_eq!(ada.shorten(Path::new("/home/adam")), "/home/adam");
        assert_eq!(User::default().shorten(Path::new("/srv")), "/srv");
    }
}
