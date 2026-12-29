//! Hosts handed from one book to another, in a file of Ramure's own, and the preview of an import
//! from such a file (guidelines, 9.15, "Importing and exporting hosts").
//!
//! The file holds what the book keeps of a host, never a secret: no password, no passphrase. An
//! import adds hosts, and nothing else: a host of the book is never changed or deleted by it.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::host::{Host, Tunnel, port_of, shown_address};

/// What the file says it is: the import knows a file of Ramure by it.
pub const FORMAT: &str = "ramure-hosts";
/// The version of the file. A later version may add fields, which an earlier Ramure leaves out.
const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostFile {
    pub format: String,
    pub version: u32,
    pub hosts: Vec<Shared>,
}

/// A host as the file holds it: what the book keeps, without its identifier, its date or any secret.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Shared {
    pub alias: String,
    pub hostname: String,
    pub port: u16,
    pub user: String,
    /// `ssh`, or `ftp`; a file of an earlier version, without it, holds SSH hosts.
    pub protocol: String,
    /// For FTP: `explicit`, `implicit` or `none`.
    pub encryption: String,
    pub auth: String,
    pub key_path: String,
    pub group: String,
    pub tags: Vec<String>,
    pub color: String,
    pub startup_command: String,
    pub default_folder: String,
    pub proxy_jump: bool,
    pub log_sessions: bool,
    pub tunnels: Vec<Tunnel>,
}

/// A key under `ssh`, the folder `~/.ssh` of this machine, is written `~/.ssh/name`, which means the
/// same on the machine of whoever gets the file; any other path is kept as it is.
fn portable_key(path: &str, ssh: Option<&Path>) -> String {
    match ssh.and_then(|ssh| Path::new(path).strip_prefix(ssh).ok()) {
        Some(rest) => format!("~/.ssh/{}", rest.to_string_lossy().replace('\\', "/")),
        None => path.to_string(),
    }
}

impl Shared {
    fn of(host: &Host, ssh: Option<&Path>) -> Self {
        Shared {
            alias: host.alias.clone(),
            hostname: host.hostname.clone(),
            port: host.port,
            user: host.user.clone(),
            protocol: if host.protocol == "ftp" { "ftp".into() } else { "ssh".into() },
            encryption: if host.protocol == "ftp" { host.encryption.clone() } else { String::new() },
            auth: host.auth.clone(),
            key_path: portable_key(&host.key_path, ssh),
            group: host.group.clone(),
            tags: host.tags.clone(),
            color: host.color.clone(),
            startup_command: host.startup_command.clone(),
            default_folder: host.default_folder.clone(),
            proxy_jump: host.proxy_jump,
            log_sessions: host.log_sessions,
            tunnels: host.tunnels.clone(),
        }
    }
}

impl From<Shared> for Host {
    fn from(shared: Shared) -> Self {
        let ftp = shared.protocol == "ftp";
        Host {
            alias: shared.alias,
            hostname: shared.hostname,
            // The usual port of the protocol, once the host is saved.
            port: if shared.port == 0 && !ftp { 22 } else { shared.port },
            user: shared.user,
            protocol: if ftp { "ftp".into() } else { "ssh".into() },
            encryption: shared.encryption,
            auth: shared.auth,
            key_path: shared.key_path,
            group: shared.group,
            tags: shared.tags,
            color: shared.color,
            startup_command: shared.startup_command,
            default_folder: shared.default_folder,
            proxy_jump: shared.proxy_jump,
            log_sessions: shared.log_sessions,
            tunnels: shared.tunnels,
            ..Host::default()
        }
    }
}

/// The text of the file for `hosts`, in their order. `ssh` is the folder `~/.ssh` of this machine.
pub fn write(hosts: &[Host], ssh: Option<&Path>) -> String {
    let file = HostFile { format: FORMAT.into(), version: VERSION, hosts: hosts.iter().map(|host| Shared::of(host, ssh)).collect() };
    let mut text = serde_json::to_string_pretty(&file).unwrap_or_default();
    text.push('\n');
    text
}

