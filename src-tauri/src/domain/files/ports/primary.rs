//! What can be asked of the file explorer.

use async_trait::async_trait;

use crate::files::model::entry::{Existing, Listing, Moved, Stamp};
use crate::files::model::error::FsError;
use crate::files::model::place::Place;
use crate::files::model::transfer::{Progress, Summary, TransferParams};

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
