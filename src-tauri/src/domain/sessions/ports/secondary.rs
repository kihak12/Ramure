//! What the sessions need from outside.

use std::path::Path;
use std::time::Duration;

use async_trait::async_trait;

use crate::hosts::model::known_host::ServerKey;

/// Says whether the key a server shows is trusted. The dialer asks in the middle of the handshake: a
/// server that is not trusted learns nothing of the user.
pub type TrustServer = Box<dyn Fn(&ServerKey) -> bool + Send + Sync>;

/// Why there is no connection.
#[derive(Debug, PartialEq)]
pub enum Unreached {
    /// The server did not answer in time.
    Silent,
    /// The network, the server or `TrustServer` refused: what is said of it.
    Refused(String),
}

/// Opens SSH connections.
#[async_trait]
pub trait SshDialer: Send + Sync {
    type Connection: SshConnection;

    /// Connects to `host:port`, in `within` at most. `tunnels`: those that the connections the
    /// server opens go to; without any, they are refused.
    async fn dial(&self, host: &str, port: u16, within: Duration, trusts: TrustServer, tunnels: Option<String>) -> Result<Self::Connection, Unreached>;
}

/// What became of a key file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KeyAnswer {
    Accepted,
    /// The server does not take this key.
    Refused,
    /// The key is protected, and the passphrase given, if any, does not unlock it. The server heard
    /// nothing of it.
    Locked,
}

/// A connection to a server whose key is trusted, that waits for the user to prove who they are. An
/// error is a sentence: the connection dropped, or the key file cannot be read.
#[async_trait]
pub trait SshConnection: Send + Sync {
    /// True if the server accepts this password.
    async fn try_password(&mut self, user: &str, password: &str) -> Result<bool, String>;

    /// Offers the private key of the file `path`.
    async fn try_key(&mut self, user: &str, path: &Path, passphrase: Option<&str>) -> Result<KeyAnswer, String>;

    /// Offers each key of the SSH agent. The comment of the one accepted; none if none is, or
    /// without an agent.
    async fn try_agent(&mut self, user: &str) -> Option<String>;

    async fn close(&self);
}