/// The hosts of a file of Ramure, or why it is not one.
pub fn read(text: &str) -> Result<Vec<Found>, String> {
    let not_ours = || "This is not a file of hosts exported by Ramure.".to_string();
    let value: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| not_ours())?;
    if value.get("format").and_then(|f| f.as_str()) != Some(FORMAT) {
        return Err(not_ours());
    }
    let file: HostFile = serde_json::from_value(value).map_err(|e| format!("This file of hosts cannot be read: {e}."))?;
    Ok(file
        .hosts
        .into_iter()
        .map(|shared| {
            let host = Host::from(shared);
            let refused = (host.alias.trim().is_empty() || host.hostname.trim().is_empty())
                .then(|| "It has no name or no address.".to_string());
            Found { host, refused, password: None, key: None, key_here: false }
        })
        .collect())
}

/// A host found in a source, and what keeps it from coming into the book.
#[derive(Debug, Clone)]
pub struct Found {
    pub host: Host,
    /// Why it cannot come over, said in its row; none when it can.
    pub refused: Option<String>,
    /// A password the source holds: kept, in the system keyring only, when the user asks.
    pub password: Option<String>,
    /// What becomes of a key that OpenSSH cannot read as it is, or that is not on this machine: none
    /// until someone has looked there (`plan_key`).
    pub key: Option<KeyPlan>,
    /// Its key is on this machine: false until someone has looked there.
    pub key_here: bool,
}

/// What an import does with the key a source points to (guidelines, 9.15).
#[derive(Debug, Clone, PartialEq)]
pub enum KeyPlan {
    /// A PuTTY key with no passphrase: converted into `~/.ssh/<name>` as the host is added.
    Convert { source: PathBuf, into: String },
    /// A PuTTY key with a passphrase: the host comes without it.
    Protected { name: String },
    /// Not on this machine: the host comes without it.
    Missing { path: String },
    /// `~/.ssh` has a file of that name already: the host comes without it.
    Taken { name: String, into: String },
}

/// What becomes of the key `path` of a source: none when OpenSSH reads it as it is. `full` is that
/// path on this machine and `text` what the file holds, none when it cannot be read; `taken` says
/// whether there is a key at a path already.
pub fn plan_key(path: &str, full: &Path, text: Option<&str>, taken: impl Fn(&str) -> bool) -> Option<KeyPlan> {
    let path = path.trim();
    if path.is_empty() {
        return None;
    }
    let Some(text) = text else {
        return Some(KeyPlan::Missing { path: path.to_string() });
    };
    let file = full.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
    if !file.to_lowercase().ends_with(".ppk") {
        return None;
    }
    if !text.lines().any(|line| line.trim() == "Encryption: none") {
        return Some(KeyPlan::Protected { name: file });
    }
    let name = file[..file.len() - 4].to_string();
    let into = format!("~/.ssh/{name}");
    if taken(&into) {
        return Some(KeyPlan::Taken { name: file, into });
    }
    Some(KeyPlan::Convert { source: full.to_path_buf(), into })
}

/// What the import would do with a host found: one row of the preview.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    /// Its place among the hosts found.
    pub index: usize,
    /// `added`, `renamed` (its name is taken by another server), `same` (the server is in the
    /// book under another name) or `refused`.
    pub status: &'static str,
    /// The name it takes in the book.
    pub alias: String,
    /// Added: what it is; renamed: what the name is in the book; same: under which name; refused: why.
    pub detail: String,
    /// Checked at first.
    pub checked: bool,
    /// Its key, a PuTTY key, is converted into `~/.ssh` when it is added.
    pub converts: bool,
}

/// The preview of an import.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub rows: Vec<Row>,
    /// The hosts already in the book, under the same name and at the same address: not listed.
    pub up_to_date: usize,
    /// The hosts found with a password.
    pub passwords: usize,
    /// The PuTTY keys that the import converts into `~/.ssh`.
    pub keys: usize,
}

/// The server a host reaches: its protocol, its user, its address and its port.
fn server(host: &Host) -> (bool, String, String, u16) {
    let ftp = host.protocol == "ftp";
    (ftp, host.user.trim().to_string(), host.hostname.trim().to_lowercase(), port_of(host))
}

