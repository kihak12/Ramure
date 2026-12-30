//! What the hosts need from outside. An error is a sentence for the user, unless a rule has to tell
//! one from another.

use std::path::Path;

use async_trait::async_trait;

use crate::hosts::model::host::Host;
use crate::hosts::model::hostfile::Found;
use crate::hosts::model::key::KeyInfo;
use crate::hosts::model::known_host::{Known, ServerKey};

/// Where the hosts are kept. No secret is: neither a password nor a passphrase.
pub trait HostBook: Send + Sync {
    /// The hosts, by group, then by name.
    fn list(&self) -> Result<Vec<Host>, String>;
    /// Writes the host as it is, in place of the one with its identifier if there is one.
    fn write(&self, host: &Host) -> Result<(), String>;
    /// Takes a host out of the book, at the date `at`.
    fn delete(&self, id: &str, at: i64) -> Result<(), String>;
}

/// The servers this user knows, by their keys: `~/.ssh/known_hosts`.
pub trait KnownHosts: Send + Sync {
    fn check(&self, host: &str, port: u16, key: &ServerKey) -> Known;
    /// Adds the key of the server. A key already known is not added a second time.
    fn learn(&self, host: &str, port: u16, key: &ServerKey) -> Result<(), String>;
}

/// The certificates that the user trusted for good, though this machine could not verify them
/// (guidelines, 9.24): the counterpart of `known_hosts`.
pub trait TrustedCertificates: Send + Sync {
    /// The fingerprint trusted for the server `host:port`, if any.
    fn trusted(&self, host: &str, port: u16) -> Option<String>;
    /// Trusts `fingerprint` for `host:port`, in place of the one before.
    fn trust(&self, host: &str, port: u16, fingerprint: &str) -> Result<(), String>;
    fn forget(&self, host: &str, port: u16) -> Result<(), String>;
}

/// Says whether a certificate that this machine cannot verify is trusted, by its fingerprint. Asked
/// during the handshake, before any password or token goes.
pub type TrustCertificate = Box<dyn Fn(&str) -> bool + Send + Sync>;

/// Where the secrets are kept, by the names that `model::secret` gives them. It may ask the user to
/// unlock it: it is waited for.
#[async_trait]
pub trait SecretStore: Send + Sync {
    async fn available(&self) -> bool;
    /// The secret kept under `account`, if there is one. A store that does not respond has none.
    async fn held(&self, account: &str) -> Option<String>;
    /// Keeps `secret` under `account`. The error says why it was refused, without the secret.
    async fn keep(&self, account: &str, secret: &str) -> Result<(), String>;
    /// Forgets the secret kept under `account`. Having nothing to forget is not an error.
    async fn forget(&self, account: &str) -> Result<(), String>;
    /// Forgets without waiting or saying anything: for a cleanup that must not delay what caused it.
    fn forget_later(&self, account: &str);
}

/// The key files of `~/.ssh`. The names given here are plain (`model::key`).
pub trait KeyFiles: Send + Sync {
    /// The private keys that have their public key beside them, by name.
    fn list(&self) -> Result<Vec<KeyInfo>, String>;
    /// There is a private key of this name.
    fn holds(&self, name: &str) -> bool;
    /// Generates a key. Never overwrites anything.
    fn generate(&self, name: &str, passphrase: &str, comment: &str) -> Result<KeyInfo, String>;
    /// Copies the private key `source` under `name`, converted if OpenSSH cannot read it as it is,
    /// with its public key. Never overwrites anything.
    fn import(&self, source: &Path, name: &str) -> Result<KeyInfo, String>;
}

/// Why `~/.ssh/config` cannot be read.
#[derive(Debug, Clone, PartialEq)]
pub enum Unread {
    /// The home folder is not known: what to do about it.
    NoHome(String),
    /// It is not text in UTF-8.
    NotText { path: String },
    /// The system refused: what it says.
    Refused { path: String, said: String },
}

/// The file `~/.ssh/config`.
pub trait SshConfig: Send + Sync {
    /// Its text; none without a file.
    fn read(&self) -> Result<Option<String>, Unread>;
    /// Writes `text` in its place, once the old file is copied beside it. Returns the path of that
    /// copy, if there was a file. ssh never reads a file written halfway.
    fn replace(&self, text: &str) -> Result<Option<String>, String>;
    /// Puts back the copy that `replace` made; without one, removes the file.
    fn restore(&self, had_backup: bool) -> Result<(), String>;
}

/// The files that an import and an export of hosts read and write on this machine: the file or the
/// folder the user chose, and the keys that the hosts point to.
pub trait HostFiles: Send + Sync {
    fn read_text(&self, path: &str) -> Result<String, String>;
    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String>;
    fn write_text(&self, path: &str, text: &str) -> Result<(), String>;
    fn is_folder(&self, path: &str) -> bool;
    /// The files of a folder that hold text, by name; the hidden ones and the folders are left out.
    fn texts_of(&self, folder: &str) -> Result<Vec<(String, String)>, String>;
    /// Says of each host whether its key is on this machine.
    fn find_keys(&self, found: &mut [Found]);
    /// Says of each host what the import does with its key, a PuTTY key above all.
    fn plan_keys(&self, found: &mut [Found]);
}
