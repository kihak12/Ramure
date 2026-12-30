use std::collections::{BTreeMap, HashSet};
use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll};

use async_trait::async_trait;
use ramure_domain::files::model::connection::{ConnectError, Security};
use ramure_domain::files::model::entry::{Entry, Kind, Listing, Meta, Stamp};
use ramure_domain::files::model::error::FsError;
use ramure_domain::files::model::paths::Paths;
use ramure_domain::files::ports::secondary::{FileSystem, FtpDialer, FtpTarget, Reader, SftpStarter, Writer};
use ramure_domain::hosts::model::certificate::Unverified;
use ramure_domain::hosts::ports::secondary::TrustCertificate;
use ramure_domain::sessions::ports::secondary::SshConnection;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

use super::sessions::MemoryServer;

/// The date of every file: they are told apart by their size.
const WRITTEN: i64 = 1_700_000_000;

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Dir,
    File { bytes: Vec<u8>, mode: Option<u32> },
    Link(String),
}

#[derive(Default)]
struct State {
    nodes: BTreeMap<String, Node>,
    /// What cannot be read nor written.
    denied: HashSet<String>,
    /// Names that a folder lists, and that lead elsewhere.
    lies: Vec<(String, String)>,
    /// The bytes that still go through before the connection is cut; none when it holds.
    left: Option<usize>,
    lost: bool,
}

/// A place in memory. It behaves as this machine does, or as a server: the paths, the names it
/// lists and what a rename does then differ, and the connection of a server may be cut.
#[derive(Clone)]
pub struct MemoryFs {
    server: bool,
    state: Arc<Mutex<State>>,
}

impl MemoryFs {
    pub fn machine() -> Self {
        let fs = MemoryFs { server: false, state: Arc::default() };
        fs.folder("/home/ada")
    }

    pub fn server() -> Self {
        MemoryFs { server: true, ..Self::machine() }
    }

    /// Adds a folder, with those above it.
    pub fn folder(self, path: &str) -> Self {
        for (at, _) in path.match_indices('/').skip(1).chain([(path.len(), "")]) {
            self.state().nodes.entry(path[..at].to_string()).or_insert(Node::Dir);
        }
        self
    }

    pub fn file(self, path: &str, bytes: impl AsRef<[u8]>) -> Self {
        self.with(path, Node::File { bytes: bytes.as_ref().to_vec(), mode: None })
    }

    pub fn link(self, path: &str, to: &str) -> Self {
        self.with(path, Node::Link(to.to_string()))
    }

    fn with(self, path: &str, node: Node) -> Self {
        let fs = self.folder(path.rsplit_once('/').unwrap().0);
        fs.state().nodes.insert(path.to_string(), node);
        fs
    }

    pub fn mode(self, path: &str, bits: u32) -> Self {
        if let Some(Node::File { mode, .. }) = self.state().nodes.get_mut(path) {
            *mode = Some(bits);
        }
        self
    }

    pub fn deny(self, path: &str) -> Self {
        self.state().denied.insert(path.to_string());
        self
    }

    /// The folder `dir` lists a file `name` that is not one of its names.
    pub fn lie(self, dir: &str, name: &str) -> Self {
        self.state().lies.push((dir.to_string(), name.to_string()));
        self
    }

    /// Cuts the connection once this many bytes were read or written.
    pub fn cut_after(self, bytes: usize) -> Self {
        self.state().left = Some(bytes);
        self
    }

    /// Cuts the connection now.
    pub fn cut(&self) {
        self.state().lost = true;
    }

    /// The text of a file; none when there is no file there.
    pub fn text(&self, path: &str) -> Option<String> {
        match self.state().nodes.get(path) {
            Some(Node::File { bytes, .. }) => Some(String::from_utf8_lossy(bytes).to_string()),
            _ => None,
        }
    }

    pub fn mode_of(&self, path: &str) -> Option<u32> {
        match self.state().nodes.get(path) {
            Some(Node::File { mode, .. }) => *mode,
            _ => None,
        }
    }