/// What an added host is, on one line: `deploy@10.0.0.9 · port 2222 · key ~/.ssh/id_ed25519`.
fn summary(found: &Found) -> String {
    let host = &found.host;
    if host.protocol == "ftp" {
        let mut parts = vec![shown_address(host)];
        parts.push(match host.auth.as_str() {
            "anonymous" => "anonymous".into(),
            _ if found.password.is_some() => "password found in the file".into(),
            _ => "password asked when you connect".into(),
        });
        if host.encryption == "none" {
            parts.push("not encrypted".into());
        }
        return parts.join(" · ");
    }
    let mut parts = vec![if host.user.trim().is_empty() { host.hostname.trim().to_string() } else { format!("{}@{}", host.user.trim(), host.hostname.trim()) }];
    if host.port != 22 && host.port != 0 {
        parts.push(format!("port {}", host.port));
    }
    parts.push(match (&found.key, host.auth.as_str()) {
        (Some(KeyPlan::Convert { source, into }), _) => {
            let name = source.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            format!("key {name}, converted to {into}")
        }
        (Some(KeyPlan::Protected { name }), _) => {
            format!("without its key: {name} has a passphrase; export it from PuTTYgen, then import it in “Manage keys…”")
        }
        (Some(KeyPlan::Missing { path }), _) => format!("without its key: {path} is not on this machine; SSH agent and default keys"),
        (Some(KeyPlan::Taken { name, into }), _) => format!("without its key: {into} already exists; import {name} in “Manage keys…” under another name"),
        (None, "keyFile") if !host.key_path.trim().is_empty() => {
            let key = host.key_path.trim();
            if found.key_here { format!("key {key}") } else { format!("key {key}, not found on this machine") }
        }
        (None, "password") if found.password.is_some() => "password found in the file".into(),
        (None, "password") => "password asked when you connect".into(),
        _ => "SSH agent and default keys".into(),
    });
    parts.join(" · ")
}

/// `name (2)`, `name (3)`: the first that `taken` does not have, case aside.
fn free_alias(alias: &str, taken: &HashSet<String>) -> String {
    (2..).map(|n| format!("{alias} ({n})")).find(|candidate| !taken.contains(&candidate.to_lowercase())).unwrap_or_default()
}

