//! Secrets kept in the system keyring: the Credential Manager on Windows, the Secret Service
//! (GNOME Keyring, KWallet) on Linux.
//!
//! A secret is written nowhere else: not in the host book, not in a log, not in a message. Calls to
//! the keyring block (it may ask to be unlocked): they are moved off the executor. The tests do not
//! touch the keyring of the machine: theirs is `memory::MemorySecrets`.

use async_trait::async_trait;
use keyring::{Entry, Error};
use ramure_domain::hosts::ports::secondary::SecretStore;

/// The name under which the keyring stores the secrets of the application.
const SERVICE: &str = "Ramure";

/// A message with nothing secret in it: what the keyring says of its refusal.
fn told(e: Error) -> String {
    e.to_string()
}

fn available() -> bool {
    // Creating the entry is not enough: on Linux, the bus can answer with no keyring behind it.
    // So an entry that does not exist is read.
    match Entry::new(SERVICE, "ramure-probe").map(|entry| entry.get_password()) {
        Ok(Ok(_)) | Ok(Err(Error::NoEntry)) => true,
        Ok(Err(_)) | Err(_) => false,
    }
}

fn get(account: &str) -> Result<Option<String>, String> {
    match Entry::new(SERVICE, account).map_err(told)?.get_password() {
        Ok(secret) => Ok(Some(secret)),
        Err(Error::NoEntry) => Ok(None),
        Err(e) => Err(told(e)),
    }
}

fn set(account: &str, secret: &str) -> Result<(), String> {
    Entry::new(SERVICE, account).map_err(told)?.set_password(secret).map_err(told)
}

fn forget(account: &str) -> Result<(), String> {
    match Entry::new(SERVICE, account).map_err(told)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(told(e)),
    }
}

/// Moves a blocking call off the executor; `fallback` if it could not run.
async fn off_thread<T: Send + 'static>(call: impl FnOnce() -> T + Send + 'static, fallback: T) -> T {
    tauri::async_runtime::spawn_blocking(call).await.unwrap_or(fallback)
}

fn silent() -> Result<(), String> {
    Err("the keyring did not respond".into())
}

/// The keyring of the system.
pub struct SystemKeyring;

#[async_trait]
impl SecretStore for SystemKeyring {
    async fn available(&self) -> bool {
        off_thread(available, false).await
    }

    async fn held(&self, account: &str) -> Option<String> {
        let account = account.to_string();
        off_thread(move || get(&account).ok().flatten(), None).await
    }

    async fn keep(&self, account: &str, secret: &str) -> Result<(), String> {
        let (account, secret) = (account.to_string(), secret.to_string());
        off_thread(move || set(&account, &secret), silent()).await
    }

    async fn forget(&self, account: &str) -> Result<(), String> {
        let account = account.to_string();
        off_thread(move || forget(&account), silent()).await
    }

    fn forget_later(&self, account: &str) {
        let account = account.to_string();
        tauri::async_runtime::spawn_blocking(move || {
            let _ = forget(&account);
        });
    }
}
