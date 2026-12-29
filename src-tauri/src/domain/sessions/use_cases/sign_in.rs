use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;

use crate::hosts::model::key::DEFAULT_KEYS;
use crate::hosts::model::known_host::{Known, ServerKey};
use crate::hosts::model::secret::{passphrase_account, password_account};
use crate::hosts::ports::secondary::{KeyFiles, KnownHosts, SecretStore};
use crate::sessions::model::sign_in::{Auth, Login, Refused, SignedIn, SshError, Trust};
use crate::sessions::ports::primary::SignIn;
use crate::sessions::ports::secondary::{KeyAnswer, SshConnection, SshDialer, Unreached};
use crate::shared::model::user::User;

/// How long a server has to answer.
const ANSWER: Duration = Duration::from_secs(15);

pub struct SshSignIn<C> {
    pub dialer: Arc<dyn SshDialer<Connection = C>>,
    pub known_hosts: Arc<dyn KnownHosts>,
    pub keys: Arc<dyn KeyFiles>,
    pub secrets: Arc<dyn SecretStore>,
    pub user: User,
}

/// What is decided of the key of a server.
enum Verdict {
    Trusted,
    /// Accepted for this connection. `learn_failed`: it was to be remembered, and was not.
    AcceptedOnce { learn_failed: Option<String> },
    Unknown,
    Changed { line: usize },
}

fn judge(known_hosts: &dyn KnownHosts, host: &str, port: u16, trust: &Trust, key: &ServerKey) -> Verdict {
    match known_hosts.check(host, port, key) {
        Known::Trusted => Verdict::Trusted,
        Known::Changed { line } => Verdict::Changed { line },
        // The user trusts this server: it is added to known_hosts, as OpenSSH does. If the write
        // fails, the trust is good for the connection.
        Known::Unknown if trust.accept.as_ref() == Some(&key.fingerprint) => {
            match trust.remember.then(|| known_hosts.learn(host, port, key)) {
                Some(Ok(())) => Verdict::Trusted,
                Some(Err(reason)) => Verdict::AcceptedOnce { learn_failed: Some(reason) },
                None => Verdict::AcceptedOnce { learn_failed: None },
            }
        }
        Known::Unknown => Verdict::Unknown,
    }
}

/// A secret ready to use: typed just now, or kept in the keyring.
struct Offered {
    value: String,
    retained: bool,
}

/// An authentication that succeeded.
struct Authenticated {
    method: String,
    /// The typed secret that worked, and the name to keep it under if asked.
    typed: Option<(String, String)>,
}

/// What a key gave: whether the server accepted it, and what unlocked it if it is protected.
struct KeyTried {
    accepted: bool,
    passphrase: Option<Offered>,
}

/// The name of a key as it is shown, followed by what unlocked it if that was the keyring.
fn key_method(name: &str, retained: bool) -> String {
    if retained { format!("key {name}, passphrase from the keyring") } else { format!("key {name}") }
}

fn typed(secret: &Option<String>) -> Option<&str> {
    secret.as_deref().filter(|secret| !secret.is_empty())
}

impl<C: SshConnection> SshSignIn<C> {
    /// A secret to offer: the one typed, or else the one the keyring keeps under `account`.
    async fn offered(&self, typed: Option<&str>, account: &str) -> Option<Offered> {
        match typed {
            Some(given) => Some(Offered { value: given.to_string(), retained: false }),
            None => self.secrets.held(account).await.map(|value| Offered { value, retained: true }),
        }
    }

    async fn with_password(&self, connection: &mut C, user: &str, password: Offered, account: String) -> Result<Authenticated, SshError> {
        let accepted = connection.try_password(user, &password.value).await.map_err(SshError::other)?;
        match (accepted, password.retained) {
            (true, true) => Ok(Authenticated { method: "password from the keyring".into(), typed: None }),
            (true, false) => Ok(Authenticated { method: "password".into(), typed: Some((account, password.value)) }),
            (false, true) => {
                // The kept password is no longer the right one: it is forgotten, and asked for again.
                let _ = self.secrets.forget(&account).await;
                Err(SshError::NeedPassword { refused: true })
            }
            (false, false) => Err(SshError::Auth { message: "The server refused this password.".into() }),
        }
    }

