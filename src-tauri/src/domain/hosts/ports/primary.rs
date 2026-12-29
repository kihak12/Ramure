//! What can be asked of the host book, its keys and its secrets. An error is a sentence for the
//! user.

use async_trait::async_trait;

use crate::hosts::model::host::Host;
use crate::hosts::model::hostfile::Preview;
use crate::hosts::model::key::KeyInfo;
use crate::hosts::model::reports::{Defaults, Exported, ImportReport, Imported};
use crate::hosts::model::secret::Secret;
use crate::hosts::model::ssh_config_export::Row;

/// The host book.
pub trait ManageHosts: Send + Sync {
    /// The hosts, by group, then by name.
    fn list(&self) -> Result<Vec<Host>, String>;
    /// Creates the host if it has no identifier, updates it otherwise. Returns the saved host. If
    /// its address has changed, the password kept for the old one is forgotten.
    fn save(&self, host: Host) -> Result<Host, String>;
    /// Deletes a host, and forgets the password kept for its account.
    fn delete(&self, id: &str) -> Result<(), String>;
    /// Values the host form offers.
    fn defaults(&self) -> Defaults;
    /// True if a certificate is trusted for good for the FTPS server `host:port` (the host form
    /// says so, guidelines 9.21).
    fn certificate_trusted(&self, host: &str, port: u16) -> bool;
    /// Forgets the certificate trusted for `host:port`: the next connection asks again.
    fn forget_certificate(&self, host: &str, port: u16) -> Result<(), String>;
}

/// The hosts that come from other programs, and that go to them.
#[async_trait]
pub trait ExchangeHosts: Send + Sync {
    /// Adds the hosts of `~/.ssh/config` whose name is not in the book yet.
    fn import_ssh_config(&self) -> Result<ImportReport, String>;
    /// What an export to `~/.ssh/config` would do with the hosts `ids`, or with all of them.
    fn preview_ssh_config(&self, ids: Option<&[String]>) -> Result<Vec<Row>, String>;
    /// Writes the hosts `ids` into `~/.ssh/config`.
    fn export_ssh_config(&self, ids: &[String]) -> Result<Exported, String>;
    /// Puts the file from before the export back, if it still holds the text `written`.
    fn undo_ssh_config(&self, written: &str, had_backup: bool) -> Result<(), String>;
    /// Writes the hosts `ids`, in the order of the book, into the file `path`. Returns how many.
    fn export_file(&self, ids: &[String], path: &str) -> Result<usize, String>;
    /// Reads a source of hosts and says what its import would do. `source`: `ramure`, `filezilla`
    /// or `putty`. What was read waits here for `import`.
    fn preview_import(&self, source: &str, path: &str) -> Result<Preview, String>;
    /// Adds the hosts of the rows `chosen` of the last preview, under the names of their rows; with
    /// `remember`, the passwords they carry go into the system keyring.
    async fn import(&self, chosen: &[usize], remember: bool) -> Result<Imported, String>;
}

/// The SSH keys of `~/.ssh`, which is the reference: Ramure keeps no copy of them.
pub trait ManageKeys: Send + Sync {
    fn list(&self) -> Result<Vec<KeyInfo>, String>;
    /// Generates a key. Refuses to overwrite an existing file. Takes a moment with a passphrase.
    fn generate(&self, name: &str, passphrase: &str, comment: &str) -> Result<KeyInfo, String>;
    /// Copies the private key `path` into `~/.ssh`, with its public key.
    fn import(&self, path: &str) -> Result<KeyInfo, String>;
}

/// The secrets kept in the system keyring. A secret never goes back through here.
#[async_trait]
pub trait ManageSecrets: Send + Sync {
    /// Does the system keyring respond? Without it, the interface does not offer to keep a secret.
    async fn available(&self) -> bool;
    /// For each secret of `secrets`, in order: true if it is kept.
    async fn held(&self, secrets: &[Secret]) -> Vec<bool>;
    async fn forget(&self, secret: &Secret) -> Result<(), String>;
}
