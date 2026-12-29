//! The host book, its keys and its secrets. A command that may wait, for the keyring or for a
//! passphrase to be computed, is async: the window stays free.

use std::sync::Arc;

use ramure_domain::hosts::model::host::Host;
use ramure_domain::hosts::model::hostfile::Preview;
use ramure_domain::hosts::model::key::KeyInfo;
use ramure_domain::hosts::model::reports::{Defaults, Exported, ImportReport, Imported};
use ramure_domain::hosts::model::secret::Secret;
use ramure_domain::hosts::model::ssh_config_export::Row;
use ramure_domain::hosts::ports::primary::{ExchangeHosts, ManageHosts, ManageKeys, ManageSecrets};
use tauri::{AppHandle, Manager, State};

// --- The host book -------------------------------------------------------------------------------

#[tauri::command]
pub fn hosts_list(hosts: State<'_, Arc<dyn ManageHosts>>) -> Result<Vec<Host>, String> {
    hosts.list()
}

#[tauri::command]
pub fn host_save(hosts: State<'_, Arc<dyn ManageHosts>>, host: Host) -> Result<Host, String> {
    hosts.save(host)
}

#[tauri::command]
pub fn host_delete(hosts: State<'_, Arc<dyn ManageHosts>>, id: String) -> Result<(), String> {
    hosts.delete(&id)
}

#[tauri::command]
pub fn ssh_defaults(hosts: State<'_, Arc<dyn ManageHosts>>) -> Defaults {
    hosts.defaults()
}

#[tauri::command]
pub fn certificate_trusted(hosts: State<'_, Arc<dyn ManageHosts>>, host: String, port: u16) -> bool {
    hosts.certificate_trusted(&host, port)
}

#[tauri::command]
pub fn certificate_forget(hosts: State<'_, Arc<dyn ManageHosts>>, host: String, port: u16) -> Result<(), String> {
    hosts.forget_certificate(&host, port)
}

// --- Import and export ---------------------------------------------------------------------------

#[tauri::command]
pub fn hosts_import(exchange: State<'_, Arc<dyn ExchangeHosts>>) -> Result<ImportReport, String> {
    exchange.import_ssh_config()
}

#[tauri::command]
pub fn ssh_config_preview(exchange: State<'_, Arc<dyn ExchangeHosts>>, ids: Option<Vec<String>>) -> Result<Vec<Row>, String> {
    exchange.preview_ssh_config(ids.as_deref())
}

#[tauri::command]
pub fn ssh_config_export(exchange: State<'_, Arc<dyn ExchangeHosts>>, ids: Vec<String>) -> Result<Exported, String> {
    exchange.export_ssh_config(&ids)
}

#[tauri::command]
pub fn ssh_config_undo(exchange: State<'_, Arc<dyn ExchangeHosts>>, written: String, had_backup: bool) -> Result<(), String> {
    exchange.undo_ssh_config(&written, had_backup)
}

#[tauri::command]
pub fn hosts_file_export(exchange: State<'_, Arc<dyn ExchangeHosts>>, ids: Vec<String>, path: String) -> Result<usize, String> {
    exchange.export_file(&ids, &path)
}

#[tauri::command]
pub fn hosts_import_preview(exchange: State<'_, Arc<dyn ExchangeHosts>>, source: String, path: String) -> Result<Preview, String> {
    exchange.preview_import(&source, &path)
}

#[tauri::command]
pub async fn hosts_import_apply(exchange: State<'_, Arc<dyn ExchangeHosts>>, chosen: Vec<usize>, remember_passwords: bool) -> Result<Imported, String> {
    exchange.import(&chosen, remember_passwords).await
}

// --- The keys ------------------------------------------------------------------------------------

#[tauri::command]
pub fn ssh_keys_list(keys: State<'_, Arc<dyn ManageKeys>>) -> Result<Vec<KeyInfo>, String> {
    keys.list()
}

