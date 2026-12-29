//! What can be asked of the sessions.

use async_trait::async_trait;

use crate::hosts::model::host::Tunnel;
use crate::sessions::model::local_terminal::{Closed as LocalClosed, Opened};
use crate::sessions::model::log::JournalOpen;
use crate::sessions::model::sign_in::{Login, SignedIn, SshError};
use crate::sessions::model::ssh_session::{Closed as SshClosed, ConnectParams, Connected, TestParams, Tested};

/// Opens connections of the type `C`, which only the adapters look into.
#[async_trait]
pub trait SignIn<C>: Send + Sync {
    /// Connects to a server, checks its key and authenticates the user. A failure leaves no
    /// connection open.
    async fn sign_in(&self, login: Login) -> Result<SignedIn<C>, SshError>;
}

/// Receives what a terminal shows, as it comes. False once nobody looks at it any more.
pub type Show = Box<dyn Fn(Vec<u8>) -> bool + Send + Sync>;

/// The terminals open on the servers.
#[async_trait]
pub trait RunSshSession: Send + Sync {
    /// Tests a host: connection, fingerprint and authentication, then disconnects at once. No
    /// terminal is opened, nothing is saved, except the fingerprint the user asks to remember.
    async fn test(&self, params: TestParams) -> Result<Tested, SshError>;

    /// Signs in to a server and opens a terminal there. Nothing is read of it before
    /// `until_closed`.
    async fn open(&self, params: ConnectParams) -> Result<Connected, SshError>;

    /// Gives `show` what the terminal of the session `id` shows, until the session ends: how it
    /// did. None if there is no such session, or if its terminal is already shown.
    async fn until_closed(&self, id: u32, show: Show) -> Option<SshClosed>;

    /// Types `data` in the terminal.
    fn write(&self, id: u32, data: String) -> Result<(), String>;

    fn resize(&self, id: u32, cols: u32, rows: u32) -> Result<(), String>;

    /// Ends the session: `until_closed` returns.
    fn close(&self, id: u32) -> Result<(), String>;
}

/// The tunnels of the sessions. They belong to a group, the stable key of a tab, and wait for the
/// next connection when it drops.
#[async_trait]
pub trait RunTunnels: Send + Sync {
    /// Starts a tunnel in a group, or starts it again if one with the same `id` runs. `owner`: the
    /// display name of the host, for the message of a port that this tunnel holds when another
    /// group asks for it. A tunnel that cannot listen is not an error here: its state says why.
    async fn start(&self, group: &str, owner: &str, tunnel: Tunnel) -> Result<(), String>;

    /// Stops one tunnel and frees its port.
    async fn stop(&self, group: &str, id: &str);

    /// Stops every tunnel of a group, frees their ports, and forgets the group: the session is over
    /// for good.
    async fn close(&self, group: &str);
}

/// The terminals of this machine, each with the shell of the user. Nothing here is async: a
/// pseudo-terminal is read and waited for by a thread.
pub trait RunLocalTerminal: Send + Sync {
    /// Opens a terminal in the folder `cwd`, or in the home folder. Nothing is read of it before
    /// `relay`.
    fn open(&self, cols: u16, rows: u16, cwd: Option<&str>, journal: Option<&JournalOpen>) -> Result<Opened, String>;

    /// Gives `show` what the terminal shows, until there is no more of it. Blocks meanwhile.
    fn relay(&self, id: u32, show: Show);

    /// Waits for the shell to end, then puts the terminal away: how it ended. Blocks meanwhile. A
    /// program that the shell left behind may still show something: `relay` ends on its own.
    fn until_closed(&self, id: u32) -> Option<LocalClosed>;

    /// Types `data` in the terminal.
    fn write(&self, id: u32, data: &str) -> Result<(), String>;

    fn resize(&self, id: u32, cols: u16, rows: u16) -> Result<(), String>;

    /// Stops the shell: `until_closed` returns.
    fn close(&self, id: u32) -> Result<(), String>;

    /// For each terminal of `ids`, in order: `true` if a program runs in it, `false` if the shell
    /// waits at its prompt or the terminal is closed, none if there is no way to know. The interface
    /// uses it before closing a tab or the window (guidelines, section 9.20).
    fn busy(&self, ids: &[u32]) -> Result<Vec<Option<bool>>, String>;
}

/// The logs of the sessions, by the key of each: `ssh:3`, `local:2`.
pub trait KeepSessionLog: Send + Sync {
    /// Starts the log of a session that is already open. The path of its file.
    fn start(&self, key: &str, open: &JournalOpen) -> Result<String, String>;

    /// Closes the log of a session. The path of its file, if there was one.
    fn stop(&self, key: &str) -> Option<String>;

    /// The log folder when the setting is empty.
    fn default_folder(&self) -> Option<String>;

    /// Shows the log folder in the file manager of the system, creating it if needed.
    fn show_folder(&self, path: &str) -> Result<(), String>;
}
