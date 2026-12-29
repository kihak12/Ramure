//! Paths, as each place writes them: those of this machine follow its system, those of a server
//! are always written with "/" (SFTP).

use std::path::Path;

/// How a place writes its paths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paths {
    /// As the system of this machine does.
    Local,
    /// With "/", as every server does.
    Remote,
}

impl Paths {
    /// The path of `name` in the folder `dir`.
    pub fn join(self, dir: &str, name: &str) -> String {
        match self {
            Paths::Local => local_join(dir, name),
            Paths::Remote => remote_join(dir, name),
        }
    }

    /// The last part of a path.
    pub fn name_of(self, path: &str) -> String {
        match self {
            Paths::Local => local_name(path),
            Paths::Remote => remote_name(path),
        }
    }

    /// The folder that holds `path`; none at the root.
    pub fn parent_of(self, path: &str) -> Option<String> {
        match self {
            Paths::Local => local_parent(path),
            Paths::Remote => remote_parent(path),
        }
    }

    /// True if `dest` is `source` or lies inside it: a folder cannot go into itself.
    pub fn inside(self, source: &str, dest: &str) -> bool {
        inside(source, dest, self == Paths::Local)
    }

    /// True if these two paths of a folder are the same file: on Windows, names that differ only by
    /// case are.
    pub fn same_file(self, one: &str, other: &str) -> bool {
        self.of_windows() && one.to_lowercase() == other.to_lowercase()
    }

    /// True if a name that a server gave can be used here as it is: it has to be one name, and not a
    /// path.
    pub fn accepts(self, name: &str) -> bool {
        stays_in_folder(name, self.of_windows())
    }

    /// Checks a name typed for a new item or a rename here: one name, not a path.
    pub fn check_name(self, name: &str) -> Result<(), String> {
        check_name(name, self.of_windows())
    }

    fn of_windows(self) -> bool {
        self == Paths::Local && cfg!(windows)
    }
}

/// A path of this machine as it is shown: without the `\\?\` prefix that Windows puts before
/// a resolved path.
pub fn local_display(path: &Path) -> String {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        text.to_string()
    }
}

/// The folder above `path` on this machine; none at the root of a disk.
fn local_parent(path: &str) -> Option<String> {
    Path::new(path).parent().map(|parent| parent.to_string_lossy().to_string()).filter(|p| !p.is_empty())
}

fn local_join(dir: &str, name: &str) -> String {
    Path::new(dir).join(name).to_string_lossy().to_string()
}

fn local_name(path: &str) -> String {
    Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string())
}

pub fn remote_join(dir: &str, name: &str) -> String {
    if dir.ends_with('/') { format!("{dir}{name}") } else { format!("{dir}/{name}") }
}

/// The folder above `path` on a server; none at the root.
pub fn remote_parent(path: &str) -> Option<String> {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.rfind('/') {
        Some(0) => Some("/".into()),
        Some(at) => Some(trimmed[..at].to_string()),
        None => None,
    }
}

pub fn remote_name(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    trimmed.rsplit('/').next().filter(|n| !n.is_empty()).unwrap_or(path).to_string()
}

/// A path typed for a server: `~` is the home folder, which SFTP reaches with a relative path.
pub fn remote_tilde(path: &str) -> String {
    match path {
        "" | "~" | "~/" => ".".into(),
        _ => match path.strip_prefix("~/") {
            Some(rest) => rest.to_string(),
            None => path.to_string(),
        },
    }
}

/// The name a file is written under before it takes its own: hidden, beside it.
pub fn part_name(name: &str) -> String {
    format!(".{name}.ramure-part")
}

/// A colon is refused on Windows only: `a:b` is there a path on the disk `a:`, and joined to a
/// folder, it would leave the folder out.
fn check_name(name: &str, windows: bool) -> Result<(), String> {
    if name.is_empty() {
        return Err("Enter a name.".into());
    }
    if name == "." || name == ".." {
        return Err(format!("“{name}” cannot be used as a name."));
    }
    if let Some(c) = name.chars().find(|c| matches!(c, '/' | '\\' | '\0') || (windows && *c == ':')) {
        return Err(format!("A name cannot contain “{c}”."));
    }
    Ok(())
}

/// True if a name a server gave is one name where it is to be used, and not a path. A server, or
/// whoever stands on the way of plain FTP, may answer `../../x`: joined to a folder, of this machine
/// or of another server, such a name would write outside of it. So would `..\\..\\x.exe` or `C:x.exe`
/// on Windows, but on a server these are ordinary names.
fn stays_in_folder(name: &str, windows: bool) -> bool {
    !matches!(name, "" | "." | "..") && !name.contains(['/', '\0']) && !(windows && name.contains(['\\', ':']))
}

