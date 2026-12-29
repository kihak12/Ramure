//! Writing `~/.ssh/config` when hosts of the book are exported to it: what changes in its text is
//! decided by the domain (`ssh_config_export`). The old file is copied to `config.ramure.bak`
//! before writing.

use std::fs;
use std::path::{Path, PathBuf};

use ramure_domain::hosts::model::host::Host;
use ramure_domain::hosts::model::ssh_config_export::{Row, apply, plan};
use serde::Serialize;
use tauri::State;

use super::config;
use super::store::Store;

fn config_path() -> Result<PathBuf, String> {
    config::home().map(|home| home.join(".ssh").join("config")).ok_or_else(|| "Home folder not found: neither USERPROFILE (Windows) nor HOME (Linux) is set. Set one, then restart Ramure.".to_string())
}

fn backup_path(path: &Path) -> PathBuf {
    path.with_file_name("config.ramure.bak")
}

fn read(path: &Path) -> Result<String, String> {
    match fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes).map_err(|_| {
            "~/.ssh/config is not in UTF-8: save it as UTF-8 in an editor, then try again.".to_string()
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("~/.ssh/config could not be read: check that your account can read it, then open the dialog again. ({e})")),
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exported {
    pub count: usize,
    /// The copy of the old file, if there was one.
    pub backup: Option<String>,
    /// The text written: undoing puts the old file back only if this one has not changed since.
    pub written: String,
}

pub fn export_to(path: &Path, hosts: &[Host], chosen: &[String]) -> Result<Exported, String> {
    let before = read(path)?;
    let (text, count) = apply(&before, hosts, chosen);
    if count == 0 {
        return Err("None of the checked hosts needs to be written: the file has changed in the meantime. Close the dialog and open it again.".into());
    }
    let backup = if path.exists() {
        let copy = backup_path(path);
        fs::copy(path, &copy).map_err(|e| format!("The old file could not be copied, and nothing was written: check that ~/.ssh is not read-only, then try again. ({e})"))?;
        Some(copy.display().to_string())
    } else {
        None
    };
    write(path, &text)?;
    Ok(Exported { count, backup, written: text })
}

pub fn undo_at(path: &Path, written: &str, had_backup: bool) -> Result<(), String> {
    if read(path)? != written {
        return Err("~/.ssh/config has changed since the export: it was left as it is. The old file is in ~/.ssh/config.ramure.bak.".into());
    }
    if had_backup {
        let old = fs::read_to_string(backup_path(path)).map_err(|e| {
            format!("~/.ssh/config.ramure.bak could not be read: put it back in place of ~/.ssh/config by hand. ({e})")
        })?;
        write(path, &old)
    } else {
        fs::remove_file(path).map_err(|e| format!("~/.ssh/config could not be removed: delete it by hand. ({e})"))
    }
}

/// The SSH hosts of the book: an FTP host has nothing to do in `~/.ssh/config`.
fn ssh_hosts(store: &Store) -> Result<Vec<Host>, String> {
    Ok(store.list()?.into_iter().filter(|h| h.protocol != "ftp").collect())
}

/// The hosts of the book to consider: all of them, or those of `ids`.
fn hosts_of(store: &Store, ids: &Option<Vec<String>>) -> Result<Vec<Host>, String> {
    let hosts = ssh_hosts(store)?;
    Ok(match ids {
        Some(ids) => hosts.into_iter().filter(|h| ids.contains(&h.id)).collect(),
        None => hosts,
    })
}

#[tauri::command]
pub fn ssh_config_preview(store: State<'_, Store>, ids: Option<Vec<String>>) -> Result<Vec<Row>, String> {
    let text = read(&config_path()?)?;
    Ok(plan(&text, &hosts_of(&store, &ids)?))
}

#[tauri::command]
pub fn ssh_config_export(store: State<'_, Store>, ids: Vec<String>) -> Result<Exported, String> {
    // The whole book, so that two hosts with the same name see each other.
    export_to(&config_path()?, &ssh_hosts(&store)?, &ids)
}

#[tauri::command]
pub fn ssh_config_undo(written: String, had_backup: bool) -> Result<(), String> {
    undo_at(&config_path()?, &written, had_backup)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;

    fn host(id: &str, alias: &str, hostname: &str) -> Host {
        Host { id: id.into(), alias: alias.into(), hostname: hostname.into(), port: 22, auth: "auto".into(), ..Host::default() }
    }

    const FILE: &str = "\
# My servers
Host vps
    HostName vps.example.net
";

    #[test]
    fn exports_copies_the_old_file_and_undoes() {
        let dir = std::env::temp_dir().join(format!("ramure-export-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join(".ssh").join("config");
        let hosts = vec![host("1", "new", "10.0.0.9")];

        // Without a file: it is created, and undoing removes it.
        let done = export_to(&path, &hosts, &["1".into()]).unwrap();
        assert_eq!(done.count, 1);
        assert!(done.backup.is_none());
        assert!(fs::read_to_string(&path).unwrap().contains("Host new"));
        undo_at(&path, &done.written, false).unwrap();
        assert!(!path.exists());

        // With a file: the copy keeps it, undoing puts it back.
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, FILE).unwrap();
        let done = export_to(&path, &hosts, &["1".into()]).unwrap();
        assert_eq!(fs::read_to_string(backup_path(&path)).unwrap(), FILE);
        // A file edited since the export is not replaced.
        fs::write(&path, format!("{}# edited\n", done.written)).unwrap();
        assert!(undo_at(&path, &done.written, true).unwrap_err().contains("has changed"));
        fs::write(&path, &done.written).unwrap();
        undo_at(&path, &done.written, true).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), FILE);
        // Nothing to write: refused, nothing moves.
        let current = fs::read_to_string(&path).unwrap();
        assert!(export_to(&path, &hosts, &[]).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), current);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_json_is_frozen() {
        frozen::sent("hosts", "Row (export)", &[Row { id: "h1".into(), alias: "web".into(), status: "added", detail: "ada@example.org".into() }]);
        let exported = |backup: Option<&str>| Exported { count: 2, backup: backup.map(String::from), written: "Host web\n".into() };
        frozen::sent("hosts", "Exported", &[exported(Some("/home/ada/.ssh/config.bak")), exported(None)]);
    }
}
