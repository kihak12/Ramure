use std::collections::HashMap;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use ramure_domain::hosts::model::host::Tunnel;
use ramure_domain::hosts::model::known_host::ServerKey;
use ramure_domain::sessions::model::terminal::Size;
use ramure_domain::sessions::ports::secondary::{
    KeyAnswer, LocalShell, LocalTerminal, LogFile, Said, SessionLog, ShellEnd, ShellProcess, SshConnection, SshDialer, SshTerminal, StartedShell,
    TrustServer, TunnelEngine, Unreached,
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

/// A server in memory, with the keys of the user who connects to it. It is its own connection, and
/// remembers what it was asked.
#[derive(Clone)]
pub struct MemoryServer {
    pub key: ServerKey,
    password: Option<String>,
    /// The key files of the user, by name: the passphrase of a protected one, and whether the server
    /// accepts it.
    files: HashMap<String, (Option<String>, bool)>,
    /// The comment of the key that the agent holds, and that the server accepts.
    agent: Option<String>,
    silent: bool,
    /// What the network says as it drops the connection, once the server is trusted.
    drops: Option<String>,
    asked: Arc<Mutex<Vec<String>>>,
    terminal: Arc<Mutex<Scene>>,
}

/// What the test makes of the terminals of a server.
#[derive(Default)]
struct Scene {
    /// To the last terminal opened; none once the connection is silent.
    says: Option<UnboundedSender<Said>>,
    /// Why the server opens no terminal.
    refused: Option<String>,
    /// What the network says as it drops what is typed.
    broken: Option<String>,
}

impl MemoryServer {
    pub fn new(fingerprint: &str) -> Self {
        let key = ServerKey {
            algorithm: "ssh-ed25519".into(),
            fingerprint: fingerprint.into(),
            public: format!("ssh-ed25519 {fingerprint}"),
        };
        MemoryServer { key, password: None, files: HashMap::new(), agent: None, silent: false, drops: None, asked: Arc::default(), terminal: Arc::default() }
    }

    pub fn password(mut self, password: &str) -> Self {
        self.password = Some(password.into());
        self
    }

    /// The user has the key `name`, which the server accepts or not.
    pub fn file(mut self, name: &str, passphrase: Option<&str>, accepted: bool) -> Self {
        self.files.insert(name.into(), (passphrase.map(String::from), accepted));
        self
    }

    pub fn agent(mut self, comment: &str) -> Self {
        self.agent = Some(comment.into());
        self
    }

    pub fn silent(mut self) -> Self {
        self.silent = true;
        self
    }

    pub fn drops(mut self, said: &str) -> Self {
        self.drops = Some(said.into());
        self
    }

    /// What was asked since the last call, in order.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }

    /// The last terminal opened shows something, or ends.
    pub fn says(&self, said: Said) {
        self.terminal.lock().unwrap().says.as_ref().unwrap().send(said).unwrap();
    }

    /// Nothing comes from the last terminal opened any more.
    pub fn falls_silent(&self) {
        self.terminal.lock().unwrap().says = None;
    }

    pub fn refuse_terminal(&self, said: &str) {
        self.terminal.lock().unwrap().refused = Some(said.into());
    }

    /// What is typed from now on reaches nobody.
    pub fn breaks(&self, said: &str) {
        self.terminal.lock().unwrap().broken = Some(said.into());
    }

    fn hears(&self, asked: String) -> Result<(), String> {
        self.asked.lock().unwrap().push(asked);
        self.drops.clone().map_or(Ok(()), Err)
    }
}

#[async_trait]
impl SshDialer for MemoryServer {
    type Connection = MemoryServer;

    async fn dial(&self, host: &str, port: u16, _within: Duration, trusts: TrustServer, tunnels: Option<String>) -> Result<Self, Unreached> {
        let tunnels = tunnels.map(|group| format!(" for {group}")).unwrap_or_default();
        self.asked.lock().unwrap().push(format!("dial {host}:{port}{tunnels}"));
        if self.silent {
            return Err(Unreached::Silent);
        }
        if !trusts(&self.key) {
            return Err(Unreached::Refused("Unknown server key".into()));
        }
        Ok(self.clone())
    }
}

#[async_trait]
impl SshConnection for MemoryServer {
    async fn try_password(&mut self, user: &str, password: &str) -> Result<bool, String> {
        self.hears(format!("password {password} of {user}"))?;
        Ok(self.password.as_deref() == Some(password))
    }

    async fn try_key(&mut self, _user: &str, path: &Path, passphrase: Option<&str>) -> Result<KeyAnswer, String> {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let with = passphrase.map(|passphrase| format!(" with {passphrase}")).unwrap_or_default();
        self.hears(format!("key {name}{with}"))?;
        match self.files.get(&name) {
            None => Err(format!("{name}: No such file")),
            Some((Some(needed), _)) if passphrase != Some(needed) => Ok(KeyAnswer::Locked),
            Some((_, true)) => Ok(KeyAnswer::Accepted),
            Some((_, false)) => Ok(KeyAnswer::Refused),
        }
    }

    async fn try_agent(&mut self, _user: &str) -> Option<String> {
        self.hears("agent".into()).ok()?;
        self.agent.clone()
    }

    async fn open_terminal(&self, size: Size) -> Result<Box<dyn SshTerminal>, String> {
        self.hears(format!("terminal {}x{}", size.cols, size.rows))?;
        let mut scene = self.terminal.lock().unwrap();
        if let Some(refused) = &scene.refused {
            return Err(refused.clone());
        }
        let (says, heard) = unbounded_channel();
        scene.says = Some(says);
        Ok(Box::new(MemoryTerminal { server: self.clone(), heard }))
    }

    async fn close(&self) {
        let _ = self.hears("close".into());
    }
}

struct MemoryTerminal {
    server: MemoryServer,
    heard: UnboundedReceiver<Said>,
}

#[async_trait]
impl SshTerminal for MemoryTerminal {
    async fn next(&mut self) -> Option<Said> {
        self.heard.recv().await
    }

    async fn write(&mut self, data: &[u8]) -> Result<(), String> {
        self.server.hears(format!("write {}", String::from_utf8_lossy(data)))?;
        self.server.terminal.lock().unwrap().broken.clone().map_or(Ok(()), Err)
    }

    async fn resize(&mut self, size: Size) {
        let _ = self.server.hears(format!("resize {}x{}", size.cols, size.rows));
    }

    async fn close(&mut self) {
        let _ = self.server.hears("close terminal".into());
    }
}

/// Tunnels that carry nothing, and remember what they were asked.
#[derive(Clone, Default)]
pub struct MemoryTunnels {
    asked: Arc<Mutex<Vec<String>>>,
    /// The connection of each group.
    attached: Arc<Mutex<HashMap<String, Arc<MemoryServer>>>>,
}

impl MemoryTunnels {
    /// What was asked since the last call, in order.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }

    fn hears(&self, asked: String) {
        self.asked.lock().unwrap().push(asked);
    }
}

#[async_trait]
impl TunnelEngine<MemoryServer> for MemoryTunnels {
    fn attach(&self, group: &str, connection: &Arc<MemoryServer>) {
        self.hears(format!("attach {group}"));
        self.attached.lock().unwrap().insert(group.into(), connection.clone());
    }

    fn detach(&self, group: &str, connection: &Arc<MemoryServer>) {
        let attached = self.attached.lock().unwrap().remove(group).unwrap();
        assert!(Arc::ptr_eq(&attached, connection), "another connection than the one of {group}");
        self.hears(format!("detach {group}"));
    }

    async fn start(&self, group: &str, owner: &str, tunnel: Tunnel) {
        self.hears(format!("start {} in {group} of {owner}", tunnel.id));
    }

    async fn stop(&self, group: &str, id: &str) {
        self.hears(format!("stop {id} in {group}"));
    }

    async fn close(&self, group: &str) {
        self.hears(format!("close {group}"));
    }
}

/// Files in memory, for the logs.
#[derive(Clone, Default)]
pub struct MemoryLogs(Arc<Mutex<Folder>>);

#[derive(Default)]
struct Folder {
    files: HashMap<String, String>,
    created: Vec<String>,
    /// Why nothing opens.
    refused: Option<String>,
}

struct MemoryLog {
    path: String,
    new: bool,
    folder: MemoryLogs,
}

impl MemoryLogs {
    /// What a file holds; nothing if it was never opened.
    pub fn read(&self, path: &str) -> String {
        self.0.lock().unwrap().files.get(path).cloned().unwrap_or_default()
    }

    /// The folders created.
    pub fn folders(&self) -> Vec<String> {
        self.0.lock().unwrap().created.clone()
    }

    pub fn refuse(&self, why: &str) {
        self.0.lock().unwrap().refused = Some(why.into());
    }

    fn allowed(&self) -> Result<(), String> {
        self.0.lock().unwrap().refused.clone().map_or(Ok(()), Err)
    }
}

impl SessionLog for MemoryLogs {
    fn open(&self, path: &str) -> Result<Box<dyn LogFile>, String> {
        self.allowed()?;
        let new = self.0.lock().unwrap().files.entry(path.into()).or_default().is_empty();
        Ok(Box::new(MemoryLog { path: path.into(), new, folder: self.clone() }))
    }

    fn create_folder(&self, path: &str) -> Result<(), String> {
        self.allowed()?;
        self.0.lock().unwrap().created.push(path.into());
        Ok(())
    }
}

impl LogFile for MemoryLog {
    fn is_new(&self) -> bool {
        self.new
    }

    fn add(&mut self, text: &str) -> Result<(), String> {
        self.folder.allowed()?;
        self.folder.0.lock().unwrap().files.get_mut(&self.path).unwrap().push_str(text);
        Ok(())
    }
}

/// The shell `sh`, in memory: it shows what the test says, and ends when the test says it.
#[derive(Clone, Default)]
pub struct MemoryShell(Arc<Mutex<Shell>>);

#[derive(Default)]
struct Shell {
    asked: Vec<String>,
    /// To the last terminal opened.
    shows: Option<Sender<Vec<u8>>>,
    ends: Option<Sender<ShellEnd>>,
    program: Option<bool>,
    refused: Option<String>,
}

impl MemoryShell {
    /// What was asked since the last call, in order.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap().asked)
    }

    /// One packet of output.
    pub fn shows(&self, text: &str) {
        self.0.lock().unwrap().shows.as_ref().unwrap().send(text.into()).unwrap();
    }

    /// The shell ends, and shows nothing more.
    pub fn ends(&self, end: ShellEnd) {
        let mut shell = self.0.lock().unwrap();
        shell.shows = None;
        if let Some(ends) = shell.ends.take() {
            let _ = ends.send(end);
        }
    }

    pub fn runs_a_program(&self, program: Option<bool>) {
        self.0.lock().unwrap().program = program;
    }

    pub fn refuse(&self, why: &str) {
        self.0.lock().unwrap().refused = Some(why.into());
    }
}

