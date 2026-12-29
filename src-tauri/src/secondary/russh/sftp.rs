//! The files of a host, over SFTP.

use std::sync::Arc;

use async_trait::async_trait;
use ramure_domain::files::model::entry::{Entry, Kind, Listing, Meta, Stamp};
use ramure_domain::files::model::error::FsError;
use ramure_domain::files::model::paths::{self, Paths};
use ramure_domain::files::ports::secondary::{FileSystem, Reader, SftpStarter, Writer};
use russh::Disconnect;
use russh::client::Handle;
use russh_sftp::client::SftpSession;
use russh_sftp::client::error::Error as SftpError;
use russh_sftp::protocol::{FileAttributes, FileType, OpenFlags, StatusCode};

use super::dialer::{ClientHandler, Connection};

/// An SFTP connection: the session of the subsystem, and the SSH connection that carries it.
pub struct Sftp {
    session: SftpSession,
    handle: Handle<ClientHandler>,
}

/// Starts the `sftp` subsystem of a server.
pub struct Subsystem;

#[async_trait]
impl SftpStarter<Connection> for Subsystem {
    async fn start(&self, connection: Connection) -> Result<Arc<dyn FileSystem>, String> {
        Ok(Arc::new(Sftp::open(connection).await?))
    }
}

impl Sftp {
    /// Starts the subsystem on an SSH connection, which is closed if the server has none.
    async fn open(Connection(handle): Connection) -> Result<Self, String> {
        let opened = async {
            let channel = handle.channel_open_session().await.map_err(|e| e.to_string())?;
            channel.request_subsystem(true, "sftp").await.map_err(|e| e.to_string())?;
            SftpSession::new(channel.into_stream()).await.map_err(|e| {
                format!("The server did not start SFTP ({e}). Check that its SSH service offers the sftp subsystem.")
            })
        }
        .await;
        match opened {
            Ok(session) => {
                // Long enough for a busy server to answer about a large folder.
                session.set_timeout(30);
                Ok(Sftp { session, handle })
            }
            Err(e) => {
                let _ = handle.disconnect(Disconnect::ByApplication, "", "en").await;
                Err(e)
            }
        }
    }

    /// The folder `path`, resolved by the server.
    async fn resolve(&self, path: &str) -> Result<String, FsError> {
        let path = path.trim();
        self.session.canonicalize(paths::remote_tilde(path)).await.map_err(|e| self.error(&e, path))
    }

    /// An error of the server, said with the path it is about. A connection that has dropped
    /// is said as such, whatever the request that found it.
    fn error(&self, e: &SftpError, path: &str) -> FsError {
        if self.handle.is_closed() {
            return FsError::Lost;
        }
        FsError::other(match e {
            SftpError::Status(status) => match status.status_code {
                StatusCode::NoSuchFile => format!("{path} does not exist, or no longer does."),
                StatusCode::PermissionDenied => format!("Access denied to {path}. Check its permissions on the server."),
                StatusCode::NoConnection | StatusCode::ConnectionLost => return FsError::Lost,
                StatusCode::OpUnsupported => format!("The server does not support this operation on {path}."),
                _ if !status.error_message.trim().is_empty() && status.error_message.trim() != "Failure" => {
                    format!("{path}: {}", status.error_message.trim())
                }
                // OpenSSH says "Failure" alone for most refusals: a folder that is not empty, a
                // name that is taken.
                _ => format!("The server refused the operation on {path}. The name may be taken, or the folder not empty."),
            },
            SftpError::Timeout => format!("The server did not answer in time about {path}."),
            other => format!("{path}: {other}"),
        })
    }
}

/// What the server says of a file, from the attributes of its folder; `target` follows a link.
fn entry(name: String, attrs: &FileAttributes, target: Option<&FileAttributes>) -> Entry {
    let kind = match attrs.file_type() {
        FileType::Dir => Kind::Dir,
        FileType::File => Kind::File,
        FileType::Symlink => Kind::Link,
        FileType::Other => Kind::Other,
    };
    let shown = target.unwrap_or(attrs);
    let dir = shown.file_type() == FileType::Dir;
    Entry {
        hidden: name.starts_with('.'),
        name,
        kind,
        dir,
        size: if dir { 0 } else { shown.size.unwrap_or(0) },
        modified: shown.mtime.map(i64::from),
        mode: attrs.permissions.map(|mode| mode & 0o7777),
    }
}