#[tauri::command]
pub async fn ssh_key_generate(keys: State<'_, Arc<dyn ManageKeys>>, name: String, passphrase: String, comment: String) -> Result<KeyInfo, String> {
    let keys = keys.inner().clone();
    // Encrypting a key with a passphrase takes a moment.
    tauri::async_runtime::spawn_blocking(move || keys.generate(&name, &passphrase, &comment))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn ssh_key_import(keys: State<'_, Arc<dyn ManageKeys>>, path: String) -> Result<KeyInfo, String> {
    let keys = keys.inner().clone();
    tauri::async_runtime::spawn_blocking(move || keys.import(&path)).await.map_err(|e| e.to_string())?
}

// --- The secrets ---------------------------------------------------------------------------------

/// Tauri gives a `State` only to an async command that returns a `Result`; these two do not.
fn secrets(app: &AppHandle) -> Arc<dyn ManageSecrets> {
    app.state::<Arc<dyn ManageSecrets>>().inner().clone()
}

#[tauri::command]
pub async fn secrets_available(app: AppHandle) -> bool {
    secrets(&app).available().await
}

/// For each secret of `secrets`, in order: true if it is kept. Its value does not leave the core.
#[tauri::command]
pub async fn secrets_held(app: AppHandle, secrets: Vec<Secret>) -> Vec<bool> {
    self::secrets(&app).held(&secrets).await
}

#[tauri::command]
pub async fn secret_forget(app: AppHandle, secret: Secret) -> Result<(), String> {
    secrets(&app).forget(&secret).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;
    use ramure_domain::hosts::model::host::{Tunnel, TunnelKind};
    use ramure_domain::hosts::model::hostfile::{self, HostFile, Shared};
    use ramure_domain::hosts::model::ssh_config::HostEntry;

    #[test]
    fn the_json_of_the_book_is_frozen() {
        frozen::received("hosts", "TunnelKind", &[TunnelKind::Local, TunnelKind::Remote, TunnelKind::Socks]);
        let tunnel = || Tunnel {
            id: "t1".into(),
            name: "Database".into(),
            kind: TunnelKind::Remote,
            listen_port: 5432,
            target_host: "db.example.org".into(),
            target_port: 5433,
            bind_any: true,
            autostart: true,
        };
        frozen::received("hosts", "Tunnel", &[tunnel()]);
        frozen::received("hosts", "Host", &[Host {
            id: "h1".into(),
            alias: "web".into(),
            hostname: "example.org".into(),
            port: 2222,
            user: "ada".into(),
            protocol: "ftp".into(),
            encryption: "implicit".into(),
            auth: "password".into(),
            key_path: "~/.ssh/id_ed25519".into(),
            group: "Production".into(),
            tags: vec!["eu".into()],
            color: "blue".into(),
            startup_command: "htop".into(),
            default_folder: "/srv/www".into(),
            proxy_jump: true,
            log_sessions: true,
            tunnels: vec![tunnel()],
            updated_at: 1_700_000_000,
        }]);
        frozen::sent("hosts", "ImportReport", &[ImportReport { added: 2, skipped: 1 }]);
        let entry = HostEntry { alias: "web".into(), hostname: "example.org".into(), user: Some("ada".into()), port: 22, identity_file: Some("~/.ssh/id_ed25519".into()), proxy_jump: true };
        frozen::sent("hosts", "HostEntry", &[entry.clone(), HostEntry { user: None, identity_file: None, ..entry }]);
        let host = HostEntry { alias: "web".into(), hostname: "example.org".into(), port: 22, ..Default::default() };
        frozen::sent("sessions", "Defaults", &[Defaults { user: "ada".into(), hosts: vec![host], key_files: vec!["~/.ssh/id_ed25519".into()] }]);
    }

    #[test]
    fn the_json_of_an_import_and_of_an_export_is_frozen() {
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
        let row = || hostfile::Row { index: 1, status: "renamed", alias: "web 2".into(), detail: "ada@example.org".into(), checked: true, converts: false };
        frozen::sent("hosts", "Row (host file)", &[row()]);
        frozen::sent("hosts", "Preview", &[Preview { rows: vec![row()], up_to_date: 1, passwords: 2, keys: 3 }]);
        frozen::sent("hosts", "Imported", &[Imported { added: 4, passwords_refused: 1, keys_converted: 2, keys_failed: vec!["web: the key cannot be read.".into()] }]);
        frozen::sent("hosts", "Row (export)", &[Row { id: "h1".into(), alias: "web".into(), status: "added", detail: "ada@example.org".into() }]);
        let exported = |backup: Option<&str>| Exported { count: 2, backup: backup.map(String::from), written: "Host web\n".into() };
        frozen::sent("hosts", "Exported", &[exported(Some("/home/ada/.ssh/config.bak")), exported(None)]);
    }

    #[test]
    fn the_json_of_the_keys_and_of_the_secrets_is_frozen() {
        frozen::sent("hosts", "KeyInfo", &[KeyInfo {
            name: "id_ed25519".into(),
            path: "/home/ada/.ssh/id_ed25519".into(),
            public: "ssh-ed25519 AAAA ada".into(),
            algorithm: "ED25519".into(),
            fingerprint: "SHA256:abc".into(),
            comment: "ada".into(),
            encrypted: true,
        }]);
        let (user, host) = (|| "ada".to_string(), || "example.org".to_string());
        frozen::received("hosts", "Secret", &[
            Secret::Password { user: user(), host: host(), port: 22 },
            Secret::FtpPassword { user: user(), host: host(), port: 21, tls: true },
            Secret::Passphrase { path: "~/.ssh/id_ed25519".into() },
        ]);
    }
}
