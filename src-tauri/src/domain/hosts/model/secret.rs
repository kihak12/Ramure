//! The names under which the system keyring keeps the secrets of the hosts.
//!
//! Two kinds of secrets, each kept under what it belongs to:
//! - the password of an account on a server, under `user@server:port`, apart for SSH, FTPS and
//!   plain FTP;
//! - the passphrase of a key, under the path of its file.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::host::{Host, port_of};
use crate::shared::model::user::User;

/// A secret, named by what it belongs to.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Secret {
    Password { user: String, host: String, port: u16 },
    /// `tls`: FTPS; false for plain FTP.
    FtpPassword { user: String, host: String, port: u16, tls: bool },
    Passphrase { path: String },
}

impl Secret {
    /// The name it is kept under. `user` is the one of this machine: the path of a key may start
    /// from their home folder.
    pub fn account(&self, user: &User) -> String {
        match self {
            Secret::Password { user, host, port } => password_account(user, host, *port),
            Secret::FtpPassword { user, host, port, tls } => ftp_password_account(user, host, *port, *tls),
            Secret::Passphrase { path } => passphrase_account(&user.expand(path)),
        }
    }
}

/// The name of the password of `user` on `host:port`. It follows the account, not the entry of the
/// host book: changing the address of a host does not send its old password to another server.
pub fn password_account(user: &str, host: &str, port: u16) -> String {
    format!("ssh-password:{user}@{host}:{port}")
}

/// The name of the password of `user` on the FTP server `host:port`. A password kept for FTPS is
/// never sent in clear: plain FTP keeps its own (guidelines, 9.15, "Secrets").
pub fn ftp_password_account(user: &str, host: &str, port: u16, tls: bool) -> String {
    format!("{}-password:{user}@{host}:{port}", if tls { "ftps" } else { "ftp" })
}

/// The name of the passphrase of the key `path`: it is good for every host that uses the key.
/// The path is brought to a single spelling: `~/.ssh/id` expanded and the same path built piece by
/// piece name the same key, even on Windows, where separators and case vary.
pub fn passphrase_account(path: &Path) -> String {
    let normal: std::path::PathBuf = path.components().collect();
    let shown = normal.display().to_string();
    format!("ssh-passphrase:{}", if cfg!(windows) { shown.to_lowercase() } else { shown })
}

/// The name of the password of a host: that of its account on its server, as a connection forms
/// it. `user` is the one of this machine, whose name a host that gives none takes.
pub fn account_of(host: &Host, user: &User) -> String {
    if host.protocol == "ftp" {
        return ftp_password_account(&host.user, &host.hostname, port_of(host), host.encryption != "none");
    }
    let name = if host.user.is_empty() { &user.name } else { &host.user };
    password_account(name, &host.hostname, if host.port == 0 { 22 } else { host.port })
}

/// True if no host of `hosts` connects to the account `account` any more.
pub fn orphaned(hosts: &[Host], account: &str, user: &User) -> bool {
    !hosts.iter().any(|host| account_of(host, user) == account)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ada() -> User {
        User { name: "ada".into(), home: Some("/home/ada".into()) }
    }

    #[test]
    fn a_password_belongs_to_an_account_on_a_server() {
        assert_eq!(password_account("deploy", "server.example", 22), "ssh-password:deploy@server.example:22");
        assert_eq!(ftp_password_account("u123", "ftp.example", 21, true), "ftps-password:u123@ftp.example:21");
        assert_eq!(ftp_password_account("u123", "ftp.example", 21, false), "ftp-password:u123@ftp.example:21");
        // The same user on another port is another account.
        assert_ne!(password_account("deploy", "server.example", 22), password_account("deploy", "server.example", 2222));
    }

    #[test]
    fn a_passphrase_belongs_to_a_key_file() {
        // On Windows the path takes the separators of the system, and lower case.
        let expected = if cfg!(windows) { r"ssh-passphrase:\home\ada\.ssh\id_ed25519" } else { "ssh-passphrase:/home/ada/.ssh/id_ed25519" };
        for path in ["/home/ada/.ssh/id_ed25519", "~/.ssh/id_ed25519"] {
            assert_eq!(Secret::Passphrase { path: path.into() }.account(&ada()), expected);
        }
    }

    #[cfg(unix)]
    #[test]
    fn two_writings_of_a_path_name_the_same_key() {
        let plain = passphrase_account(Path::new("/home/camille/.ssh/id_ed25519"));
        assert_eq!(passphrase_account(Path::new("/home/camille/.ssh//id_ed25519")), plain);
        assert_eq!(passphrase_account(Path::new("/home/camille/./.ssh/id_ed25519")), plain);
    }

    #[test]
    fn a_password_is_orphaned_when_no_host_uses_its_account() {
        let mut one = Host { alias: "web".into(), hostname: "server.example".into(), user: "deploy".into(), port: 22, ..Host::default() };
        let mut twin = Host { alias: "web (copy)".into(), ..one.clone() };
        let account = account_of(&one, &ada());
        assert_eq!(account, "ssh-password:deploy@server.example:22");
        // Another host of the same account: the password is still used.
        assert!(!orphaned(&[twin.clone()], &account, &ada()));
        // The same server under another user is another account.
        twin.user = "root".into();
        assert!(orphaned(&[twin], &account, &ada()));
        assert!(orphaned(&[], &account, &ada()));
        // Without a port, it is 22; without a user, the one of this machine.
        one.port = 0;
        assert_eq!(account_of(&one, &ada()), account);
        one.user = String::new();
        assert_eq!(account_of(&one, &ada()), "ssh-password:ada@server.example:22");
    }
}