fn meta(attrs: &FileAttributes) -> Meta {
    let kind = match attrs.file_type() {
        FileType::Dir => Kind::Dir,
        FileType::File => Kind::File,
        FileType::Symlink => Kind::Link,
        FileType::Other => Kind::Other,
    };
    Meta { kind, size: attrs.size.unwrap_or(0), mode: attrs.permissions.map(|m| m & 0o7777), modified: attrs.mtime.map(i64::from) }
}

#[async_trait]
impl FileSystem for Sftp {
    fn paths(&self) -> Paths {
        Paths::Remote
    }

    fn trusts_names(&self) -> bool {
        false
    }

    /// A server refuses to rename onto a file that exists (SFTP version 3).
    fn replaces_in_one_step(&self) -> bool {
        false
    }

    fn is_lost(&self) -> bool {
        self.handle.is_closed()
    }

    async fn home(&self) -> Result<String, FsError> {
        self.session.canonicalize(".").await.map_err(|e| self.error(&e, "your home folder"))
    }

    async fn list(&self, path: &str) -> Result<Listing, FsError> {
        let path = self.resolve(path).await?;
        let dir = self.session.read_dir(path.as_str()).await.map_err(|e| self.error(&e, &path))?;
        let mut entries = Vec::new();
        for item in dir {
            let name = item.file_name();
            if name == "." || name == ".." {
                continue;
            }
            let attrs = item.metadata();
            let target = if attrs.file_type() == FileType::Symlink {
                self.session.metadata(self.paths().join(&path, &name)).await.ok()
            } else {
                None
            };
            entries.push(entry(name, &attrs, target.as_ref()));
        }
        let parent = self.paths().parent_of(&path);
        Ok(Listing { path, parent, entries })
    }

    async fn children(&self, path: &str) -> Result<Vec<(String, Meta)>, FsError> {
        let dir = self.session.read_dir(path).await.map_err(|e| self.error(&e, path))?;
        Ok(dir
            .filter(|item| item.file_name() != "." && item.file_name() != "..")
            .map(|item| (item.file_name(), meta(&item.metadata())))
            .collect())
    }

    async fn lstat(&self, path: &str) -> Result<Option<Meta>, FsError> {
        match self.session.symlink_metadata(path).await {
            Ok(attrs) => Ok(Some(meta(&attrs))),
            Err(SftpError::Status(status)) if status.status_code == StatusCode::NoSuchFile => Ok(None),
            Err(e) => Err(self.error(&e, path)),
        }
    }

    async fn stat(&self, path: &str) -> Result<Meta, FsError> {
        self.session.metadata(path).await.map(|attrs| meta(&attrs)).map_err(|e| self.error(&e, path))
    }

    async fn stamp(&self, path: &str) -> Result<Option<Stamp>, FsError> {
        match self.session.metadata(path).await {
            Ok(attrs) => Ok(Some(Stamp { size: attrs.size.unwrap_or(0), modified: attrs.mtime.map_or(0, i64::from) })),
            Err(SftpError::Status(status)) if status.status_code == StatusCode::NoSuchFile => Ok(None),
            Err(e) => Err(self.error(&e, path)),
        }
    }

    async fn mkdir(&self, path: &str) -> Result<(), FsError> {
        self.session.create_dir(path).await.map_err(|e| self.error(&e, path))
    }

    async fn create_file(&self, path: &str) -> Result<(), FsError> {
        let created = self.session.open_with_flags(path, OpenFlags::CREATE | OpenFlags::EXCLUDE | OpenFlags::WRITE).await;
        created.map(drop).map_err(|e| self.error(&e, path))
    }

    async fn rename(&self, from: &str, to: &str) -> Result<(), FsError> {
        self.session.rename(from, to).await.map_err(|e| self.error(&e, from))
    }

    async fn remove_file(&self, path: &str) -> Result<(), FsError> {
        self.session.remove_file(path).await.map_err(|e| self.error(&e, path))
    }

