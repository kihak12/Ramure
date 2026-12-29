//! Importing hosts into the book, from the file or the folder the user chose, and exporting them to a
//! file: what the files hold and what an import does is decided by the domain (`hostfile`).

use std::sync::Mutex;

use ramure_domain::hosts::model::host::Host;
use ramure_domain::hosts::model::hostfile::{self, Found, KeyPlan, Preview, Row, plan};
use ramure_domain::hosts::model::{filezilla, putty};
use ramure_domain::hosts::ports::secondary::HostFiles;
use serde::Serialize;
use tauri::State;

use super::config;
use super::store::Store;
/// The import read, waiting for the user to choose: the passwords it holds stay here, never in the
/// interface.
#[derive(Default)]
pub struct Pending(Mutex<Option<(Vec<Found>, Vec<Row>)>>);

/// What an import added.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Imported {
    pub added: usize,
    /// The passwords that the keyring refused to keep.
    pub passwords_refused: usize,
    /// The keys converted into `~/.ssh`, and those that could not be, whose hosts came without them.
    pub keys_converted: usize,
    pub keys_failed: Vec<String>,
}

/// Adds the hosts of the rows `chosen`, under the names of their rows; with `remember`, the
/// passwords they carry go into the system keyring.
pub fn apply(store: &Store, found: &[Found], rows: &[Row], chosen: &[usize], remember: bool) -> Result<Imported, String> {
    let mut done = Imported { added: 0, passwords_refused: 0, keys_converted: 0, keys_failed: Vec::new() };
    let ssh_dir = config::home().map(|home| home.join(".ssh"));
    for row in rows.iter().filter(|r| r.status != "refused" && chosen.contains(&r.index)) {
        let Some(item) = found.get(row.index) else { continue };
        let mut host = Host { id: String::new(), alias: row.alias.clone(), ..item.host.clone() };
        // A key OpenSSH cannot read as it is: converted, or the host comes without it.
        let converted = match (&item.key, &ssh_dir) {
            (Some(KeyPlan::Convert { source, .. }), Some(dir)) => match super::keyfiles::import_in(dir, source) {
                Ok(key) => {
                    done.keys_converted += 1;
                    Some(key.path)
                }
                Err(e) => {
                    done.keys_failed.push(format!("{}: {e}", host.alias));
                    None
                }
            },
            _ => None,
        };
        if item.key.is_some() {
            match converted {
                Some(path) => (host.auth, host.key_path) = ("keyFile".into(), path),
                None => (host.auth, host.key_path) = ("auto".into(), String::new()),
            }
        }
        let saved = store.save(host)?;
        done.added += 1;
        if let (true, Some(password)) = (remember, &item.password) {
            if super::secrets::keep_now(&super::store::password_account(&saved), password).is_err() {
                done.passwords_refused += 1;
            }
        }
    }
    Ok(done)
}

/// Writes the hosts `ids`, in the order of the book, into the file `path`.
#[tauri::command]
pub fn hosts_file_export(store: State<'_, Store>, files: State<'_, Box<dyn HostFiles>>, ids: Vec<String>, path: String) -> Result<usize, String> {
    let hosts: Vec<Host> = store.list()?.into_iter().filter(|h| ids.contains(&h.id)).collect();
    let ssh = config::home().map(|home| home.join(".ssh"));
    files.write_text(&path, &hostfile::write(&hosts, ssh.as_deref()))?;
    Ok(hosts.len())
}

/// Reads a source of hosts and says what its import would do. `source`: `ramure`, `filezilla` or `putty`.
#[tauri::command]
pub fn hosts_import_preview(
    store: State<'_, Store>,
    files: State<'_, Box<dyn HostFiles>>,
    pending: State<'_, Pending>,
    source: String,
    path: String,
) -> Result<Preview, String> {
    let mut found = match source.as_str() {
        "ramure" => hostfile::read(&files.read_text(&path)?)?,
        "filezilla" => filezilla::read(&files.read_text(&path)?)?,
        // A folder of session files on Linux, a .reg export on Windows.
        "putty" if files.is_folder(&path) => putty::read_files(files.texts_of(&path)?)?,
        "putty" => putty::read_reg(&files.read_bytes(&path)?)?,
        _ => return Err(format!("Unknown source: {source}.")),
    };
    files.find_keys(&mut found);
    // A key that a file of Ramure names was one that OpenSSH reads.
    if source != "ramure" {
        files.plan_keys(&mut found);
    }
    let preview = plan(&found, &store.list()?);
    if let Ok(mut held) = pending.0.lock() {
        *held = Some((found, preview.rows.clone()));
    }
    Ok(preview)
}

