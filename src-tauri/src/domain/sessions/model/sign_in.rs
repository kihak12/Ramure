//! Signing in to a server over SSH: what it takes, and why it fails.

use std::fmt::Display;

use serde::{Deserialize, Serialize};

/// How the user proves who they are.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Auth {
    /// SSH agent, then the default keys of `~/.ssh`.
    Auto,
    KeyFile { path: String, passphrase: Option<String> },
    /// Without a password: the one the keyring keeps for this account, if there is one.
    Password { password: Option<String> },
}

/// What the user answered about the key of the server, when it is not known yet.
#[derive(Clone, Debug, Default)]
pub struct Trust {
    /// The fingerprint accepted.
    pub accept: Option<String>,
    /// True to write the key in `known_hosts`; otherwise it is good for this connection only.
    pub remember: bool,
}

/// A server, and who signs in to it.
#[derive(Clone, Debug)]
pub struct Login {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub auth: Auth,
    pub trust: Trust,
    /// True to keep the typed secret in the keyring, once it has worked.
    pub remember_secret: bool,
    /// The tunnels that the connections the server opens go to. None: it may open none.
    pub tunnels: Option<String>,
}

/// A connection open and authenticated.
pub struct SignedIn<C> {
    pub connection: C,
    pub fingerprint: String,
    /// False if the fingerprint was accepted for this connection only.
    pub known_host: bool,
    /// The fingerprint was to be remembered and `known_hosts` could not be written: why.
    pub learn_failed: Option<String>,
    /// How: “password”, “key id_ed25519”, “SSH agent”…
    pub auth_method: String,
    /// The secret was to be kept and the keyring refused it: what the keyring says, without the
    /// secret. The connection is good all the same.
    pub keep_failed: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SshError {
    /// Server missing from `known_hosts`: the user has to check the fingerprint.
    HostKeyUnknown { fingerprint: String, algorithm: String },
    /// The fingerprint no longer matches the recorded one: the connection is blocked.
    HostKeyChanged { fingerprint: String, line: usize },
    /// The key `path` is protected. `refused`: the passphrase tried does not unlock it.
    NeedPassphrase { path: String, refused: Option<Refused> },
    /// A password is needed. `refused`: the one the keyring kept was refused, and forgotten.
    NeedPassword { refused: bool },
    Auth { message: String },
    Other { message: String },
}

impl SshError {
    pub fn other(e: impl Display) -> Self {
        SshError::Other { message: e.to_string() }
    }
}

/// Where a secret that did not work came from: typed just now, or kept in the keyring. A kept
/// secret that is refused is forgotten: it will not be offered to the server a second time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Refused {
    Typed,
    Retained,
}