fn inside(source: &str, dest: &str, local: bool) -> bool {
    if local {
        if cfg!(windows) {
            return Path::new(&dest.to_lowercase()).starts_with(source.to_lowercase());
        }
        return Path::new(dest).starts_with(source);
    }
    let source = source.trim_end_matches('/');
    dest == source || dest.starts_with(&format!("{source}/")) || (source.is_empty() && dest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remote_path_has_a_parent_until_the_root() {
        assert_eq!(remote_parent("/var/www/site"), Some("/var/www".into()));
        assert_eq!(remote_parent("/var/www/"), Some("/var".into()));
        assert_eq!(remote_parent("/var"), Some("/".into()));
        assert_eq!(remote_parent("/"), None);
    }

    #[test]
    fn remote_paths_join_with_a_slash() {
        assert_eq!(remote_join("/", "etc"), "/etc");
        assert_eq!(remote_join("/home/deploy", "app"), "/home/deploy/app");
        assert_eq!(remote_name("/home/deploy/app"), "app");
        assert_eq!(remote_name("/home/deploy/app/"), "app");
        assert_eq!(remote_name("/"), "/");
    }

    #[test]
    fn the_tilde_is_the_home_folder_on_a_server() {
        assert_eq!(remote_tilde(""), ".");
        assert_eq!(remote_tilde("~"), ".");
        assert_eq!(remote_tilde("~/logs"), "logs");
        assert_eq!(remote_tilde("/srv"), "/srv");
    }

    #[test]
    fn a_name_is_not_a_path() {
        for windows in [true, false] {
            assert!(check_name("report.txt", windows).is_ok());
            assert!(check_name(".config", windows).is_ok());
            assert_eq!(check_name("", windows), Err("Enter a name.".into()));
            assert!(check_name("..", windows).is_err());
            assert_eq!(check_name("a/b", windows), Err("A name cannot contain “/”.".into()));
            assert!(check_name("a\\b", windows).is_err());
        }
        assert_eq!(check_name("a:b", true), Err("A name cannot contain “:”.".into()));
        assert_eq!(check_name("a:b", false), Ok(()));
        assert!(["report.txt", ".config", "a..b", "..."].iter().all(|name| stays_in_folder(name, true)));
        assert!(["", ".", "..", "a/b", "../x", "/etc/x"].iter().all(|name| !stays_in_folder(name, false)));
        assert!(["..\\x.exe", "C:x.exe", "\\\\server\\x"].iter().all(|name| !stays_in_folder(name, true)));
        // On Linux these are ordinary letters of a name.
        assert!(stays_in_folder("12:30.log", false) && stays_in_folder("a\\b", false));
        // A server has its own rules, whatever the system of this machine.
        assert!(Paths::Remote.accepts("C:a\\b") && !Paths::Remote.accepts("../x"));
        assert!(Paths::Remote.check_name("a:b").is_ok());
        assert_eq!(Paths::Local.accepts("C:a\\b"), !cfg!(windows));
    }

    #[test]
    fn a_folder_cannot_go_into_itself() {
        assert!(inside("/srv/app", "/srv/app", false));
        assert!(inside("/srv/app", "/srv/app/build", false));
        assert!(!inside("/srv/app", "/srv/application", false));
        assert!(!inside("/srv/app", "/srv", false));
        assert!(inside("/home/me/a", "/home/me/a/b", true));
        assert!(!inside("/home/me/a", "/home/me/ab", true));
    }

    #[test]
    fn the_verbatim_prefix_of_windows_is_not_shown() {
        assert_eq!(local_display(Path::new(r"\\?\C:\Users\me")), r"C:\Users\me");
        assert_eq!(local_display(Path::new(r"\\?\UNC\nas\share")), r"\\nas\share");
        assert_eq!(local_display(Path::new("/home/me")), "/home/me");
    }

    #[cfg(unix)]
    #[test]
    fn a_local_path_has_a_parent_until_the_root() {
        assert_eq!(local_parent("/home/me"), Some("/home".into()));
        assert_eq!(local_parent("/home"), Some("/".into()));
        assert_eq!(local_parent("/"), None);
        assert_eq!(local_join("/home", "me"), "/home/me");
        assert_eq!(local_name("/home/me"), "me");
    }
}
