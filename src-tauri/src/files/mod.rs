//! Opening the connection of a pane of the file explorer (module Files): over SFTP, or over FTP for
//! the hosts that have no SSH.

pub mod dropped;

use std::sync::Arc;
use std::time::{Duration, Instant};

use ramure_domain::files::model::error::FsError;
use ramure_domain::files::ports::secondary::FileSystem;
use ramure_domain::files::use_cases::Places;
use ramure_domain::hosts::model::secret::ftp_password_account;
use ramure_domain::hosts::ports::secondary::{SecretStore, TrustedCertificates};
use ramure_domain::sessions::model::sign_in::{Auth, Login, SignedIn, SshError, Trust};
use ramure_domain::sessions::ports::primary::SignIn;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::secondary::ftp::{ConnectError, Ftp, Security, Target};
use crate::secondary::russh::dialer::Connection;
use crate::secondary::russh::sftp::Sftp;

/// What an FTP connection takes from this machine. Given by `compose`.
pub struct Access {
    pub secrets: Arc<dyn SecretStore>,
    pub certificates: Arc<dyn TrustedCertificates>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(rename_all = "camelCase")]
pub struct SftpParams {
    host: String,
    port: u16,
    user: String,
    auth: Auth,
    accept_fingerprint: Option<String>,
    #[serde(default)]
    remember_host: bool,
    /// True to keep the typed secret in the system keyring, once it has worked.
    #[serde(default)]
    remember_secret: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpOpened {
    id: u32,
    /// The home folder of the user on the server.
    home: String,
    known_host: bool,
    /// The fingerprint was to be remembered and `known_hosts` could not be written: why.
    learn_failed: Option<String>,
    auth_method: String,
    connect_ms: f64,
    /// The secret was to be kept and the keyring refused it: what the keyring says.
    keep_failed: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SftpClosed {
    id: u32,
}

/// The folder a pane opens on: the home folder, or the root of a server that does not say it.
async fn start_folder(remote: &dyn FileSystem) -> String {
    remote.home().await.unwrap_or_else(|_| "/".to_string())
}

/// Opens an SFTP connection: the same connection, fingerprint check and authentication as a
/// terminal, then the `sftp` subsystem instead of a shell.
#[tauri::command]
pub async fn sftp_connect(
    app: AppHandle,
    places: State<'_, Arc<Places>>,
    ssh: State<'_, Arc<dyn SignIn<Connection>>>,
    params: SftpParams,
) -> Result<SftpOpened, SshError> {
    let started = Instant::now();
    let SignedIn { connection, known_host, learn_failed, auth_method, keep_failed, .. } = ssh
        .sign_in(Login {
            host: params.host,
            port: params.port,
            user: params.user,
            auth: params.auth,
            trust: Trust { accept: params.accept_fingerprint, remember: params.remember_host },
            remember_secret: params.remember_secret,
            tunnels: None,
        })
        .await?;

    let remote: Arc<dyn FileSystem> = Arc::new(Sftp::open(connection).await.map_err(SshError::other)?);
    let home = start_folder(&*remote).await;
    let id = places.add(remote.clone()).map_err(SshError::other)?;

    // A connection that drops while nobody uses it is said at once: the pane offers to connect
    // again rather than waiting for the next click to fail.
    let watcher = Arc::downgrade(&remote);
    drop(remote);
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let Some(remote) = watcher.upgrade() else { return };
            if remote.is_lost() {
                let _ = app.state::<Arc<Places>>().remove(id);
                let _ = app.emit("sftp-closed", SftpClosed { id });
                return;
            }
        }
    });

    Ok(SftpOpened {
        id,
        home,
        known_host,
        learn_failed,
        auth_method,
        connect_ms: started.elapsed().as_secs_f64() * 1000.0,
        keep_failed,
    })
}

/// Closes the connection of a pane, SFTP or FTP. A transfer that still uses it fails, as it would
/// on a lost connection.
#[tauri::command]
pub async fn sftp_close(places: State<'_, Arc<Places>>, id: u32) -> Result<(), String> {
    if let Some(remote) = places.remove(id)? {
        remote.close().await;
    }
    Ok(())
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(rename_all = "camelCase")]
pub struct FtpParams {
    host: String,
    port: u16,
    security: Security,
    user: String,
    #[serde(default)]
    anonymous: bool,
    /// Typed by the user; none to use the one kept in the keyring.
    password: Option<String>,
    /// The fingerprint of a certificate the user trusted, on the panel that asked.
    accept_certificate: Option<String>,
    /// Trust it for good: it is kept with the host book.
    #[serde(default)]
    remember_certificate: bool,
    #[serde(default)]
    remember_secret: bool,
}

