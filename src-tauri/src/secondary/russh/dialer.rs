//! The SSH connections: opening one, and offering to the server what the user has.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use ramure_domain::hosts::model::known_host::ServerKey;
use ramure_domain::sessions::model::terminal::Size;
use ramure_domain::sessions::ports::secondary::{KeyAnswer, SshConnection, SshDialer, SshTerminal, TrustServer, Unreached};
use russh::client::{self, Handle};
use russh::keys::{self, HashAlg, PrivateKeyWithHashAlg, PublicKey, PublicKeyOrCertificate};
use russh::{ChannelOpenFailure, Disconnect};

use super::terminal::Terminal;
use super::tunnels::Tunnels;

pub struct Dialer {
    /// Where the connections of the servers to a remote forward go.
    pub tunnels: Tunnels,
}

/// An SSH connection. What runs on it takes its handle.
pub struct Connection(pub Handle<ClientHandler>);

pub struct ClientHandler {
    pub trusts: TrustServer,
    /// The tunnels, and the group of the session, where the server's connections to a remote
    /// forward go. None for a connection that starts no tunnel.
    pub forwards: Option<(Tunnels, String)>,
}

/// The key of a server, as the domain knows it.
fn described(key: &PublicKey) -> ServerKey {
    let bare = PublicKey::new(key.key_data().clone(), "");
    ServerKey {
        algorithm: key.algorithm().as_str().to_string(),
        fingerprint: key.fingerprint(HashAlg::Sha256).to_string(),
        public: bare.to_openssh().unwrap_or_default(),
    }
}

impl client::Handler for ClientHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        Ok((self.trusts)(&described(&server_public_key.public_key())))
    }

    /// A connection to a port the server listens on for a remote forward.
    async fn server_channel_open_forwarded_tcpip(
        &mut self,
        channel: russh::Channel<client::Msg>,
        _connected_address: &str,
        connected_port: u32,
        _originator_address: &str,
        _originator_port: u32,
        reply: client::ChannelOpenHandle,
        _session: &mut client::Session,
    ) -> Result<(), Self::Error> {
        match &self.forwards {
            Some((tunnels, group)) => tunnels.forwarded(group, connected_port, channel, reply),
            None => reply.reject(ChannelOpenFailure::AdministrativelyProhibited).await,
        }
        Ok(())
    }
}

#[async_trait]
impl SshDialer for Dialer {
    type Connection = Connection;

    async fn dial(&self, host: &str, port: u16, within: Duration, trusts: TrustServer, tunnels: Option<String>) -> Result<Connection, Unreached> {
        let config = Arc::new(client::Config {
            keepalive_interval: Some(Duration::from_secs(30)),
            keepalive_max: 3,
            nodelay: true,
            ..Default::default()
        });
        let handler = ClientHandler { trusts, forwards: tunnels.map(|group| (self.tunnels.clone(), group)) };
        match tokio::time::timeout(within, client::connect(config, (host, port), handler)).await {
            Ok(Ok(handle)) => Ok(Connection(handle)),
            Ok(Err(e)) => Err(Unreached::Refused(e.to_string())),
            Err(_) => Err(Unreached::Silent),
        }
    }
}

#[async_trait]
impl SshConnection for Connection {
    async fn try_password(&mut self, user: &str, password: &str) -> Result<bool, String> {
        let result = self.0.authenticate_password(user, password).await.map_err(|e| e.to_string())?;
        Ok(result.success())
    }

    async fn try_key(&mut self, user: &str, path: &Path, passphrase: Option<&str>) -> Result<KeyAnswer, String> {
        let key = match keys::load_secret_key(path, passphrase) {
            Ok(key) => key,
            Err(keys::Error::KeyIsEncrypted) => return Ok(KeyAnswer::Locked),
            // Asked for a passphrase, the file is a protected key: it is this passphrase that is wrong.
            Err(_) if passphrase.is_some() => return Ok(KeyAnswer::Locked),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let hash = self.0.best_supported_rsa_hash().await.map_err(|e| e.to_string())?.flatten();
        let key = PrivateKeyWithHashAlg::new(Arc::new(key), hash);
        let result = self.0.authenticate_publickey(user, key).await.map_err(|e| e.to_string())?;
        Ok(if result.success() { KeyAnswer::Accepted } else { KeyAnswer::Refused })
    }

    async fn try_agent(&mut self, user: &str) -> Option<String> {
        use russh::keys::agent::client::AgentClient;

        #[cfg(windows)]
        let agent = AgentClient::connect_named_pipe(r"\\.\pipe\openssh-ssh-agent").await;
        #[cfg(unix)]
        let agent = AgentClient::connect_env().await;

        let mut agent = agent.ok()?;
        let identities = agent.request_identities().await.ok()?;
        let rsa_hash = self.0.best_supported_rsa_hash().await.ok()?.flatten();

        for identity in identities {
            let key = identity.public_key().into_owned();
            let hash = if key.algorithm().is_rsa() { rsa_hash } else { None };
            if let Ok(result) = self.0.authenticate_publickey_with(user, key, hash, &mut agent).await {
                if result.success() {
                    return Some(identity.comment().to_string());
                }
            }
        }
        None
    }

    async fn open_terminal(&self, size: Size) -> Result<Box<dyn SshTerminal>, String> {
        Ok(Box::new(Terminal::open(&self.0, size).await.map_err(|e| e.to_string())?))
    }

    async fn close(&self) {
        let _ = self.0.disconnect(Disconnect::ByApplication, "", "en").await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secondary::openssh::OpenSsh;
    use ramure_domain::hosts::model::known_host::Known;
    use ramure_domain::hosts::ports::secondary::{KeyFiles, KnownHosts};
    use ramure_domain::shared::model::user::User;
    use russh::keys::{Algorithm, PrivateKey};
    use russh::server;
    use tokio::net::TcpListener;

    /// An SSH server in the test: the password is "right", and one key is accepted.
    #[derive(Clone)]
    struct TestServer {
        accepted: Option<PublicKey>,
    }

    impl server::Handler for TestServer {
        type Error = russh::Error;

        async fn auth_password(&mut self, user: &str, password: &str) -> Result<server::Auth, Self::Error> {
            Ok(if (user, password) == ("ada", "right") { server::Auth::Accept } else { server::Auth::reject() })
        }

        async fn auth_publickey(&mut self, _user: &str, key: server::VerifiedPublicKey<'_>) -> Result<server::Auth, Self::Error> {
            let accepted = self.accepted.as_ref().is_some_and(|accepted| accepted.key_data() == key.public_key.key_data());
            Ok(if accepted { server::Auth::Accept } else { server::Auth::reject() })
        }
    }

    /// Starts a server that takes every connection. Its port, and its key as the domain knows it.
    async fn serve(accepted: Option<PublicKey>) -> (u16, ServerKey) {
        let key = PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519).unwrap();
        let shown = described(key.public_key());
        let config = Arc::new(server::Config {
            keys: vec![key],
            auth_rejection_time: Duration::ZERO,
            ..Default::default()
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                if let Ok(session) = server::run_stream(config.clone(), socket, TestServer { accepted: accepted.clone() }).await {
                    tokio::spawn(session);
                }
            }
        });
        (port, shown)
    }