    async fn remove_dir(&self, path: &str) -> Result<(), FsError> {
        self.session.remove_dir(path).await.map_err(|e| self.error(&e, path))
    }

    async fn reader(&self, path: &str) -> Result<Reader, FsError> {
        Ok(Box::new(self.session.open(path).await.map_err(|e| self.error(&e, path))?))
    }

    async fn writer(&self, path: &str) -> Result<Writer, FsError> {
        Ok(Box::new(self.session.create(path).await.map_err(|e| self.error(&e, path))?))
    }

    async fn set_mode(&self, path: &str, mode: u32) {
        let attrs = FileAttributes { permissions: Some(mode), ..FileAttributes::empty() };
        let _ = self.session.set_metadata(path, attrs).await;
    }

    async fn close(&self) {
        let _ = self.session.close().await;
        let _ = self.handle.disconnect(Disconnect::ByApplication, "", "en").await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secondary::local_fs::LocalFs;
    use crate::secondary::memory::hosts::{MemoryKeys, MemoryKnownHosts, MemorySecrets};
    use crate::secondary::russh::dialer::Dialer;
    use crate::secondary::russh::tunnels::Tunnels;
    use ramure_domain::files::model::transfer::Taken;
    use ramure_domain::files::use_cases::browse_files::remove_all;
    use ramure_domain::files::use_cases::transfer_files::{Job, run};
    use ramure_domain::sessions::model::sign_in::{Auth, Login, SshError, Trust};
    use ramure_domain::sessions::ports::primary::SignIn;
    use ramure_domain::sessions::use_cases::sign_in::SshSignIn;
    use ramure_domain::shared::model::user::User;
    use std::sync::atomic::AtomicBool;

    /// An SFTP connection for the tests that need a server: `RAMURE_SFTP_TEST` names it as
    /// `user@host:port:key`. Without it, those tests return at once; with it, a server that
    /// cannot be reached fails them.
    async fn test_remote() -> Option<Sftp> {
        let spec = std::env::var("RAMURE_SFTP_TEST").ok()?;
        let read = || {
            let (account, rest) = spec.split_once('@')?;
            let mut parts = rest.splitn(3, ':');
            Some((account, parts.next()?, parts.next()?.parse::<u16>().ok()?, parts.next()?))
        };
        let (account, host, port, key) = read().expect("RAMURE_SFTP_TEST is user@host:port:key");
        let ssh = SshSignIn {
            dialer: Arc::new(Dialer { tunnels: Tunnels::new(|_| {}) }),
            known_hosts: Arc::new(MemoryKnownHosts::default()),
            keys: Arc::new(MemoryKeys::default()),
            secrets: Arc::new(MemorySecrets::default()),
            user: User::default(),
        };
        let login = |accept: Option<String>| Login {
            host: host.into(),
            port,
            user: account.into(),
            auth: Auth::KeyFile { path: key.into(), passphrase: None },
            trust: Trust { accept, remember: false },
            remember_secret: false,
            tunnels: None,
        };
        // The server is new to this user: its key is shown, then accepted.
        let Err(SshError::HostKeyUnknown { fingerprint, .. }) = ssh.sign_in(login(None)).await else { panic!("the server should be unknown") };
        let signed = ssh.sign_in(login(Some(fingerprint))).await.map_err(|e| format!("{e:?}")).unwrap();
        Some(Sftp::open(signed.connection).await.unwrap())
    }

    #[tokio::test]
    async fn files_go_both_ways_between_this_machine_and_a_server() {
        let Some(server) = test_remote().await else { return };
        let machine = LocalFs(User::default());
        let base = format!("/tmp/ramure-sftp-{}", uuid::Uuid::new_v4());
        server.mkdir(&base).await.unwrap();

        // Up: a folder of this machine goes to the server.
        let here = std::env::temp_dir().join(format!("ramure-up-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(here.join("site/css")).unwrap();
        std::fs::write(here.join("site/index.html"), b"<h1>hi</h1>").unwrap();
        std::fs::write(here.join("site/css/big.css"), vec![3u8; 2_500_000]).unwrap();
        let sources = [here.join("site").to_string_lossy().to_string()];
        let cancel = AtomicBool::new(false);
        let job = Job { from: &machine, to: &server, same: false, sources: &sources, dest: &base, taken: Taken::Skip };
        let summary = run(&job, &cancel, |_, _| {}).await.unwrap();
        assert!(summary.failed.is_empty(), "{:?}", summary.failed);
        assert_eq!(summary.files, 2);
        let listing = server.list(&format!("{base}/site/css")).await.unwrap();
        assert_eq!(listing.entries.iter().map(|e| (e.name.as_str(), e.size)).collect::<Vec<_>>(), vec![("big.css", 2_500_000)]);

        // Again, replacing: the file is whole, and no part file is left.
        let job = Job { taken: Taken::Replace, ..job };
        run(&job, &cancel, |_, _| {}).await.unwrap();
        let names: Vec<String> = server.list(&format!("{base}/site")).await.unwrap().entries.into_iter().map(|e| e.name).collect();
        assert!(names.iter().all(|n| !n.ends_with(".ramure-part")), "{names:?}");

        // Server to server, through this machine.
        server.mkdir(&format!("{base}/copy")).await.unwrap();
        let sources = [format!("{base}/site")];
        let dest = format!("{base}/copy");
        let job = Job { from: &server, to: &server, same: true, sources: &sources, dest: &dest, taken: Taken::Skip };
        run(&job, &cancel, |_, _| {}).await.unwrap();
        assert_eq!(server.stat(&format!("{base}/copy/site/css/big.css")).await.unwrap().size, 2_500_000);

        // Down: back to this machine.
        let down = std::env::temp_dir().join(format!("ramure-down-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&down).unwrap();
        let sources = [format!("{base}/copy/site")];
        let dest = down.to_string_lossy().to_string();
        let job = Job { from: &server, to: &machine, same: false, sources: &sources, dest: &dest, taken: Taken::Skip };
        run(&job, &cancel, |_, _| {}).await.unwrap();
        assert_eq!(std::fs::read(down.join("site/index.html")).unwrap(), b"<h1>hi</h1>");
        assert_eq!(std::fs::metadata(down.join("site/css/big.css")).unwrap().len(), 2_500_000);

        // Rename and delete on the server.
        server.rename(&format!("{base}/copy"), &format!("{base}/renamed")).await.unwrap();
        assert!(server.lstat(&format!("{base}/renamed/site")).await.unwrap().is_some());
        remove_all(&server, &base).await.unwrap();
        assert!(server.lstat(&base).await.unwrap().is_none());
        assert_eq!(server.resolve("~").await.unwrap(), server.home().await.unwrap());

        std::fs::remove_dir_all(&here).unwrap();
        std::fs::remove_dir_all(&down).unwrap();
    }

    #[tokio::test]
    async fn a_new_file_on_a_server_never_replaces_one_that_is_there() {
        let Some(server) = test_remote().await else { return };
        let base = format!("/tmp/ramure-sftp-{}", uuid::Uuid::new_v4());
        server.mkdir(&base).await.unwrap();
        let path = format!("{base}/notes.txt");
        server.create_file(&path).await.unwrap();
        assert_eq!(server.lstat(&path).await.unwrap().map(|m| m.size), Some(0));
        assert!(server.create_file(&path).await.is_err());
        remove_all(&server, &base).await.unwrap();
    }

    #[test]
    fn a_remote_entry_says_what_a_link_leads_to() {
        let mut link = FileAttributes::empty();
        link.set_symlink(true);
        link.permissions = Some(link.permissions.unwrap_or(0) | 0o777);
        let mut folder = FileAttributes::empty();
        folder.set_dir(true);
        folder.mtime = Some(1_700_000_000);
        let entry = super::entry("www".into(), &link, Some(&folder));
        assert_eq!(entry.kind, Kind::Link);
        assert!(entry.dir);
        assert_eq!(entry.size, 0);
        assert_eq!(entry.modified, Some(1_700_000_000));
        assert_eq!(entry.mode, Some(0o777));
    }

    #[test]
    fn a_dot_file_is_hidden() {
        let mut file = FileAttributes::empty();
        file.set_regular(true);
        file.size = Some(42);
        let entry = super::entry(".bashrc".into(), &file, None);
        assert!(entry.hidden);
        assert!(!entry.dir);
        assert_eq!(entry.size, 42);
    }
}