    /// Everything under a folder, from it.
    pub fn tree(&self, dir: &str) -> Vec<String> {
        self.state().nodes.keys().filter_map(|path| path.strip_prefix(&format!("{dir}/"))).map(String::from).collect()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    /// The path as the nodes name it: on Windows, that of the machine is joined with "\".
    fn key(&self, path: &str) -> String {
        if self.server { path.to_string() } else { path.replace('\\', "/") }
    }

    /// The state, for a request about `path`: refused if the connection is lost, or the access denied.
    fn ask(&self, path: &str) -> Result<(MutexGuard<'_, State>, String), FsError> {
        let (state, key) = (self.state(), self.key(path));
        if state.lost {
            return Err(FsError::Lost);
        }
        if state.denied.contains(&key) {
            return Err(FsError::other(format!("Access denied to {path}.")));
        }
        Ok((state, key))
    }

    fn missing(path: &str) -> FsError {
        FsError::other(format!("{path} does not exist, or no longer does."))
    }
}

impl State {
    fn meta(&self, path: &str) -> Option<Meta> {
        let (kind, size, mode) = match self.nodes.get(path)? {
            Node::Dir => (Kind::Dir, 0, None),
            Node::File { bytes, mode } => (Kind::File, bytes.len() as u64, *mode),
            Node::Link(_) => (Kind::Link, 0, None),
        };
        Some(Meta { kind, size, mode, modified: Some(WRITTEN) })
    }

    fn followed(&self, path: &str) -> Option<Meta> {
        match self.nodes.get(path)? {
            Node::Link(to) => self.followed(to),
            _ => self.meta(path),
        }
    }

    fn children(&self, dir: &str) -> Vec<(String, Meta)> {
        let real = self.nodes.keys().filter_map(|path| {
            let name = path.strip_prefix(dir)?.strip_prefix('/')?;
            (!name.contains('/')).then(|| (name.to_string(), self.meta(path).unwrap()))
        });
        let file = Meta { kind: Kind::File, size: 0, mode: None, modified: Some(WRITTEN) };
        real.chain(self.lies.iter().filter(|(at, _)| at == dir).map(|(_, name)| (name.clone(), file))).collect()
    }

    /// How many of these bytes go through; the connection is cut once none does.
    fn pass(&mut self, bytes: usize) -> io::Result<usize> {
        let through = self.left.map_or(bytes, |left| left.min(bytes));
        if self.lost || (through == 0 && bytes > 0) {
            self.lost = true;
            return Err(io::ErrorKind::ConnectionReset.into());
        }
        self.left = self.left.map(|left| left - through);
        Ok(through)
    }
}

#[async_trait]
impl FileSystem for MemoryFs {
    fn paths(&self) -> Paths {
        if self.server { Paths::Remote } else { Paths::Local }
    }

    fn trusts_names(&self) -> bool {
        !self.server
    }

    fn replaces_in_one_step(&self) -> bool {
        !self.server
    }

    fn is_lost(&self) -> bool {
        self.state().lost
    }

    async fn home(&self) -> Result<String, FsError> {
        self.ask("/home/ada").map(|(_, home)| home)
    }

    async fn list(&self, path: &str) -> Result<Listing, FsError> {
        let path = if matches!(path, "" | "~") { "/home/ada" } else { path };
        let (state, key) = self.ask(path)?;
        if !state.followed(&key).is_some_and(|meta| meta.is_dir()) {
            return Err(Self::missing(path));
        }
        let entry = |(name, meta): (String, Meta)| Entry {
            hidden: name.starts_with('.'),
            dir: state.followed(&format!("{key}/{name}")).is_some_and(|target| target.is_dir()),
            name,
            kind: meta.kind,
            size: meta.size,
            modified: meta.modified,
            mode: meta.mode,
        };
        let entries = state.children(&key).into_iter().map(entry).collect();
        Ok(Listing { path: path.to_string(), parent: self.paths().parent_of(path), entries })
    }

    async fn children(&self, path: &str) -> Result<Vec<(String, Meta)>, FsError> {
        let (state, key) = self.ask(path)?;
        if state.nodes.get(&key) != Some(&Node::Dir) {
            return Err(Self::missing(path));
        }
        Ok(state.children(&key))
    }