/// Adds the hosts of the rows `chosen` of the last preview. Off the main thread: the keyring may
/// take a moment to answer.
#[tauri::command]
pub async fn hosts_import_apply(store: State<'_, Store>, pending: State<'_, Pending>, chosen: Vec<usize>, remember_passwords: bool) -> Result<Imported, String> {
    let held = pending.0.lock().map_err(|_| "The import was lost: choose the file again.".to_string())?.take();
    let (found, rows) = held.ok_or("The import was lost: choose the file again.")?;
    apply(&store, &found, &rows, &chosen, remember_passwords)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;
    use crate::secondary::system::imports::SystemHostFiles;
    use ramure_domain::hosts::model::host::Tunnel;
    use ramure_domain::hosts::model::hostfile::{HostFile, Shared};

    fn host(alias: &str, user: &str, hostname: &str, port: u16) -> Host {
        Host { alias: alias.into(), user: user.into(), hostname: hostname.into(), port, protocol: "ssh".into(), auth: "auto".into(), ..Host::default() }
    }

    fn found(host: Host) -> Found {
        Found { host, refused: None, password: None, key: None, key_here: false }
    }

    #[test]
    fn an_import_adds_the_rows_chosen_under_their_names() {
        let store = Store::in_memory().unwrap();
        store.save(host("web", "deploy", "10.0.0.9", 22)).unwrap();
        let source = vec![found(host("web", "root", "10.0.0.1", 22)), found(host("db", "postgres", "10.0.0.7", 22)), found(host("cache", "", "10.0.0.3", 22))];
        let preview = plan(&source, &store.list().unwrap());
        let done = apply(&store, &source, &preview.rows, &[0, 1], false).unwrap();
        assert_eq!(done.added, 2);
        let mut aliases: Vec<_> = store.list().unwrap().into_iter().map(|h| h.alias).collect();
        aliases.sort();
        assert_eq!(aliases, vec!["db", "web", "web (2)"]);
    }

    #[test]
    fn a_host_whose_key_cannot_come_is_added_without_it() {
        let store = Store::in_memory().unwrap();
        let mut web = host("web", "deploy", "10.0.0.9", 22);
        web.auth = "keyFile".into();
        web.key_path = "/nowhere/id.ppk".into();
        let mut source = vec![found(web)];
        SystemHostFiles.plan_keys(&mut source);
        let preview = plan(&source, &[]);
        assert_eq!(preview.rows[0].detail, "deploy@10.0.0.9 · without its key: /nowhere/id.ppk is not on this machine; SSH agent and default keys");
        assert_eq!(preview.keys, 0);
        apply(&store, &source, &preview.rows, &[0], false).unwrap();
        let saved = store.list().unwrap().remove(0);
        assert_eq!((saved.auth.as_str(), saved.key_path.as_str()), ("auto", ""));
    }

    #[test]
    fn a_password_goes_into_the_keyring_only_when_asked() {
        let store = Store::in_memory().unwrap();
        let mut sftp = host("files", "alice", "files.example", 22);
        sftp.auth = "password".into();
        let source = vec![Found { password: Some("s3cret".into()), ..found(sftp) }];
        let preview = plan(&source, &[]);
        assert_eq!(preview.passwords, 1);
        // Already in the book: no row, and no password to remember.
        let mut there = host("files", "alice", "files.example", 22);
        there.auth = "password".into();
        assert_eq!(plan(&source, &[there]).passwords, 0);
        assert_eq!(preview.rows[0].detail, "alice@files.example · password found in the file");
        apply(&store, &source, &preview.rows, &[0], false).unwrap();
        let saved = store.list().unwrap().remove(0);
        let account = |h: &Host| super::super::store::password_account(h);
        assert_eq!(super::super::secrets::held_now(&account(&saved)), None);
        let other = Store::in_memory().unwrap();
        apply(&other, &source, &preview.rows, &[0], true).unwrap();
        let saved = other.list().unwrap().remove(0);
        assert_eq!(super::super::secrets::held_now(&account(&saved)).as_deref(), Some("s3cret"));
    }

    #[test]
    fn the_json_is_frozen() {
        let shared = || Shared {
            alias: "web".into(),
            hostname: "example.org".into(),
            port: 22,
            user: "ada".into(),
            protocol: "ssh".into(),
            encryption: "explicit".into(),
            auth: "key".into(),
            key_path: "~/.ssh/id_ed25519".into(),
            group: "Production".into(),
            tags: vec!["eu".into()],
            color: "blue".into(),
            startup_command: "htop".into(),
            default_folder: "/srv/www".into(),
            proxy_jump: true,
            log_sessions: true,
            tunnels: vec![Tunnel::default()],
        };
        frozen::received("hosts", "Shared", &[shared()]);
        frozen::received("hosts", "HostFile", &[HostFile { format: "ramure-hosts".into(), version: 1, hosts: vec![shared()] }]);
        let row = || Row { index: 1, status: "renamed", alias: "web 2".into(), detail: "ada@example.org".into(), checked: true, converts: false };
        frozen::sent("hosts", "Row (host file)", &[row()]);
        frozen::sent("hosts", "Preview", &[Preview { rows: vec![row()], up_to_date: 1, passwords: 2, keys: 3 }]);
        frozen::sent("hosts", "Imported", &[Imported { added: 4, passwords_refused: 1, keys_converted: 2, keys_failed: vec!["web: the key cannot be read.".into()] }]);
    }
}
