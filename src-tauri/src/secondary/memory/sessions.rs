use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use ramure_domain::hosts::model::known_host::ServerKey;
use ramure_domain::sessions::ports::secondary::{KeyAnswer, SshConnection, SshDialer, TrustServer, Unreached};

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
}

impl MemoryServer {
    pub fn new(fingerprint: &str) -> Self {
        let key = ServerKey {
            algorithm: "ssh-ed25519".into(),
            fingerprint: fingerprint.into(),
            public: format!("ssh-ed25519 {fingerprint}"),
        };
        MemoryServer { key, password: None, files: HashMap::new(), agent: None, silent: false, drops: None, asked: Arc::default() }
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

    async fn close(&self) {
        let _ = self.hears("close".into());
    }
}
