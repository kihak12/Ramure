//! What the file explorer needs: the files of a place, wherever they are, and the connections that
//! lead to those of a server.

use std::sync::Arc;

use async_trait::async_trait;
use tokio::io::{AsyncRead, AsyncWrite};

use crate::files::model::connection::{ConnectError, Security};
use crate::files::model::entry::{Listing, Meta, Stamp};
use crate::files::model::error::FsError;
use crate::files::model::paths::Paths;

pub type Reader = Box<dyn AsyncRead + Send + Unpin>;
pub type Writer = Box<dyn AsyncWrite + Send + Unpin>;

/// The files of this machine, or those of a server over one connection.
///
/// The places are not all alike. A use case never asks which one it has: it asks for what makes the
/// difference (`paths`, `trusts_names`, `replaces_in_one_step`).
#[async_trait]
pub trait FileSystem: Send + Sync {
    /// How this place writes its paths.
    fn paths(&self) -> Paths;

    /// True if the names it lists can only be names. A server may answer a path that leads out of
    /// the folder.
    fn trusts_names(&self) -> bool;

    /// True if `rename` replaces the file that is already there. Elsewhere, that file goes first.
    fn replaces_in_one_step(&self) -> bool;

    /// True once the connection is gone. Every request then fails with `FsError::Lost`.
    fn is_lost(&self) -> bool;

    /// The folder a pane opens on: the home folder.
    async fn home(&self) -> Result<String, FsError>;

    /// The content of the folder `path`, in the order of the system. The path is resolved first:
    /// `~` and `..` are followed, links too.
    async fn list(&self, path: &str) -> Result<Listing, FsError>;

    /// The names of the folder `path`, with what each is, without following links.
    async fn children(&self, path: &str) -> Result<Vec<(String, Meta)>, FsError>;

    /// What is at `path`, without following a link; none when nothing is there.
    async fn lstat(&self, path: &str) -> Result<Option<Meta>, FsError>;

    /// What is at `path`, following a link.
    async fn stat(&self, path: &str) -> Result<Meta, FsError>;

    /// What tells that the file `path` has changed, following a link; none when nothing is there.
    /// An error when the place cannot say (guidelines, 9.24: a change is never sent over a file
    /// Ramure cannot check).
    async fn stamp(&self, path: &str) -> Result<Option<Stamp>, FsError>;

    async fn mkdir(&self, path: &str) -> Result<(), FsError>;

    /// Creates an empty file; refused if something of that name is already there, so that nothing
    /// is ever emptied.
    async fn create_file(&self, path: &str) -> Result<(), FsError>;

    async fn rename(&self, from: &str, to: &str) -> Result<(), FsError>;

    /// Deletes a file, or a link: never what it leads to.
    async fn remove_file(&self, path: &str) -> Result<(), FsError>;

    /// Deletes a folder, which must be empty.
    async fn remove_dir(&self, path: &str) -> Result<(), FsError>;

    /// Opens a file to read it.
    async fn reader(&self, path: &str) -> Result<Reader, FsError>;

    /// Creates a file, or empties the one that is there, to write it. It is whole only once its
    /// `shutdown` has succeeded.
    async fn writer(&self, path: &str) -> Result<Writer, FsError>;

    /// Gives a file the permissions of its original (`0o755`), where both sides have some. Best
    /// effort: a copy that keeps the default permissions is still a copy.
    async fn set_mode(&self, path: &str, mode: u32);

    /// Closes the connection. A transfer that still uses it fails, as it would on a lost one.
    async fn close(&self);
}

/// Starts SFTP on an SSH connection of the type `C`, which only the adapters look into.
#[async_trait]
pub trait SftpStarter<C>: Send + Sync {
    /// The files of the server. A server without SFTP is an error, and closes the connection.
    async fn start(&self, connection: C) -> Result<Arc<dyn FileSystem>, String>;
}

/// An FTP server, and who signs in to it.
#[derive(Clone, PartialEq)]
pub struct FtpTarget {
    pub host: String,
    pub port: u16,
    pub security: Security,
    /// `anonymous` for an anonymous login.
    pub user: String,
    pub password: String,
}

/// Says whether a certificate that this machine cannot verify is trusted, by its fingerprint. Asked
/// during the handshake, before the user and the password go.
pub type TrustCertificate = Box<dyn Fn(&str) -> bool + Send + Sync>;

/// Opens FTP connections. Never fails with `NeedPassword`, and leaves `Unverified::previous` empty:
/// it knows nothing of what was kept.
#[async_trait]
pub trait FtpDialer: Send + Sync {
    /// Connects and signs in. A connection that the server closes opens again by itself, on the same
    /// target and with the same trust.
    async fn dial(&self, target: FtpTarget, trusts: TrustCertificate) -> Result<Arc<dyn FileSystem>, ConnectError>;

    /// Checks the certificate of the server, then closes: neither the user nor the password goes
    /// (guidelines, 9.24). Plain FTP has none to check.
    async fn check_certificate(&self, target: &FtpTarget, trusts: TrustCertificate) -> Result<(), ConnectError>;
}
