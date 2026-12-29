//! What can be asked of the file explorer.

use async_trait::async_trait;

use crate::files::model::connection::{ConnectError, FtpParams, FtpTested, SftpOpened, SftpParams};
use crate::files::model::entry::{Existing, Listing, Moved, Stamp};
use crate::files::model::error::FsError;
use crate::files::model::place::Place;
use crate::files::model::transfer::{Progress, Summary, TransferParams};
use crate::sessions::model::sign_in::SshError;

/// Opens the connections of the panes. Each is then a place, by its id.
#[async_trait]
pub trait ConnectToHost: Send + Sync {
    /// Opens an SFTP connection: the same connection, fingerprint check and authentication as a
    /// terminal, then the `sftp` subsystem instead of a shell.
    async fn sftp(&self, params: SftpParams) -> Result<SftpOpened, SshError>;

    /// Opens a connection to an FTP host (guidelines, 9.24).
    async fn ftp(&self, params: FtpParams) -> Result<SftpOpened, ConnectError>;

    /// "Test connection" for an FTP host: signs in, lists `folder` (or the folder the session opens
    /// in), then closes. It keeps no secret.
    async fn test_ftp(&self, params: FtpParams, folder: Option<String>) -> Result<FtpTested, ConnectError>;

    /// Waits until the connection `id` drops, even while nobody uses it, and forgets it. False if it
    /// was closed before.
    async fn until_lost(&self, id: u32) -> bool;

    /// Closes the connection of a pane, SFTP or FTP. A transfer that still uses it fails, as it
    /// would on a lost connection.
    async fn close(&self, id: u32) -> Result<(), String>;
}

#[async_trait]
pub trait BrowseFiles: Send + Sync {
    /// The home folder of a place: where a pane opens when its host gives no start folder.
    async fn home(&self, place: Place) -> Result<String, FsError>;

    async fn list(&self, place: Place, path: &str) -> Result<Listing, FsError>;

    /// Creates the folder `name` in `dir`. Its path.
    async fn create_folder(&self, place: Place, dir: &str, name: &str) -> Result<String, FsError>;

    /// Creates the empty file `name` in `dir`. Its path.
    async fn create_file(&self, place: Place, dir: &str, name: &str) -> Result<String, FsError>;

    /// Gives `path` a new name, in the same folder. Its new path.
    async fn rename(&self, place: Place, path: &str, name: &str) -> Result<String, FsError>;

    /// Deletes these files and folders, and what the folders hold. Stops at the first failure.
    async fn remove(&self, place: Place, paths: &[String]) -> Result<(), FsError>;

    /// The size and the modified time of a file, following a link; none when nothing is there. What
    /// a file of a server was when it was opened elsewhere, to tell whether it changed before a
    /// send (guidelines, 9.24).
    async fn stamp(&self, place: Place, path: &str) -> Result<Option<Stamp>, FsError>;

    /// The names among `names` that already exist in `dir`: a copy there would replace them.
    async fn existing(&self, place: Place, dir: &str, names: Vec<String>) -> Result<Vec<Existing>, FsError>;

    /// Moves these files and folders into `dest`, in the same place: a rename, nothing is copied.
    /// An item whose name `dest` already has stays where it is.
    async fn move_into(&self, place: Place, sources: &[String], dest: &str) -> Result<Moved, FsError>;
}

/// Told how far a transfer is.
pub type Report<'a> = dyn FnMut(&Progress) + Send + 'a;

#[async_trait]
pub trait TransferFiles: Send + Sync {
    /// Copies files and folders from one place to another, and says how far it is to `report`. It
    /// returns once the transfer is over.
    async fn start(&self, params: TransferParams, report: &mut Report<'_>) -> Result<Summary, FsError>;

    /// Stops the transfer `id`: the file being written is deleted, the files already copied stay.
    fn cancel(&self, id: u32);
}
