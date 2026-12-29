//! The file `~/.ssh/config`: what changes in its text is decided by the domain. The old file is
//! copied to `config.ramure.bak` before writing.

use std::fs;
use std::path::{Path, PathBuf};

use ramure_domain::hosts::ports::secondary::{SshConfig, Unread};

use super::OpenSsh;

fn backup_path(path: &Path) -> PathBuf {
    path.with_file_name("config.ramure.bak")
}

impl OpenSsh {
    fn config(&self) -> Result<PathBuf, String> {
        Ok(self.folder()?.join("config"))
    }
}

impl SshConfig for OpenSsh {
    fn read(&self) -> Result<Option<String>, Unread> {
        let path = self.config().map_err(Unread::NoHome)?;
        let shown = path.display().to_string();
        match fs::read(&path) {
            Ok(bytes) => String::from_utf8(bytes).map(Some).map_err(|_| Unread::NotText { path: shown }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Unread::Refused { path: shown, said: e.to_string() }),
        }
    }

    fn replace(&self, text: &str) -> Result<Option<String>, String> {
        let path = self.config()?;
        let backup = if path.exists() {
            let copy = backup_path(&path);
            fs::copy(&path, &copy).map_err(|e| format!("The old file could not be copied, and nothing was written: check that ~/.ssh is not read-only, then try again. ({e})"))?;
            Some(copy.display().to_string())
        } else {
            None
        };
        write(&path, text)?;
        Ok(backup)
    }

    fn restore(&self, had_backup: bool) -> Result<(), String> {
        let path = self.config()?;
        if had_backup {
            let old = fs::read_to_string(backup_path(&path)).map_err(|e| {
                format!("~/.ssh/config.ramure.bak could not be read: put it back in place of ~/.ssh/config by hand. ({e})")
            })?;
            write(&path, &old)
        } else {
            fs::remove_file(&path).map_err(|e| format!("~/.ssh/config could not be removed: delete it by hand. ({e})"))
        }
    }
}

/// Writes `text` in place of `path`, through a file beside it that is renamed: ssh never reads a
/// file written halfway.
fn write(path: &Path, text: &str) -> Result<(), String> {
    let failed = |e: std::io::Error| {
        format!("~/.ssh/config could not be written: check that neither the file nor ~/.ssh is read-only, then try again. ({e})")
    };
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(failed)?;
    }
    let temporary = path.with_file_name("config.ramure.tmp");
    fs::write(&temporary, text).map_err(failed)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // ssh refuses a file that others can write: the one from before keeps its permissions.
        let mode = fs::metadata(path).map(|m| m.permissions().mode() & 0o777).unwrap_or(0o600) & !0o022;
        let _ = fs::set_permissions(&temporary, fs::Permissions::from_mode(mode));
    }
    fs::rename(&temporary, path).map_err(|e| {
        let _ = fs::remove_file(&temporary);
        failed(e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secondary::memory::hosts::MemoryBook;
    use crate::secondary::system::System;
    use ramure_domain::hosts::model::host::Host;
    use ramure_domain::hosts::ports::primary::ExchangeHosts;
    use ramure_domain::hosts::use_cases::Book;
    use ramure_domain::hosts::use_cases::exchange_hosts::Exchange;
    use ramure_domain::shared::model::user::User;
    use std::sync::Arc;

    const FILE: &str = "\
# My servers
Host vps
    HostName vps.example.net
";

    /// Exporting and undoing as the application does, in this home folder.
    fn exchange(home: &Path) -> Exchange {
        let user = User { name: "ada".into(), home: Some(home.to_path_buf()) };
        let new = Host { id: "1".into(), alias: "new".into(), hostname: "10.0.0.9".into(), port: 22, auth: "auto".into(), ..Host::default() };
        let openssh = Arc::new(OpenSsh(user.clone()));
        Exchange::new(
            Book { hosts: Arc::new(MemoryBook::of(vec![new])), clock: Arc::new(System), ids: Arc::new(System) },
            openssh.clone(),
            openssh,
            Arc::new(crate::secondary::memory::hosts::MemoryFiles::default()),
            Arc::new(crate::secondary::memory::hosts::MemorySecrets::default()),
            user,
        )
    }

    #[test]
    fn exports_copies_the_old_file_and_undoes() {
        let home = std::env::temp_dir().join(format!("ramure-export-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let path = home.join(".ssh").join("config");
        let hosts = exchange(&home);

        // Without a file: it is created, and undoing removes it.
        let done = hosts.export_ssh_config(&["1".into()]).unwrap();
        assert_eq!(done.count, 1);
        assert!(done.backup.is_none());
        assert!(fs::read_to_string(&path).unwrap().contains("Host new"));
        hosts.undo_ssh_config(&done.written, false).unwrap();
        assert!(!path.exists());

        // With a file: the copy keeps it, undoing puts it back.
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, FILE).unwrap();
        let done = hosts.export_ssh_config(&["1".into()]).unwrap();
        assert_eq!(done.backup, Some(backup_path(&path).display().to_string()));
        assert_eq!(fs::read_to_string(backup_path(&path)).unwrap(), FILE);
        // A file edited since the export is not replaced.
        fs::write(&path, format!("{}# edited\n", done.written)).unwrap();
        assert!(hosts.undo_ssh_config(&done.written, true).unwrap_err().contains("has changed"));
        fs::write(&path, &done.written).unwrap();
        hosts.undo_ssh_config(&done.written, true).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), FILE);
        // Nothing to write: refused, nothing moves.
        let current = fs::read_to_string(&path).unwrap();
        assert!(hosts.export_ssh_config(&[]).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), current);
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn a_file_that_cannot_be_read_says_why() {
        let home = std::env::temp_dir().join(format!("ramure-unread-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let file = OpenSsh(User { name: "ada".into(), home: Some(home.clone()) });
        assert_eq!(file.read(), Ok(None));
        let path = home.join(".ssh").join("config");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, [0xFF, 0xFE, 0x00, 0xD8]).unwrap();
        assert_eq!(file.read(), Err(Unread::NotText { path: path.display().to_string() }));
        let _ = fs::remove_dir_all(&home);
        assert!(matches!(OpenSsh(User::default()).read(), Err(Unread::NoHome(_))));
    }
}