/// What signing in to an FTP host gives: the connection, and what could not be kept.
struct FtpSignedIn {
    ftp: Ftp,
    learn_failed: Option<String>,
    keep_failed: Option<String>,
}

/// Signs in to an FTP host: the password typed, or kept in the keyring, and the certificate of
/// the server checked as `ftp` says. A kept password the server refuses is forgotten.
async fn ftp_sign_in(access: &Access, params: &FtpParams, keep: bool) -> Result<FtpSignedIn, ConnectError> {
    let tls = params.security.tls();
    let host = params.host.trim().to_string();
    let user = if params.anonymous { "anonymous".to_string() } else { params.user.trim().to_string() };
    let account = ftp_password_account(&user, &host, params.port, tls);
    let remembered = if tls { access.certificates.trusted(&host, params.port) } else { None };
    let target = |password: String| Target { host: host.clone(), port: params.port, security: params.security, user: user.clone(), password };
    let (password, typed) = match (params.anonymous, params.password.clone()) {
        // The address the custom gives to anonymous servers.
        (true, _) => ("anonymous@".to_string(), false),
        (false, Some(typed)) => (typed, true),
        (false, None) => match access.secrets.held(&account).await {
            Some(kept) => (kept, false),
            None => {
                // The certificate is asked about before the password: the user trusts the server
                // before typing anything for it.
                Ftp::check_certificate(&target(String::new()), params.accept_certificate.clone(), remembered).await?;
                return Err(ConnectError::NeedPassword { refused: false });
            }
        },
    };
    let target = target(password.clone());
    let opened = match Ftp::connect(target, params.accept_certificate.clone(), remembered).await {
        Ok(opened) => opened,
        // The kept password no longer opens the account: it goes, and the pane asks for one.
        Err(ConnectError::Auth { .. }) if !typed && !params.anonymous => {
            let _ = access.secrets.forget(&account).await;
            return Err(ConnectError::NeedPassword { refused: true });
        }
        Err(e) => return Err(e),
    };
    let mut learn_failed = None;
    if params.remember_certificate
        && let Some(print) = params.accept_certificate.as_deref()
    {
        learn_failed = access.certificates.trust(&host, params.port, print).err();
    }
    let mut keep_failed = None;
    if keep && params.remember_secret && typed {
        keep_failed = access.secrets.keep(&account, &password).await.err();
    }
    Ok(FtpSignedIn { ftp: opened, learn_failed, keep_failed })
}

/// Opens the connection of a pane to an FTP host (guidelines, 9.24).
#[tauri::command]
pub async fn ftp_connect(
    places: State<'_, Arc<Places>>,
    access: State<'_, Access>,
    params: FtpParams,
) -> Result<SftpOpened, ConnectError> {
    let started = Instant::now();
    let signed = ftp_sign_in(&access, &params, true).await?;
    let home = start_folder(&signed.ftp).await;
    let id = places.add(Arc::new(signed.ftp)).map_err(|message| ConnectError::Other { message })?;
    Ok(SftpOpened {
        id,
        home,
        known_host: true,
        learn_failed: signed.learn_failed,
        auth_method: if params.anonymous { "anonymous".into() } else { "password".into() },
        connect_ms: started.elapsed().as_secs_f64() * 1000.0,
        keep_failed: signed.keep_failed,
    })
}

/// What "Test connection" learned of an FTP host (guidelines, 9.21).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FtpTested {
    auth_method: String,
    connect_ms: f64,
    learn_failed: Option<String>,
    /// Signed in, but the folder could not be listed: why. A passive connection blocked by a
    /// firewall is the failure FTP is known for, and signing in alone would not show it.
    list_failed: Option<String>,
}

/// "Test connection" for an FTP host: signs in, lists `folder` (or the folder the session opens
/// in), then closes. It keeps no secret.
#[tauri::command]
pub async fn ftp_test(access: State<'_, Access>, params: FtpParams, folder: Option<String>) -> Result<FtpTested, ConnectError> {
    let started = Instant::now();
    let signed = ftp_sign_in(&access, &params, false).await?;
    let connect_ms = started.elapsed().as_secs_f64() * 1000.0;
    let folder = match folder.map(|f| f.trim().to_string()).filter(|f| !f.is_empty()) {
        Some(folder) => folder,
        None => start_folder(&signed.ftp).await,
    };
    let list_failed = match signed.ftp.list(&folder).await {
        Ok(_) => None,
        Err(FsError::Other { message }) => Some(message),
        Err(_) => Some("The server closed the connection.".into()),
    };
    signed.ftp.close().await;
    Ok(FtpTested {
        auth_method: if params.anonymous { "anonymous".into() } else { "password".into() },
        connect_ms,
        learn_failed: signed.learn_failed,
        list_failed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;

    #[test]
    fn the_json_is_frozen() {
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
}