    async fn dial(port: u16, within: Duration, trusts: impl Fn(&ServerKey) -> bool + Send + Sync + 'static) -> Result<Connection, Unreached> {
        let dialer = Dialer { tunnels: Tunnels::new(|_| {}) };
        dialer.dial("127.0.0.1", port, within, Box::new(trusts), None).await
    }

    const LONG: Duration = Duration::from_secs(10);

    fn scratch(tag: &str) -> OpenSsh {
        let home = std::env::temp_dir().join(format!("ramure-{tag}-{}", uuid::Uuid::new_v4()));
        OpenSsh(User { name: "ada".into(), home: Some(home) })
    }

    #[tokio::test]
    async fn the_key_of_the_server_is_judged_before_the_connection_opens() {
        let (port, key) = serve(None).await;
        assert!(key.fingerprint.starts_with("SHA256:") && key.public.starts_with("ssh-ed25519 AAAA"), "{key:?}");
        let shown = key.clone();
        let connection = dial(port, LONG, move |seen| *seen == shown).await.ok().unwrap();
        connection.close().await;
        assert!(matches!(dial(port, LONG, |_| false).await, Err(Unreached::Refused(_))));

        // What known_hosts keeps of it is found again at the next connection.
        let files = scratch("dialer-known");
        assert_eq!(files.check("127.0.0.1", port, &key), Known::Unknown);
        files.learn("127.0.0.1", port, &key).unwrap();
        let home = files.0.home.clone().unwrap();
        assert!(dial(port, LONG, move |seen| files.check("127.0.0.1", port, seen) == Known::Trusted).await.is_ok());
        std::fs::remove_dir_all(home).unwrap();
    }

    #[tokio::test]
    async fn a_password_is_accepted_or_refused() {
        let (port, _) = serve(None).await;
        let mut connection = dial(port, LONG, |_| true).await.ok().unwrap();
        assert_eq!(connection.try_password("ada", "wrong").await, Ok(false));
        assert_eq!(connection.try_password("ada", "right").await, Ok(true));
    }

    #[tokio::test]
    async fn a_key_file_is_accepted_refused_locked_or_unreadable() {
        let files = scratch("dialer-keys");
        for (name, passphrase) in [("open", ""), ("protected", "phrase")] {
            files.generate(name, passphrase, "").unwrap();
        }
        let folder = files.0.ssh_folder().unwrap();
        let public = PublicKey::read_openssh_file(folder.join("protected.pub")).unwrap();
        let (port, _) = serve(Some(public)).await;
        let mut connection = dial(port, LONG, |_| true).await.ok().unwrap();
        let protected = folder.join("protected");
        assert_eq!(connection.try_key("ada", &folder.join("open"), None).await, Ok(KeyAnswer::Refused));
        assert_eq!(connection.try_key("ada", &protected, None).await, Ok(KeyAnswer::Locked));
        assert_eq!(connection.try_key("ada", &protected, Some("wrong")).await, Ok(KeyAnswer::Locked));
        let missing = folder.join("missing");
        assert!(connection.try_key("ada", &missing, None).await.unwrap_err().starts_with(&missing.display().to_string()));
        assert_eq!(connection.try_key("ada", &protected, Some("phrase")).await, Ok(KeyAnswer::Accepted));
        std::fs::remove_dir_all(files.0.home.unwrap()).unwrap();
    }

    #[tokio::test]
    async fn a_server_that_does_not_answer_is_silent() {
        // The port is open, and nobody says a word.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        assert_eq!(dial(port, Duration::from_millis(200), |_| true).await.err(), Some(Unreached::Silent));
        drop(listener);
        assert!(matches!(dial(port, LONG, |_| true).await, Err(Unreached::Refused(_))));
    }
}