/// The plan of an import of `found` into a book that holds `book`: a row per host to add, renamed,
/// already there under another name, or refused, in the order of the source. A host already in the
/// book under the same name and at the same address is counted, not listed.
pub fn plan(found: &[Found], book: &[Host]) -> Preview {
    let mut taken: HashSet<String> = book.iter().map(|h| h.alias.trim().to_lowercase()).collect();
    let mut rows = Vec::new();
    let mut up_to_date = 0;
    for (index, item) in found.iter().enumerate() {
        let host = &item.host;
        let alias = host.alias.trim().to_string();
        if let Some(reason) = &item.refused {
            rows.push(Row { index, status: "refused", alias, detail: reason.clone(), checked: false, converts: false });
            continue;
        }
        let named = book.iter().find(|h| h.alias.trim().eq_ignore_ascii_case(&alias));
        if named.is_some_and(|h| server(h) == server(host)) {
            up_to_date += 1;
            continue;
        }
        let row = if let Some(other) = named.or_else(|| taken.contains(&alias.to_lowercase()).then_some(host)) {
            // The name is taken by another server, in the book or earlier in the same source.
            let fresh = free_alias(&alias, &taken);
            let detail = if named.is_some() {
                format!("{alias} is {} in the book · this one is {}", shown_address(other), shown_address(host))
            } else {
                format!("{alias} comes twice in the file · this one is {}", shown_address(host))
            };
            Row { index, status: "renamed", alias: fresh, detail, checked: true, converts: false }
        } else if let Some(same) = book.iter().find(|h| server(h) == server(host)) {
            Row { index, status: "same", alias: alias.clone(), detail: format!("Already in the book as “{}”.", same.alias.trim()), checked: false, converts: false }
        } else {
            Row { index, status: "added", alias: alias.clone(), detail: summary(item), checked: true, converts: false }
        };
        taken.insert(row.alias.to_lowercase());
        let converts = row.status != "refused" && matches!(item.key, Some(KeyPlan::Convert { .. }));
        rows.push(Row { converts, ..row });
    }
    // What the rows that can be checked carry: a host already in the book is not one of them.
    let listed: Vec<&Found> = rows.iter().filter(|r| r.status != "refused").map(|r| &found[r.index]).collect();
    let passwords = listed.iter().filter(|f| f.password.is_some()).count();
    let keys = listed.iter().filter(|f| matches!(f.key, Some(KeyPlan::Convert { .. }))).count();
    Preview { rows, up_to_date, passwords, keys }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(alias: &str, user: &str, hostname: &str, port: u16) -> Host {
        Host { alias: alias.into(), user: user.into(), hostname: hostname.into(), port, protocol: "ssh".into(), auth: "auto".into(), ..Host::default() }
    }

    fn found(host: Host) -> Found {
        Found { host, refused: None, password: None, key: None, key_here: false }
    }

    #[test]
    fn an_ftp_host_goes_through_a_file_with_its_protocol_and_its_encryption() {
        let mut site = host("site", "u123", "ftp.example.com", 0);
        site.protocol = "ftp".into();
        site.encryption = "none".into();
        site.auth = "password".into();
        let found = read(&write(std::slice::from_ref(&site), None)).unwrap();
        assert_eq!((found[0].host.protocol.as_str(), found[0].host.encryption.as_str(), found[0].host.port), ("ftp", "none", 0));
        assert_eq!(summary(&found[0]), "ftp://u123@ftp.example.com · password asked when you connect · not encrypted");
        // An earlier file, without a protocol, holds SSH hosts.
        let old = r#"{"format": "ramure-hosts", "version": 1, "hosts": [{"alias": "web", "hostname": "10.0.0.9"}]}"#;
        assert_eq!(read(old).unwrap()[0].host.protocol, "ssh");
    }

    #[test]
    fn a_file_holds_the_hosts_without_their_id_nor_any_secret() {
        let mut web = host("web", "deploy", "10.0.0.9", 2222);
        web.id = "abc".into();
        web.updated_at = 42;
        web.group = "Production".into();
        web.tags = vec!["nginx".into()];
        web.default_folder = "/var/www".into();
        let text = write(&[web.clone()], None);
        assert!(text.contains("\"defaultFolder\": \"/var/www\""));
        assert!(text.contains("\"format\": \"ramure-hosts\""));
        assert!(!text.contains("abc") && !text.contains("updatedAt"));
        let back = read(&text).unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].host, Host { id: String::new(), updated_at: 0, ..web });
        assert!(back[0].password.is_none());
    }

    #[test]
    fn a_key_of_the_ssh_folder_is_written_from_the_home_folder() {
        let ssh = Path::new("/home/ada/.ssh");
        assert_eq!(portable_key("/home/ada/.ssh/id_ed25519", Some(ssh)), "~/.ssh/id_ed25519");
        assert_eq!(portable_key("/home/ada/.ssh/work/id", Some(ssh)), "~/.ssh/work/id");
        assert_eq!(portable_key("/srv/keys/id", Some(ssh)), "/srv/keys/id");
        assert_eq!(portable_key("/home/ada/.ssh/id_ed25519", None), "/home/ada/.ssh/id_ed25519");
    }

    #[test]
    fn a_file_of_another_kind_is_refused() {
        assert_eq!(read("{\"hosts\": []}").unwrap_err(), "This is not a file of hosts exported by Ramure.");
        assert_eq!(read("<xml/>").unwrap_err(), "This is not a file of hosts exported by Ramure.");
        let nameless = read("{\"format\":\"ramure-hosts\",\"version\":1,\"hosts\":[{\"hostname\":\"x\"}]}").unwrap();
        assert_eq!(nameless[0].refused.as_deref(), Some("It has no name or no address."));
    }

    #[test]
    fn the_preview_adds_renames_points_out_the_same_server_and_counts_the_rest() {
        let book = vec![host("web", "deploy", "10.0.0.9", 22), host("staging", "root", "10.0.0.5", 2222)];
        let source = vec![
            found(host("web", "deploy", "10.0.0.9", 22)),     // the same: counted
            found(host("Web", "root", "10.0.0.1", 22)),       // the name of another server
            found(host("stage", "root", "10.0.0.5", 2222)),   // a server already in the book
            found(host("db", "postgres", "10.0.0.7", 5432)),  // new
            found(host("db", "postgres", "10.0.0.8", 22)),    // twice in the file
            Found { refused: Some("FTP is not supported.".into()), ..found(host("ftp", "", "ftp.example", 21)) },
        ];
        let preview = plan(&source, &book);
        assert_eq!(preview.up_to_date, 1);
        let said: Vec<_> = preview.rows.iter().map(|r| (r.status, r.alias.as_str(), r.checked)).collect();
        assert_eq!(
            said,
            vec![("renamed", "Web (2)", true), ("same", "stage", false), ("added", "db", true), ("renamed", "db (2)", true), ("refused", "ftp", false)]
        );
        assert_eq!(preview.rows[0].detail, "Web is deploy@10.0.0.9 in the book · this one is root@10.0.0.1");
        assert_eq!(preview.rows[1].detail, "Already in the book as “staging”.");
        assert_eq!(preview.rows[2].detail, "postgres@10.0.0.7 · port 5432 · SSH agent and default keys");
        assert_eq!(preview.rows[3].detail, "db comes twice in the file · this one is postgres@10.0.0.8");
    }

    #[test]
    fn a_putty_key_is_converted_unless_protected_missing_or_its_name_taken() {
        let full = Path::new("/keys/id_web.ppk");
        let plan = |path: &str, text: Option<&str>, taken: bool| plan_key(path, full, text, |_| taken);
        let open = Some("PuTTY-User-Key-File-3: ssh-ed25519\nEncryption: none\n");
        assert_eq!(plan("/keys/id_web.ppk", open, false), Some(KeyPlan::Convert { source: full.into(), into: "~/.ssh/id_web".into() }));
        assert_eq!(plan("/keys/id_web.ppk", open, true), Some(KeyPlan::Taken { name: "id_web.ppk".into(), into: "~/.ssh/id_web".into() }));
        let locked = Some("PuTTY-User-Key-File-3: ssh-ed25519\nEncryption: aes256-cbc\n");
        assert_eq!(plan("/keys/id_web.ppk", locked, false), Some(KeyPlan::Protected { name: "id_web.ppk".into() }));
        assert_eq!(plan(" /keys/id_web.ppk ", None, false), Some(KeyPlan::Missing { path: "/keys/id_web.ppk".into() }));
        assert_eq!(plan("", None, false), None);
        // OpenSSH reads it as it is.
        assert_eq!(plan_key("~/.ssh/id", Path::new("/home/ada/.ssh/id"), Some("-----BEGIN OPENSSH PRIVATE KEY-----\n"), |_| true), None);
    }

    #[test]
    fn the_row_of_a_host_says_what_becomes_of_its_key() {
        let mut web = host("web", "deploy", "10.0.0.9", 22);
        web.auth = "keyFile".into();
        web.key_path = "~/.ssh/id_web".into();
        let said = |key: Option<KeyPlan>, key_here: bool| summary(&Found { key, key_here, ..found(web.clone()) });
        assert_eq!(said(None, true), "deploy@10.0.0.9 · key ~/.ssh/id_web");
        assert_eq!(said(None, false), "deploy@10.0.0.9 · key ~/.ssh/id_web, not found on this machine");
        let convert = KeyPlan::Convert { source: "/keys/id_web.ppk".into(), into: "~/.ssh/id_web".into() };
        assert_eq!(said(Some(convert), true), "deploy@10.0.0.9 · key id_web.ppk, converted to ~/.ssh/id_web");
    }
}
