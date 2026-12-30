//! The file explorer: the connections of its panes, their files, and the transfers.

use std::sync::Arc;

use ramure_domain::files::model::connection::{ConnectError, FtpParams, FtpTested, SftpOpened, SftpParams};
use ramure_domain::files::model::entry::{Existing, Listing, Moved};
use ramure_domain::files::model::error::FsError;
use ramure_domain::files::model::place::Place;
use ramure_domain::files::model::transfer::{Progress, Summary, TransferParams};
use ramure_domain::files::ports::primary::{BrowseFiles, ConnectToHost, TransferFiles};
use ramure_domain::sessions::model::sign_in::SshError;
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, State};

// --- Connections ---------------------------------------------------------------------------------

/// The payload of the event `sftp-closed`.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SftpClosed {
    id: u32,
}

/// Opens an SFTP connection, then watches it. One that drops while nobody uses it is said at once:
/// the pane offers to connect again rather than waiting for the next click to fail.
#[tauri::command]
pub async fn sftp_connect(app: AppHandle, connections: State<'_, Arc<dyn ConnectToHost>>, params: SftpParams) -> Result<SftpOpened, SshError> {
    let opened = connections.sftp(params).await?;
    let (connections, id) = (connections.inner().clone(), opened.id);
    tauri::async_runtime::spawn(async move {
        if connections.until_lost(id).await {
            let _ = app.emit("sftp-closed", SftpClosed { id });
        }
    });
    Ok(opened)
}

#[tauri::command]
pub async fn ftp_connect(connections: State<'_, Arc<dyn ConnectToHost>>, params: FtpParams) -> Result<SftpOpened, ConnectError> {
    connections.ftp(params).await
}

#[tauri::command]
pub async fn ftp_test(connections: State<'_, Arc<dyn ConnectToHost>>, params: FtpParams, folder: Option<String>) -> Result<FtpTested, ConnectError> {
    connections.test_ftp(params, folder).await
}

#[tauri::command]
pub async fn sftp_close(connections: State<'_, Arc<dyn ConnectToHost>>, id: u32) -> Result<(), String> {
    connections.close(id).await
}

// --- Browsing ------------------------------------------------------------------------------------

#[tauri::command]
pub async fn files_home(files: State<'_, Arc<dyn BrowseFiles>>, place: Place) -> Result<String, FsError> {
    files.home(place).await
}

#[tauri::command]
pub async fn files_list(files: State<'_, Arc<dyn BrowseFiles>>, place: Place, path: String) -> Result<Listing, FsError> {
    files.list(place, &path).await
}

#[tauri::command]
pub async fn files_mkdir(files: State<'_, Arc<dyn BrowseFiles>>, place: Place, dir: String, name: String) -> Result<String, FsError> {
    files.create_folder(place, &dir, &name).await
}

#[tauri::command]
pub async fn files_create(files: State<'_, Arc<dyn BrowseFiles>>, place: Place, dir: String, name: String) -> Result<String, FsError> {
    files.create_file(place, &dir, &name).await
}

#[tauri::command]
pub async fn files_rename(files: State<'_, Arc<dyn BrowseFiles>>, place: Place, path: String, name: String) -> Result<String, FsError> {
    files.rename(place, &path, &name).await
}

#[tauri::command]
pub async fn files_remove(files: State<'_, Arc<dyn BrowseFiles>>, place: Place, paths: Vec<String>) -> Result<(), FsError> {
    files.remove(place, &paths).await
}

#[tauri::command]
pub async fn files_stamp(files: State<'_, Arc<dyn BrowseFiles>>, place: Place, path: String) -> Result<Option<String>, FsError> {
    Ok(files.stamp(place, &path).await?.map(|stamp| stamp.to_string()))
}

#[tauri::command]
pub async fn files_existing(files: State<'_, Arc<dyn BrowseFiles>>, place: Place, dir: String, names: Vec<String>) -> Result<Vec<Existing>, FsError> {
    files.existing(place, &dir, names).await
}

#[tauri::command]
pub async fn files_move(files: State<'_, Arc<dyn BrowseFiles>>, place: Place, sources: Vec<String>, dest: String) -> Result<Moved, FsError> {
    files.move_into(place, &sources, &dest).await
}

// --- Transfers -----------------------------------------------------------------------------------

#[tauri::command]
pub async fn transfer_start(
    transfers: State<'_, Arc<dyn TransferFiles>>,
    params: TransferParams,
    on_progress: Channel<Progress>,
) -> Result<Summary, FsError> {
    let mut report = |progress: &Progress| {
        let _ = on_progress.send(progress.clone());
    };
    transfers.start(params, &mut report).await
}

