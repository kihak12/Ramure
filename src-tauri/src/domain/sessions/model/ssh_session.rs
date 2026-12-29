//! A session on a server: what it takes to open its terminal, and how it ends.

use serde::{Deserialize, Serialize};

use super::log::JournalOpen;
use super::sign_in::Auth;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectParams {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub auth: Auth,
    pub cols: u32,
    pub rows: u32,
    /// Fingerprint the user has just accepted for an unknown server.
    pub accept_fingerprint: Option<String>,
    /// True to add this fingerprint to `known_hosts`; otherwise it is good for this session only.
    #[serde(default)]
    pub remember_host: bool,
    /// Command sent to the terminal as soon as the shell is ready.
    pub startup_command: Option<String>,
    /// True to keep the typed secret in the system keyring, once it has worked.
    #[serde(default)]
    pub remember_secret: bool,
    /// The log to open before the output arrives: the option of the host, or a resumed log.
    #[serde(default)]
    pub journal: Option<JournalOpen>,
    /// The stable key of the tab: its tunnels outlive a connection. Empty: no tunnels.
    #[serde(default)]
    pub group: String,
}

/// What testing a host needs: connecting and authenticating, without opening a terminal.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestParams {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub auth: Auth,
    pub accept_fingerprint: Option<String>,
    #[serde(default)]
    pub remember_host: bool,
}

/// Result of a test that succeeded: how the server was recognized and the user authenticated.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tested {
    pub known_host: bool,
    /// The fingerprint was to be remembered and `known_hosts` could not be written: why.
    pub learn_failed: Option<String>,
    pub auth_method: String,
    pub connect_ms: f64,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Connected {
    pub id: u32,
    pub fingerprint: String,
    /// False if the fingerprint was accepted for this session only.
    pub known_host: bool,
    /// The fingerprint was to be remembered and `known_hosts` could not be written: why.
    pub learn_failed: Option<String>,
    pub auth_method: String,
    pub connect_ms: f64,
    /// The secret was to be kept and the keyring refused it: what the keyring says, without the secret.
    pub keep_failed: Option<String>,
    /// The requested log could not be opened: why. The session opens all the same.
    pub journal_failed: Option<String>,
}

/// Why a session ended. Only a lost connection opens again by itself.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Ending {
    /// The user closed the tab or clicked “Disconnect”.
    User,
    /// The server closed the session: `exit`, end of the shell, exit code.
    Exit,
    /// The connection dropped without anyone closing it: network cut, sleep, timed out.
    Lost,
}

/// The end of a session: the payload of the event `ssh-closed`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Closed {
    pub id: u32,
    pub exit_status: Option<u32>,
    pub reason: Option<String>,
    pub ending: Ending,
}