    /// Offers the key `path`. The passphrase of a protected key is the one typed, or else the one
    /// the keyring keeps for this key.
    async fn with_key(&self, connection: &mut C, user: &str, path: &Path, passphrase: Option<&str>) -> Result<KeyTried, SshError> {
        match connection.try_key(user, path, None).await.map_err(SshError::other)? {
            KeyAnswer::Accepted => return Ok(KeyTried { accepted: true, passphrase: None }),
            KeyAnswer::Refused => return Ok(KeyTried { accepted: false, passphrase: None }),
            KeyAnswer::Locked => {}
        }
        let needed = |refused| SshError::NeedPassphrase { path: path.display().to_string(), refused };
        let account = passphrase_account(path);
        let Some(passphrase) = self.offered(passphrase, &account).await else { return Err(needed(None)) };
        let answer = connection.try_key(user, path, Some(&passphrase.value)).await.map_err(SshError::other)?;
        if answer != KeyAnswer::Locked {
            return Ok(KeyTried { accepted: answer == KeyAnswer::Accepted, passphrase: Some(passphrase) });
        }
        if !passphrase.retained {
            return Err(needed(Some(Refused::Typed)));
        }
        // The kept passphrase no longer unlocks the key: it is forgotten, and asked for again.
        let _ = self.secrets.forget(&account).await;
        Err(needed(Some(Refused::Retained)))
    }

    async fn with_key_file(&self, connection: &mut C, user: &str, path: &str, passphrase: Option<&str>) -> Result<Authenticated, SshError> {
        let path = self.user.expand(path);
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let KeyTried { accepted, passphrase } = self.with_key(connection, user, &path, passphrase).await?;
        if !accepted {
            return Err(SshError::Auth {
                message: format!(
                    "The server refused the key {name}. Add its public key to the server’s authorized_keys, or choose another key in the host form."
                ),
            });
        }
        Ok(Authenticated {
            method: key_method(&name, passphrase.as_ref().is_some_and(|used| used.retained)),
            typed: passphrase.filter(|used| !used.retained).map(|used| (passphrase_account(&path), used.value)),
        })
    }

    /// The SSH agent, then the default keys of `~/.ssh`.
    async fn with_any_key(&self, connection: &mut C, user: &str) -> Result<Authenticated, SshError> {
        if let Some(comment) = connection.try_agent(user).await {
            let method = if comment.is_empty() { "SSH agent".into() } else { format!("SSH agent ({comment})") };
            return Ok(Authenticated { method, typed: None });
        }
        // First encrypted key met: its passphrase is asked for if nothing else gets through.
        let mut encrypted = None;
        if let Ok(dir) = self.user.ssh_folder() {
            for name in DEFAULT_KEYS.into_iter().filter(|name| self.keys.holds(name)) {
                match self.with_key(connection, user, &dir.join(name), None).await {
                    Ok(KeyTried { accepted: true, passphrase }) => {
                        return Ok(Authenticated { method: key_method(name, passphrase.is_some()), typed: None });
                    }
                    Err(needed @ SshError::NeedPassphrase { .. }) => {
                        encrypted.get_or_insert(needed);
                    }
                    Ok(_) | Err(_) => {}
                }
            }
        }
        Err(encrypted.unwrap_or_else(|| SshError::Auth {
            message: "None of the keys of the SSH agent or of ~/.ssh was accepted. Choose a key file in the host form, or add your key to the SSH agent."
                .into(),
        }))
    }
}