#[tauri::command]
pub fn transfer_cancel(transfers: State<'_, Arc<dyn TransferFiles>>, id: u32) {
    transfers.cancel(id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;
    use ramure_domain::files::model::connection::Security;
    use ramure_domain::files::model::entry::{Entry, Kind};
    use ramure_domain::files::model::transfer::{Failure, Taken};
    use ramure_domain::hosts::model::certificate::Unverified;
    use ramure_domain::sessions::model::sign_in::Auth;

    #[test]
    fn the_json_of_a_connection_is_frozen() {
        let sftp = |auth: Auth| SftpParams {
            host: "example.org".into(),
            port: 22,
            user: "ada".into(),
            auth,
            accept_fingerprint: Some("SHA256:abc".into()),
            remember_host: true,
            remember_secret: true,
        };
        frozen::received("files", "SftpParams", &[sftp(Auth::Auto), SftpParams { accept_fingerprint: None, ..sftp(Auth::Password { password: None }) }]);
        let opened = |failed: Option<&str>| SftpOpened {
            id: 3,
            home: "/home/ada".into(),
            known_host: true,
            learn_failed: failed.map(String::from),
            auth_method: "password".into(),
            connect_ms: 12.5,
            keep_failed: failed.map(String::from),
        };
        frozen::sent("files", "SftpOpened", &[opened(Some("The keyring is locked.")), opened(None)]);
        frozen::sent("files", "SftpClosed", &[SftpClosed { id: 3 }]);
        let ftp = |secret: Option<&str>| FtpParams {
            host: "ftp.example.org".into(),
            port: 21,
            security: Security::Explicit,
            user: "ada".into(),
            anonymous: true,
            password: secret.map(String::from),
            accept_certificate: secret.map(String::from),
            remember_certificate: true,
            remember_secret: true,
        };
        frozen::received("files", "FtpParams", &[ftp(Some("typed")), ftp(None)]);
        let tested = |failed: Option<&str>| FtpTested {
            auth_method: "password".into(),
            connect_ms: 12.5,
            learn_failed: failed.map(String::from),
            list_failed: failed.map(String::from),
        };
        frozen::sent("files", "FtpTested", &[tested(Some("The folder cannot be read.")), tested(None)]);
    }

    #[test]
    fn the_json_of_a_refused_connection_is_frozen() {
        frozen::received("files", "Security", &[Security::Explicit, Security::Implicit, Security::None]);
        let unverified = Unverified {
            fingerprint: "SHA256:AA:BB".into(),
            reason: "selfSigned".into(),
            names: vec!["ftp.example.org".into()],
            detail: "unknown issuer".into(),
            issued_by: "Example".into(),
            valid_from: Some(1_700_000_000),
            valid_until: Some(1_800_000_000),
            previous: Some("SHA256:CC:DD".into()),
        };
        let bare = Unverified { names: vec![], valid_from: None, valid_until: None, previous: None, ..unverified.clone() };
        frozen::sent("files", "ConnectError", &[
            ConnectError::NeedPassword { refused: true },
            ConnectError::Auth { message: "The server refused the password.".into() },
            ConnectError::Certificate(Box::new(unverified.clone())),
            ConnectError::Other { message: "The server does not answer.".into() },
        ]);
        frozen::sent("hosts", "Unverified", &[unverified, bare]);
    }

    #[test]
    fn the_json_of_the_places_is_frozen() {
        frozen::received("files", "Place", &[Place::Local, Place::Remote { id: 3 }]);
        frozen::sent("files", "FsError", &[FsError::Lost, FsError::Canceled, FsError::Other { message: "Permission denied.".into() }]);
        frozen::sent("files", "Kind", &[Kind::Dir, Kind::File, Kind::Link, Kind::Other]);
        let file = Entry { name: "a.txt".into(), kind: Kind::File, dir: false, size: 12, modified: Some(1_700_000_000), mode: Some(0o644), hidden: false };
        let link = Entry { name: ".cache".into(), kind: Kind::Link, dir: true, size: 0, modified: None, mode: None, hidden: true };
        frozen::sent("files", "Entry", &[file.clone(), link]);
        frozen::sent("files", "Listing", &[
            Listing { path: "/srv/www".into(), parent: Some("/srv".into()), entries: vec![file] },
            Listing { path: "/".into(), parent: None, entries: vec![] },
        ]);
        frozen::sent("files", "Existing", &[
            Existing { name: "a.txt".into(), dir: false, size: 12, modified: Some(1_700_000_000) },
            Existing { name: "assets".into(), dir: true, size: 0, modified: None },
        ]);
        frozen::sent("files", "Moved", &[Moved { moved: 2, taken: vec!["a.txt".into()] }]);
    }

    #[test]
    fn the_json_of_a_transfer_is_frozen() {
        frozen::received("files", "Taken", &[Taken::Skip, Taken::Replace, Taken::KeepBoth]);
        frozen::received("files", "TransferParams", &[TransferParams {
            id: 7,
            from: Place::Local,
            to: Place::Remote { id: 3 },
            sources: vec!["/home/ada/a.txt".into()],
            dest: "/srv/www".into(),
            taken: Taken::KeepBoth,
        }]);
        frozen::sent("files", "Progress (transfer)", &[Progress {
            counting: true,
            files_total: 4,
            files_done: 1,
            bytes_total: 4096,
            bytes_done: 1024,
            current: "a.txt".into(),
        }]);
        let failure = || Failure { path: "/home/ada/b.txt".into(), reason: "Permission denied.".into() };
        frozen::sent("files", "Failure (transfer)", &[failure()]);
        frozen::sent("files", "Summary", &[Summary {
            files: 3,
            folders: 1,
            bytes: 4096,
            skipped: vec!["c.txt".into()],
            renamed: vec![("a.txt".into(), "a (2).txt".into())],
            links: vec!["latest".into()],
            failed: vec![failure()],
        }]);
    }
}