    async fn lstat(&self, path: &str) -> Result<Option<Meta>, FsError> {
        if self.is_lost() {
            return Err(FsError::Lost);
        }
        Ok(self.state().meta(&self.key(path)))
    }

    async fn stat(&self, path: &str) -> Result<Meta, FsError> {
        let (state, key) = self.ask(path)?;
        state.followed(&key).ok_or_else(|| Self::missing(path))
    }

    async fn stamp(&self, path: &str) -> Result<Option<Stamp>, FsError> {
        let (state, key) = self.ask(path)?;
        Ok(state.followed(&key).map(|meta| Stamp { size: meta.size, modified: WRITTEN }))
    }

    async fn mkdir(&self, path: &str) -> Result<(), FsError> {
        let (mut state, key) = self.ask(path)?;
        if state.nodes.contains_key(&key) {
            return Err(FsError::other(format!("{path} already exists.")));
        }
        state.nodes.insert(key, Node::Dir);
        Ok(())
    }

    async fn create_file(&self, path: &str) -> Result<(), FsError> {
        let (mut state, key) = self.ask(path)?;
        if state.nodes.contains_key(&key) {
            return Err(FsError::other(format!("{path} already exists.")));
        }
        state.nodes.insert(key, Node::File { bytes: Vec::new(), mode: None });
        Ok(())
    }

    async fn rename(&self, from: &str, to: &str) -> Result<(), FsError> {
        let ((mut state, from_key), to_key) = (self.ask(from)?, self.key(to));
        if !state.nodes.contains_key(&from_key) {
            return Err(Self::missing(from));
        }
        // As a server does, or as a system does of a folder.
        if from_key != to_key && state.nodes.get(&to_key).is_some_and(|there| self.server || *there == Node::Dir) {
            return Err(FsError::other(format!("The operation on {from} was refused: {to} is taken.")));
        }
        let under = format!("{from_key}/");
        let moved: Vec<String> = state.nodes.keys().filter(|path| **path == from_key || path.starts_with(&under)).cloned().collect();
        for path in moved {
            let node = state.nodes.remove(&path).unwrap();
            state.nodes.insert(format!("{to_key}{}", &path[from_key.len()..]), node);
        }
        Ok(())
    }

    async fn remove_file(&self, path: &str) -> Result<(), FsError> {
        let (mut state, key) = self.ask(path)?;
        match state.nodes.get(&key) {
            None => return Err(Self::missing(path)),
            Some(Node::Dir) => return Err(FsError::other(format!("{path} is a folder."))),
            Some(_) => state.nodes.remove(&key),
        };
        Ok(())
    }

    async fn remove_dir(&self, path: &str) -> Result<(), FsError> {
        let (mut state, key) = self.ask(path)?;
        if !state.children(&key).is_empty() {
            return Err(FsError::other(format!("{path} is not empty.")));
        }
        state.nodes.remove(&key).map(drop).ok_or_else(|| Self::missing(path))
    }

    async fn reader(&self, path: &str) -> Result<Reader, FsError> {
        let (state, mut key) = self.ask(path)?;
        while let Some(Node::Link(to)) = state.nodes.get(&key) {
            key = to.clone();
        }
        let Some(Node::File { bytes, .. }) = state.nodes.get(&key) else { return Err(Self::missing(path)) };
        Ok(Box::new(Open { state: self.state.clone(), path: key, rest: bytes.clone() }))
    }

    async fn writer(&self, path: &str) -> Result<Writer, FsError> {
        let (mut state, key) = self.ask(path)?;
        if !key.rsplit_once('/').is_some_and(|(dir, _)| state.nodes.get(dir) == Some(&Node::Dir)) {
            return Err(Self::missing(path));
        }
        state.nodes.insert(key.clone(), Node::File { bytes: Vec::new(), mode: None });
        Ok(Box::new(Open { state: self.state.clone(), path: key, rest: Vec::new() }))
    }

