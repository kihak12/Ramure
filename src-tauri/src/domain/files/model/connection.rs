//! Opening the connection of a pane: over SFTP, or over FTP for the hosts that have no SSH.

use serde::{Deserialize, Serialize};

use crate::sessions::model::sign_in::Auth;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpParams {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub auth: Auth,
    pub accept_fingerprint: Option<String>,
    #[serde(default)]
    pub remember_host: bool,
    /// True to keep the typed secret in the system keyring, once it has worked.
    #[serde(default)]
    pub remember_secret: bool,
}

/// How an FTP connection is protected, as the host form says it (guidelines, 9.21).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Security {
    /// `AUTH TLS` on the usual port, 21: what most providers call FTPS.
    #[default]
    Explicit,
    /// TLS from the first byte, on port 990.
    Implicit,
    /// Plain FTP: the password and the files travel in clear.
    None,
}

impl Security {
    pub fn tls(self) -> bool {
        self != Security::None
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FtpParams {
    pub host: String,
    pub port: u16,
    pub security: Security,
    pub user: String,
    #[serde(default)]
    pub anonymous: bool,
    /// Typed by the user; none to use the one kept in the keyring.
    pub password: Option<String>,
    /// The fingerprint of a certificate the user trusted, on the panel that asked.
    pub accept_certificate: Option<String>,
    /// Trust it for good: it is kept with the host book.
    #[serde(default)]
    pub remember_certificate: bool,
    #[serde(default)]
    pub remember_secret: bool,
}

/// A connection open for a pane, over SFTP or FTP.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpOpened {
    pub id: u32,
    /// The home folder of the user on the server.
    pub home: String,
    pub known_host: bool,
    /// The fingerprint was to be remembered and could not be written: why.
    pub learn_failed: Option<String>,
    pub auth_method: String,
    pub connect_ms: f64,
    /// The secret was to be kept and the keyring refused it: what the keyring says.
    pub keep_failed: Option<String>,
}

/// What "Test connection" learned of an FTP host (guidelines, 9.21).
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FtpTested {
    pub auth_method: String,
    pub connect_ms: f64,
    pub learn_failed: Option<String>,
    /// Signed in, but the folder could not be listed: why. A passive connection blocked by a
    /// firewall is the failure FTP is known for, and signing in alone would not show it.
    pub list_failed: Option<String>,
}

/// What a certificate that could not be verified is, for the panel that asks (guidelines, 9.24).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Unverified {
    /// SHA-256 of the certificate, in pairs of capitals: `AB:12:…`.
    pub fingerprint: String,
    /// `selfSigned`, `otherName`, `expired`, `notYetValid`, `unknownIssuer` or `other`.
    pub reason: String,
    /// For `otherName`: the names it is issued for.
    pub names: Vec<String>,
    /// For `other`: what the check said.
    pub detail: String,
    /// The common name, or the organization, of who issued it.
    pub issued_by: String,
    /// Seconds since 1970.
    pub valid_from: Option<i64>,
    pub valid_until: Option<i64>,
    /// The certificate trusted for good before, when it is another one: it changed.
    pub previous: Option<String>,
}

/// Why an FTP connection could not be opened. The interface asks for what is missing, or says why.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ConnectError {
    /// No password was given and none is kept; `refused`: the kept one was refused, and forgotten.
    NeedPassword { refused: bool },
    /// The server refused the user or the password typed.
    Auth { message: String },
    /// The certificate could not be verified: the user decides (guidelines, 9.24).
    Certificate(Box<Unverified>),
    Other { message: String },
}

impl ConnectError {
    pub fn other(message: impl Into<String>) -> Self {
        ConnectError::Other { message: message.into() }
    }
}
