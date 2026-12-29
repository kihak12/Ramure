use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use async_trait::async_trait;
use ramure_domain::hosts::model::host::Host;
use ramure_domain::hosts::model::hostfile::{Found, plan_key};
use ramure_domain::hosts::model::key::KeyInfo;
use ramure_domain::hosts::model::known_host::{Known, ServerKey};
use ramure_domain::hosts::ports::secondary::{HostBook, HostFiles, KeyFiles, KnownHosts, SecretStore, SshConfig, TrustedCertificates, Unread};

#[derive(Default)]
pub struct MemoryBook(Mutex<Vec<Host>>);

impl MemoryBook {
    pub fn of(hosts: Vec<Host>) -> Self {
        MemoryBook(Mutex::new(hosts))
    }
}

impl HostBook for MemoryBook {
    fn list(&self) -> Result<Vec<Host>, String> {
        let mut hosts = self.0.lock().unwrap().clone();
        hosts.sort_by_key(|h| (h.group.to_lowercase(), h.alias.to_lowercase()));
        Ok(hosts)
    }

    fn write(&self, host: &Host) -> Result<(), String> {
        let mut hosts = self.0.lock().unwrap();
        hosts.retain(|h| h.id != host.id);
        hosts.push(host.clone());
        Ok(())
    }

    fn delete(&self, id: &str, _at: i64) -> Result<(), String> {
        self.0.lock().unwrap().retain(|h| h.id != id);
        Ok(())
    }
}

#[derive(Default)]
pub struct MemoryCertificates(Mutex<HashMap<(String, u16), String>>);

fn server(host: &str, port: u16) -> (String, u16) {
    (host.trim().to_lowercase(), port)
}

impl TrustedCertificates for MemoryCertificates {
    fn trusted(&self, host: &str, port: u16) -> Option<String> {
        self.0.lock().unwrap().get(&server(host, port)).cloned()
    }

    fn trust(&self, host: &str, port: u16, fingerprint: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(server(host, port), fingerprint.to_string());
        Ok(())
    }

    fn forget(&self, host: &str, port: u16) -> Result<(), String> {
        self.0.lock().unwrap().remove(&server(host, port));
        Ok(())
    }
}

/// The servers known, one by line.
#[derive(Default)]
pub struct MemoryKnownHosts {
    lines: Mutex<Vec<((String, u16), ServerKey)>>,
    /// Learns nothing, as a file that cannot be written.
    locked: bool,
}

impl MemoryKnownHosts {
    pub fn of(host: &str, port: u16, key: ServerKey) -> Self {
        MemoryKnownHosts { lines: Mutex::new(vec![(server(host, port), key)]), locked: false }
    }

    pub fn locked() -> Self {
        MemoryKnownHosts { locked: true, ..Default::default() }
    }
}

impl KnownHosts for MemoryKnownHosts {
    fn check(&self, host: &str, port: u16, key: &ServerKey) -> Known {
        let lines = self.lines.lock().unwrap();
        let here = |line: &((String, u16), ServerKey)| line.0 == server(host, port);
        if lines.iter().any(|line| here(line) && line.1 == *key) {
            return Known::Trusted;
        }
        match lines.iter().position(|line| here(line) && line.1.algorithm == key.algorithm) {
            Some(index) => Known::Changed { line: index + 1 },
            None => Known::Unknown,
        }
    }

    fn learn(&self, host: &str, port: u16, key: &ServerKey) -> Result<(), String> {
        if self.locked {
            return Err("known_hosts: Access denied.".into());
        }
        self.lines.lock().unwrap().push((server(host, port), key.clone()));
        Ok(())
    }
}

#[derive(Default)]
pub struct MemorySecrets {
    kept: Mutex<HashMap<String, String>>,
    /// Keeps nothing, as a keyring that stays locked.
    locked: bool,
}

impl MemorySecrets {
    pub fn locked() -> Self {
        MemorySecrets { locked: true, ..Default::default() }
    }

    /// The secret kept under `account`, for a test that does not wait.
    pub fn kept(&self, account: &str) -> Option<String> {
        self.kept.lock().unwrap().get(account).cloned()
    }

    pub fn put(&self, account: &str, secret: &str) {
        self.kept.lock().unwrap().insert(account.to_string(), secret.to_string());
    }
}

#[async_trait]
impl SecretStore for MemorySecrets {
    async fn available(&self) -> bool {
        !self.locked
    }

    async fn held(&self, account: &str) -> Option<String> {
        self.kept(account)
    }

    async fn keep(&self, account: &str, secret: &str) -> Result<(), String> {
        if self.locked {
            return Err("the keyring is locked".into());
        }
        self.put(account, secret);
        Ok(())
    }

    async fn forget(&self, account: &str) -> Result<(), String> {
        self.forget_later(account);
        Ok(())
    }