    async fn set_mode(&self, path: &str, bits: u32) {
        if let Some(Node::File { mode, .. }) = self.state().nodes.get_mut(&self.key(path)) {
            *mode = Some(bits);
        }
    }

    async fn close(&self) {
        self.state().lost = true;
    }
}

/// A file being read or written.
struct Open {
    state: Arc<Mutex<State>>,
    path: String,
    /// What is still to read.
    rest: Vec<u8>,
}

impl AsyncRead for Open {
    fn poll_read(self: Pin<&mut Self>, _: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let through = this.state.lock().unwrap().pass(this.rest.len().min(buf.remaining()))?;
        buf.put_slice(&this.rest[..through]);
        this.rest.drain(..through);
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for Open {
    fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        let mut state = self.state.lock().unwrap();
        let through = state.pass(buf.len())?;
        if let Some(Node::File { bytes, .. }) = state.nodes.get_mut(&self.path) {
            bytes.extend_from_slice(&buf[..through]);
        }
        Poll::Ready(Ok(through))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(self.state.lock().unwrap().pass(0).map(drop))
    }
}

/// The files that SFTP shows on an SSH server; none on a server that has no SFTP.
#[derive(Clone)]
pub struct MemorySftp(pub Option<MemoryFs>);

#[async_trait]
impl SftpStarter<MemoryServer> for MemorySftp {
    async fn start(&self, connection: MemoryServer) -> Result<Arc<dyn FileSystem>, String> {
        match &self.0 {
            Some(files) => Ok(Arc::new(files.clone())),
            None => {
                connection.close().await;
                Err("The server did not start SFTP.".into())
            }
        }
    }
}

/// An FTP server, that remembers what it was asked.
#[derive(Clone)]
pub struct MemoryFtp {
    pub files: MemoryFs,
    user: String,
    password: String,
    /// The fingerprint of its certificate, that this machine cannot verify.
    certificate: Option<String>,
    /// What is said of it when nothing answers.
    down: Option<String>,
    asked: Arc<Mutex<Vec<String>>>,
}

impl MemoryFtp {
    pub fn new(user: &str, password: &str) -> Self {
        MemoryFtp { files: MemoryFs::server(), user: user.into(), password: password.into(), certificate: None, down: None, asked: Arc::default() }
    }

    pub fn certificate(self, fingerprint: &str) -> Self {
        MemoryFtp { certificate: Some(fingerprint.into()), ..self }
    }

    pub fn down(self, said: &str) -> Self {
        MemoryFtp { down: Some(said.into()), ..self }
    }

    /// What was asked since the last call, in order.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }

    /// Connects, up to the certificate.
    fn reach(&self, target: &FtpTarget, trusts: &TrustCertificate) -> Result<(), ConnectError> {
        self.asked.lock().unwrap().push(format!("reach {}:{}", target.host, target.port));
        if let Some(said) = &self.down {
            return Err(ConnectError::other(said.as_str()));
        }
        match &self.certificate {
            Some(fingerprint) if target.security != Security::None && !trusts(fingerprint) => Err(ConnectError::Certificate(Box::new(Unverified {
                fingerprint: fingerprint.clone(),
                reason: "selfSigned".into(),
                names: vec![],
                detail: String::new(),
                issued_by: String::new(),
                valid_from: None,
                valid_until: None,
                previous: None,
            }))),
            _ => Ok(()),
        }
    }
}

#[async_trait]
impl FtpDialer for MemoryFtp {
    async fn dial(&self, target: FtpTarget, trusts: TrustCertificate) -> Result<Arc<dyn FileSystem>, ConnectError> {
        self.reach(&target, &trusts)?;
        self.asked.lock().unwrap().push(format!("sign in {} with {}", target.user, target.password));
        if (&target.user, &target.password) != (&self.user, &self.password) {
            return Err(ConnectError::Auth { message: "The server refused the user or the password.".into() });
        }
        Ok(Arc::new(self.files.clone()))
    }

    async fn check_certificate(&self, target: &FtpTarget, trusts: TrustCertificate) -> Result<(), ConnectError> {
        self.reach(target, &trusts)
    }
}