impl LocalShell for MemoryShell {
    fn start(&self, size: Size, cwd: Option<&str>) -> Result<StartedShell, String> {
        let mut shell = self.0.lock().unwrap();
        if let Some(refused) = &shell.refused {
            return Err(refused.clone());
        }
        let place = cwd.map_or("at home".to_string(), |cwd| format!("in {cwd}"));
        shell.asked.push(format!("start {}x{} {place}", size.cols, size.rows));
        let ((shows, output), (ends, end)) = (channel(), channel());
        (shell.shows, shell.ends) = (Some(shows), Some(ends));
        Ok(StartedShell {
            name: "sh".into(),
            folder: PathBuf::from(cwd.unwrap_or("/home/ada")),
            terminal: Box::new(self.clone()),
            output: Box::new(Packets(output)),
            process: Box::new(Process(end)),
        })
    }
}

impl LocalTerminal for MemoryShell {
    fn write(&mut self, data: &[u8]) -> Result<(), String> {
        self.0.lock().unwrap().asked.push(format!("write {}", String::from_utf8_lossy(data)));
        Ok(())
    }

    fn resize(&self, size: Size) -> Result<(), String> {
        self.0.lock().unwrap().asked.push(format!("resize {}x{}", size.cols, size.rows));
        Ok(())
    }

    fn stop(&mut self) -> Result<(), String> {
        self.0.lock().unwrap().asked.push("stop".into());
        self.ends(ShellEnd { code: None, signal: Some("Terminated".into()) });
        Ok(())
    }

    fn runs_a_program(&self) -> Option<bool> {
        self.0.lock().unwrap().program
    }
}

struct Process(Receiver<ShellEnd>);

impl ShellProcess for Process {
    fn wait(&mut self) -> ShellEnd {
        self.0.recv().unwrap_or_default()
    }
}

/// Gives back one packet at a time, and ends with the shell.
struct Packets(Receiver<Vec<u8>>);

impl Read for Packets {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let Ok(packet) = self.0.recv() else { return Ok(0) };
        buffer[..packet.len()].copy_from_slice(&packet);
        Ok(packet.len())
    }
}
