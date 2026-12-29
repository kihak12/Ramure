//! What the sessions need from outside.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;

use crate::hosts::model::host::Tunnel;
use crate::hosts::model::known_host::ServerKey;
use crate::sessions::model::terminal::Size;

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

/// A connection to a server whose key is trusted. It waits for the user to prove who they are; once
/// they have, it carries a terminal. An error is a sentence: the connection dropped, or the key file
/// cannot be read.
#[async_trait]
pub trait SshConnection: Send + Sync {
    /// True if the server accepts this password.
    async fn try_password(&mut self, user: &str, password: &str) -> Result<bool, String>;

    /// Offers the private key of the file `path`.
    async fn try_key(&mut self, user: &str, path: &Path, passphrase: Option<&str>) -> Result<KeyAnswer, String>;

    /// Offers each key of the SSH agent. The comment of the one accepted; none if none is, or
    /// without an agent.
    async fn try_agent(&mut self, user: &str) -> Option<String>;

    /// Opens a terminal on the server, with the shell of the user.
    async fn open_terminal(&self, size: Size) -> Result<Box<dyn SshTerminal>, String>;

    async fn close(&self);
}

/// What comes from a terminal of a server.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// What it shows.
    Output(Vec<u8>),
    /// What it shows too, when the server keeps the errors apart.
    Errors(Vec<u8>),
    /// The shell ended, with this code.
    Exited(u32),
    /// The server is done with the session, and gives no code.
    Ending,
    /// The server closed the terminal: nothing follows.
    Closed,
}

/// A terminal of a server. An error is a sentence: the connection dropped.
#[async_trait]
pub trait SshTerminal: Send {
    /// What comes next. None once nothing will come any more, without the server having closed the
    /// terminal. Giving up waiting loses nothing.
    async fn next(&mut self) -> Option<Said>;

    async fn write(&mut self, data: &[u8]) -> Result<(), String>;

    async fn resize(&mut self, size: Size);

    async fn close(&mut self);
}

/// Carries the tunnels over the connections `C` of the sessions. It says every change of a tunnel
/// itself: they come from its connections too.
#[async_trait]
pub trait TunnelEngine<C>: Send + Sync {
    /// The connection of a session is ready: the tunnels of its group go through it.
    fn attach(&self, group: &str, connection: &Arc<C>);

    /// That connection has ended: the tunnels of the group wait for the next one, and keep their
    /// ports. Nothing changes if another one has already taken its place.
    fn detach(&self, group: &str, connection: &Arc<C>);

    /// Starts a tunnel that passed `check`, or starts it again if it runs. One that cannot listen
    /// goes to `failed`, with its message.
    async fn start(&self, group: &str, owner: &str, tunnel: Tunnel);

    /// Stops a tunnel, and frees its port before returning.
    async fn stop(&self, group: &str, id: &str);

    /// Stops every tunnel of a group, and forgets the group.
    async fn close(&self, group: &str);
}

/// The files that the logs are written in. An error is a sentence, with the path and what to do.
pub trait SessionLog: Send + Sync {
    /// Opens a file to write at its end; creates it, and its folder, if needed.
    fn open(&self, path: &str) -> Result<Box<dyn LogFile>, String>;

    fn create_folder(&self, path: &str) -> Result<(), String>;
}

pub trait LogFile: Send {
    /// True if nothing was in the file when it was opened.
    fn is_new(&self) -> bool;

    /// Writes `text` at the end: it can be read at once in the file.
    fn add(&mut self, text: &str) -> Result<(), String>;
}

/// The shell of the user, on this machine.
pub trait LocalShell: Send + Sync {
    /// Starts it in a terminal of its own, in the folder `cwd`, or in the home folder if that one is
    /// not there.
    fn start(&self, size: Size, cwd: Option<&str>) -> Result<StartedShell, String>;
}

pub struct StartedShell {
    /// As it is shown: `bash`, `zsh`, `powershell`.
    pub name: String,
    pub folder: PathBuf,
    pub terminal: Box<dyn LocalTerminal>,
    /// What the terminal shows. Reading it blocks.
    pub output: Box<dyn Read + Send>,
    pub process: Box<dyn ShellProcess>,
}

/// A terminal of this machine. Dropping it closes it.
pub trait LocalTerminal: Send {
    fn write(&mut self, data: &[u8]) -> Result<(), String>;

    fn resize(&self, size: Size) -> Result<(), String>;

    /// Stops the shell.
    fn stop(&mut self) -> Result<(), String>;

    /// Is a program other than the shell itself running in the foreground? None if the system does
    /// not say.
    fn runs_a_program(&self) -> Option<bool>;
}

pub trait ShellProcess: Send {
    /// Blocks until the shell ends.
    fn wait(&mut self) -> ShellEnd;
}

/// How a shell ended, as far as the system says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShellEnd {
    pub code: Option<u32>,
    /// The signal that stopped it, if it did not end by itself.
    pub signal: Option<String>,
}