    fn forget_later(&self, account: &str) {
        self.kept.lock().unwrap().remove(account);
    }
}

/// Keys that are only names.
#[derive(Default)]
pub struct MemoryKeys(Mutex<Vec<String>>);

impl MemoryKeys {
    pub fn named(names: &[&str]) -> Self {
        MemoryKeys(Mutex::new(names.iter().map(|name| name.to_string()).collect()))
    }

    fn add(&self, name: &str, comment: &str, encrypted: bool) -> Result<KeyInfo, String> {
        if self.holds(name) {
            return Err(format!("“{name}” already exists."));
        }
        self.0.lock().unwrap().push(name.to_string());
        Ok(KeyInfo { comment: comment.into(), encrypted, ..described(name) })
    }
}

fn described(name: &str) -> KeyInfo {
    KeyInfo {
        name: name.into(),
        path: format!("~/.ssh/{name}"),
        public: format!("ssh-ed25519 {name}"),
        algorithm: "ssh-ed25519".into(),
        fingerprint: format!("SHA256:{name}"),
        comment: String::new(),
        encrypted: false,
    }
}

impl KeyFiles for MemoryKeys {
    fn list(&self) -> Result<Vec<KeyInfo>, String> {
        Ok(self.0.lock().unwrap().iter().map(|name| described(name)).collect())
    }

    fn holds(&self, name: &str) -> bool {
        self.0.lock().unwrap().iter().any(|n| n == name)
    }

    fn generate(&self, name: &str, passphrase: &str, comment: &str) -> Result<KeyInfo, String> {
        self.add(name, comment, !passphrase.is_empty())
    }

    fn import(&self, _source: &Path, name: &str) -> Result<KeyInfo, String> {
        self.add(name, "", false)
    }
}

/// `~/.ssh/config`: its text, or why it cannot be read, and the copy made before writing.
pub struct MemoryConfig {
    text: Mutex<Result<Option<String>, Unread>>,
    copy: Mutex<Option<String>>,
}

impl MemoryConfig {
    pub fn of(text: Result<Option<&str>, Unread>) -> Self {
        MemoryConfig { text: Mutex::new(text.map(|text| text.map(String::from))), copy: Mutex::default() }
    }
}

impl SshConfig for MemoryConfig {
    fn read(&self) -> Result<Option<String>, Unread> {
        self.text.lock().unwrap().clone()
    }

    fn replace(&self, text: &str) -> Result<Option<String>, String> {
        let old = std::mem::replace(&mut *self.text.lock().unwrap(), Ok(Some(text.to_string())));
        *self.copy.lock().unwrap() = old.ok().flatten();
        Ok(self.copy.lock().unwrap().as_ref().map(|_| "config.ramure.bak".to_string()))
    }

    fn restore(&self, had_backup: bool) -> Result<(), String> {
        let old = self.copy.lock().unwrap().take().filter(|_| had_backup);
        *self.text.lock().unwrap() = Ok(old);
        Ok(())
    }
}

/// The files of the machine, by path.
#[derive(Default)]
pub struct MemoryFiles(Mutex<HashMap<String, String>>);

impl MemoryFiles {
    pub fn of(files: &[(&str, &str)]) -> Self {
        MemoryFiles(Mutex::new(files.iter().map(|(path, text)| (path.to_string(), text.to_string())).collect()))
    }

    pub fn text(&self, path: &str) -> Option<String> {
        self.0.lock().unwrap().get(path).cloned()
    }
}

impl HostFiles for MemoryFiles {
    fn read_text(&self, path: &str) -> Result<String, String> {
        self.text(path).ok_or_else(|| "This file was not found: choose it again.".to_string())
    }

    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        self.read_text(path).map(String::into_bytes)
    }

    fn write_text(&self, path: &str, text: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(path.to_string(), text.to_string());
        Ok(())
    }

    fn is_folder(&self, path: &str) -> bool {
        self.0.lock().unwrap().keys().any(|file| file.starts_with(&format!("{path}/")))
    }

    fn texts_of(&self, folder: &str) -> Result<Vec<(String, String)>, String> {
        let files = self.0.lock().unwrap();
        Ok(files.iter().filter_map(|(path, text)| Some((path.strip_prefix(&format!("{folder}/"))?.to_string(), text.clone()))).collect())
    }

    fn find_keys(&self, found: &mut [Found]) {
        for item in found {
            item.key_here = self.text(&item.host.key_path).is_some();
        }
    }

    fn plan_keys(&self, found: &mut [Found]) {
        for item in found {
            let path = item.host.key_path.clone();
            item.key = plan_key(&path, Path::new(&path), self.text(&path).as_deref(), |other| self.text(other).is_some());
        }
    }
}