#[async_trait]
impl<C: SshConnection> SignIn<C> for SshSignIn<C> {
    async fn sign_in(&self, login: Login) -> Result<SignedIn<C>, SshError> {
        let Login { host, port, user, auth, trust, remember_secret, tunnels } = login;
        let host = host.trim();
        // The password is found before connecting: without it, there is no point bothering the server.
        let account = password_account(&user, host, port);
        let password = match &auth {
            Auth::Password { password } => match self.offered(typed(password), &account).await {
                Some(password) => Some(password),
                None => return Err(SshError::NeedPassword { refused: false }),
            },
            _ => None,
        };

        // What was decided of the key of the server, for the answer.
        let seen = Arc::new(Mutex::new(None));
        let trusts = {
            let (seen, known_hosts, host) = (seen.clone(), self.known_hosts.clone(), host.to_string());
            Box::new(move |key: &ServerKey| {
                let verdict = judge(&*known_hosts, &host, port, &trust, key);
                let trusted = matches!(verdict, Verdict::Trusted | Verdict::AcceptedOnce { .. });
                if let Ok(mut seen) = seen.lock() {
                    *seen = Some((verdict, key.clone()));
                }
                trusted
            })
        };
        let dialed = self.dialer.dial(host, port, ANSWER, trusts, tunnels).await;
        let seen = seen.lock().ok().and_then(|mut seen| seen.take());
        let mut connection = match (dialed, &seen) {
            (Ok(connection), _) => connection,
            (Err(Unreached::Silent), _) => {
                return Err(SshError::other(format!("{host}:{port} is not responding (timed out after {} s).", ANSWER.as_secs())));
            }
            (Err(Unreached::Refused(_)), Some((Verdict::Unknown, ServerKey { fingerprint, algorithm, .. }))) => {
                return Err(SshError::HostKeyUnknown { fingerprint: fingerprint.clone(), algorithm: algorithm.clone() });
            }
            (Err(Unreached::Refused(_)), Some((Verdict::Changed { line }, ServerKey { fingerprint, .. }))) => {
                return Err(SshError::HostKeyChanged { fingerprint: fingerprint.clone(), line: *line });
            }
            (Err(Unreached::Refused(said)), _) => return Err(SshError::other(said)),
        };
        let (fingerprint, known_host, learn_failed) = match seen {
            Some((Verdict::Trusted, key)) => (key.fingerprint, true, None),
            Some((Verdict::AcceptedOnce { learn_failed }, key)) => (key.fingerprint, false, learn_failed),
            _ => (String::new(), false, None),
        };

        let authenticated = match (&auth, password) {
            (_, Some(password)) => self.with_password(&mut connection, &user, password, account).await,
            (Auth::KeyFile { path, passphrase }, _) => self.with_key_file(&mut connection, &user, path, typed(passphrase)).await,
            _ => self.with_any_key(&mut connection, &user).await,
        };
        let Authenticated { method, typed } = match authenticated {
            Ok(authenticated) => authenticated,
            Err(e) => {
                connection.close().await;
                return Err(e);
            }
        };
        // The secret has worked: now is when it is kept, if that was asked. A keyring that refuses
        // does not stop the connection: the interface will say so.
        let keep_failed = match typed.filter(|_| remember_secret) {
            Some((account, secret)) => self.secrets.keep(&account, &secret).await.err(),
            None => None,
        };
        Ok(SignedIn { connection, fingerprint, known_host, learn_failed, auth_method: method, keep_failed })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::hosts::{MemoryKeys, MemoryKnownHosts, MemorySecrets};
    use crate::memory::sessions::MemoryServer;

    const PASSWORD: &str = "ssh-password:ada@web:22";

    /// A user, and the server `web` that they know.
    struct World {
        server: MemoryServer,
        known_hosts: Arc<MemoryKnownHosts>,
        secrets: Arc<MemorySecrets>,
        keys: Vec<&'static str>,
        user: User,
    }

    fn world(server: MemoryServer) -> World {
        let known_hosts = Arc::new(MemoryKnownHosts::of("web", 22, server.key.clone()));
        let user = User { name: "ada".into(), home: Some("/home/ada".into()) };
        World { server, known_hosts, secrets: Arc::default(), keys: vec![], user }
    }

    fn server() -> MemoryServer {
        MemoryServer::new("SHA256:web")
    }

    /// Ada signs in to `web`.
    fn login(auth: Auth) -> Login {
        Login { host: " web ".into(), port: 22, user: "ada".into(), auth, trust: Trust::default(), remember_secret: false, tunnels: None }
    }

    fn password(typed: Option<&str>) -> Auth {
        Auth::Password { password: typed.map(String::from) }
    }

    fn key_file(passphrase: Option<&str>) -> Auth {
        Auth::KeyFile { path: "~/.ssh/work".into(), passphrase: passphrase.map(String::from) }
    }

    fn accepting(fingerprint: &str, remember: bool) -> Login {
        Login { trust: Trust { accept: Some(fingerprint.into()), remember }, ..login(password(Some("right"))) }
    }

    impl World {
        async fn sign_in(&self, login: Login) -> Result<SignedIn<MemoryServer>, SshError> {
            let ssh = SshSignIn {
                dialer: Arc::new(self.server.clone()),
                known_hosts: self.known_hosts.clone(),
                keys: Arc::new(MemoryKeys::named(&self.keys)),
                secrets: self.secrets.clone(),
                user: self.user.clone(),
            };
            ssh.sign_in(login).await
        }

        /// How the user got in, or why they did not; and what the server was asked once dialed.
        async fn tries(&self, auth: Auth) -> (Result<String, SshError>, Vec<String>) {
            let result = self.sign_in(login(auth)).await.map(|signed| signed.auth_method);
            let mut asked = self.server.asked();
            if !asked.is_empty() {
                assert_eq!(asked.remove(0), "dial web:22");
            }
            // A failure leaves no connection open, and a success one that is.
            if !asked.is_empty() {
                assert_eq!(result.is_err(), asked.last().is_some_and(|last| last == "close"), "{asked:?}");
            }
            asked.retain(|asked| asked != "close");
            (result, asked)
        }

        fn passphrase(&self, name: &str) -> String {
            passphrase_account(&self.user.ssh_folder().unwrap().join(name))
        }

        fn needs(&self, name: &str, refused: Option<Refused>) -> SshError {
            // The path as it was given: the one of the host form, or a default key.
            let path = if name == "work" { self.user.expand("~/.ssh/work") } else { self.user.ssh_folder().unwrap().join(name) };
            SshError::NeedPassphrase { path: path.display().to_string(), refused }
        }
    }

    // --- The password ---

    #[tokio::test]
    async fn a_typed_password_opens_the_account_or_is_refused() {
        let web = world(server().password("right"));
        assert_eq!(web.tries(password(Some("right"))).await, (Ok("password".into()), vec!["password right of ada".into()]));
        let refused = SshError::Auth { message: "The server refused this password.".into() };
        assert_eq!(web.tries(password(Some("wrong"))).await, (Err(refused), vec!["password wrong of ada".into()]));
        assert_eq!(web.secrets.kept(PASSWORD), None);
    }

    #[tokio::test]
    async fn without_a_password_the_server_is_not_even_called() {
        let web = world(server().password("right"));
        for auth in [password(None), password(Some(""))] {
            assert_eq!(web.tries(auth).await, (Err(SshError::NeedPassword { refused: false }), vec![]));
        }
    }

    #[tokio::test]
    async fn a_kept_password_is_used_and_forgotten_once_refused() {
        let web = world(server().password("right"));
        web.secrets.put(PASSWORD, "right");
        assert_eq!(web.tries(password(None)).await.0, Ok("password from the keyring".into()));
        // The one typed goes first, and does not touch the one kept.
        assert!(web.tries(password(Some("wrong"))).await.0.is_err());
        assert_eq!(web.secrets.kept(PASSWORD).as_deref(), Some("right"));

        web.secrets.put(PASSWORD, "old");
        assert_eq!(web.tries(password(None)).await, (Err(SshError::NeedPassword { refused: true }), vec!["password old of ada".into()]));
        assert_eq!(web.secrets.kept(PASSWORD), None);
    }

    #[tokio::test]
    async fn a_typed_secret_is_kept_only_if_asked_and_once_it_has_worked() {
        let web = world(server().password("right").file("work", Some("phrase"), true));
        let keep = |auth| Login { remember_secret: true, ..login(auth) };
        assert!(web.sign_in(keep(password(Some("wrong")))).await.is_err());
        assert!(web.sign_in(login(password(Some("right")))).await.is_ok());
        assert_eq!(web.secrets.kept(PASSWORD), None);
        assert_eq!(web.sign_in(keep(password(Some("right")))).await.ok().unwrap().keep_failed, None);
        assert_eq!(web.secrets.kept(PASSWORD).as_deref(), Some("right"));
        assert!(web.sign_in(keep(key_file(Some("phrase")))).await.is_ok());
        assert_eq!(web.secrets.kept(&web.passphrase("work")).as_deref(), Some("phrase"));

        // A keyring that refuses does not prevent the connection.
        let web = World { secrets: Arc::new(MemorySecrets::locked()), ..web };
        assert_eq!(web.sign_in(keep(password(Some("right")))).await.ok().unwrap().keep_failed.as_deref(), Some("the keyring is locked"));
    }

    // --- The key file ---

    #[tokio::test]
    async fn a_key_file_is_accepted_refused_or_unreadable() {
        let web = world(server().file("work", None, true));
        assert_eq!(web.tries(key_file(None)).await, (Ok("key work".into()), vec!["key work".into()]));
        // A passphrase typed for a key that has none is not used.
        assert_eq!(web.tries(key_file(Some("useless"))).await, (Ok("key work".into()), vec!["key work".into()]));

        let web = world(server().file("work", None, false));
        let Err(SshError::Auth { message }) = web.tries(key_file(None)).await.0 else { panic!("the key should be refused") };
        assert!(message.starts_with("The server refused the key work. Add its public key"), "{message}");

        let web = world(server());
        assert_eq!(web.tries(key_file(None)).await.0, Err(SshError::Other { message: "work: No such file".into() }));
    }

    #[tokio::test]
    async fn a_protected_key_asks_for_its_passphrase() {
        let web = world(server().file("work", Some("phrase"), true));
        for none in [None, Some("")] {
            assert_eq!(web.tries(key_file(none)).await, (Err(web.needs("work", None)), vec!["key work".into()]));
        }
        assert_eq!(web.tries(key_file(Some("wrong"))).await.0, Err(web.needs("work", Some(Refused::Typed))));
        let asked = vec!["key work".to_string(), "key work with phrase".to_string()];
        assert_eq!(web.tries(key_file(Some("phrase"))).await, (Ok("key work".into()), asked));
        // Unlocked, and still refused by the server: the passphrase is not the matter.
        let web = world(server().file("work", Some("phrase"), false));
        assert!(matches!(web.tries(key_file(Some("phrase"))).await.0, Err(SshError::Auth { .. })));
    }

    #[tokio::test]
    async fn a_kept_passphrase_is_used_and_forgotten_once_it_no_longer_unlocks() {
        let web = world(server().file("work", Some("phrase"), true));
        let account = web.passphrase("work");
        web.secrets.put(&account, "phrase");
        assert_eq!(web.tries(key_file(None)).await.0, Ok("key work, passphrase from the keyring".into()));
        // One typed wrong says nothing of the one kept.
        assert_eq!(web.tries(key_file(Some("wrong"))).await.0, Err(web.needs("work", Some(Refused::Typed))));
        assert_eq!(web.secrets.kept(&account).as_deref(), Some("phrase"));

        web.secrets.put(&account, "old");
        assert_eq!(web.tries(key_file(None)).await.0, Err(web.needs("work", Some(Refused::Retained))));
        assert_eq!(web.secrets.kept(&account), None);
    }

    // --- The agent, then the default keys ---

    #[tokio::test]
    async fn the_agent_goes_first() {
        let mut web = world(server().agent("ada@laptop").file("id_ed25519", None, true));
        web.keys = vec!["id_ed25519"];
        assert_eq!(web.tries(Auth::Auto).await, (Ok("SSH agent (ada@laptop)".into()), vec!["agent".into()]));
        assert_eq!(world(server().agent("")).tries(Auth::Auto).await.0, Ok("SSH agent".into()));
    }

    #[tokio::test]
    async fn the_default_keys_are_tried_in_the_order_of_openssh() {
        let mut web = world(server().file("id_rsa", None, true).file("id_ed25519", None, false).file("id_ecdsa", None, true));
        // The key "work" is not one of them.
        web.keys = vec!["id_rsa", "work", "id_ed25519"];
        let asked = ["agent", "key id_ed25519", "key id_rsa"].map(String::from).to_vec();
        assert_eq!(web.tries(Auth::Auto).await, (Ok("key id_rsa".into()), asked));
        web.keys.push("id_ecdsa");
        let asked = ["agent", "key id_ed25519", "key id_ecdsa"].map(String::from).to_vec();
        assert_eq!(web.tries(Auth::Auto).await, (Ok("key id_ecdsa".into()), asked));
    }

    #[tokio::test]
    async fn a_protected_default_key_is_asked_about_only_if_no_other_gets_through() {
        let protected = server().file("id_ed25519", Some("phrase"), true).file("id_ecdsa", Some("other"), true);
        let mut web = world(protected.clone().file("id_rsa", None, true));
        web.keys = vec!["id_ed25519", "id_ecdsa", "id_rsa"];
        assert_eq!(web.tries(Auth::Auto).await.0, Ok("key id_rsa".into()));
        // The first one met is asked about.
        web.server = protected;
        assert_eq!(web.tries(Auth::Auto).await.0, Err(web.needs("id_ed25519", None)));
        // Its passphrase no longer unlocks it: it is forgotten, and said.
        web.secrets.put(&web.passphrase("id_ed25519"), "old");
        assert_eq!(web.tries(Auth::Auto).await.0, Err(web.needs("id_ed25519", Some(Refused::Retained))));
        assert_eq!(web.secrets.kept(&web.passphrase("id_ed25519")), None);
        web.secrets.put(&web.passphrase("id_ecdsa"), "other");
        assert_eq!(web.tries(Auth::Auto).await.0, Ok("key id_ecdsa, passphrase from the keyring".into()));
    }

    #[tokio::test]
    async fn no_key_at_all_says_what_to_do() {
        let mut web = world(server().file("id_ed25519", None, false));
        // The second key cannot be read: it does not stop the others, nor is it said.
        web.keys = vec!["id_ed25519", "id_ecdsa"];
        for home in [web.user.home.clone(), None] {
            web.user.home = home;
            let Err(SshError::Auth { message }) = web.tries(Auth::Auto).await.0 else { panic!("no key should get in") };
            assert!(message.starts_with("None of the keys of the SSH agent or of ~/.ssh was accepted."), "{message}");
        }
    }

    // --- The server ---

    #[tokio::test]
    async fn an_unknown_server_is_shown_before_anything_is_sent_to_it() {
        let web = World { known_hosts: Arc::default(), ..world(server().password("right")) };
        let unknown = || SshError::HostKeyUnknown { fingerprint: "SHA256:web".into(), algorithm: "ssh-ed25519".into() };
        assert_eq!(web.tries(password(Some("right"))).await, (Err(unknown()), vec![]));
        // Another fingerprint was accepted: this server is still unknown.
        assert_eq!(web.sign_in(accepting("SHA256:other", true)).await.err(), Some(unknown()));

        // Accepted for this connection: nothing is written, and the next one asks again.
        let signed = web.sign_in(accepting("SHA256:web", false)).await.ok().unwrap();
        assert_eq!((signed.fingerprint.as_str(), signed.known_host, signed.learn_failed), ("SHA256:web", false, None));
        assert_eq!(web.known_hosts.check("web", 22, &web.server.key), Known::Unknown);

        // Accepted for good.
        let signed = web.sign_in(accepting("SHA256:web", true)).await.ok().unwrap();
        assert_eq!((signed.known_host, signed.learn_failed), (true, None));
        web.server.asked();
        assert_eq!(web.tries(password(Some("right"))).await.0, Ok("password".into()));
    }

    #[tokio::test]
    async fn a_server_that_cannot_be_remembered_is_trusted_for_this_connection() {
        let web = World { known_hosts: Arc::new(MemoryKnownHosts::locked()), ..world(server().password("right")) };
        let signed = web.sign_in(accepting("SHA256:web", true)).await.ok().unwrap();
        assert_eq!((signed.known_host, signed.learn_failed.as_deref()), (false, Some("known_hosts: Access denied.")));
    }

    #[tokio::test]
    async fn a_server_whose_key_changed_is_blocked_even_if_it_is_accepted() {
        let web = World { server: MemoryServer::new("SHA256:new").password("right"), ..world(server()) };
        let changed = SshError::HostKeyChanged { fingerprint: "SHA256:new".into(), line: 1 };
        assert_eq!(web.sign_in(accepting("SHA256:new", true)).await.err(), Some(changed));
        assert_eq!(web.server.asked(), ["dial web:22"]);
    }

    #[tokio::test]
    async fn a_server_that_is_silent_or_drops_the_connection_is_said() {
        let silent = world(server().silent()).tries(password(Some("right"))).await;
        assert_eq!(silent.0, Err(SshError::Other { message: "web:22 is not responding (timed out after 15 s).".into() }));
        let dropped = || Err(SshError::Other { message: "Connection reset".into() });
        let web = world(server().password("right").file("work", None, true).drops("Connection reset"));
        web.secrets.put(PASSWORD, "right");
        // A secret is forgotten only when the server refuses it.
        for auth in [password(None), key_file(None)] {
            assert_eq!(web.tries(auth).await.0, dropped());
        }
        assert_eq!(web.secrets.kept(PASSWORD).as_deref(), Some("right"));
    }

    #[tokio::test]
    async fn the_connections_of_the_server_go_to_the_tunnels_of_the_session() {
        let web = world(server().agent(""));
        web.sign_in(Login { tunnels: Some("tab-1".into()), ..login(Auth::Auto) }).await.ok().unwrap();
        assert_eq!(web.server.asked(), ["dial web:22 for tab-1", "agent"]);
    }
}
