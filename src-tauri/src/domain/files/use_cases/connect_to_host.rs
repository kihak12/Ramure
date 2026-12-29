use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;

use super::Places;
use crate::files::model::connection::{ConnectError, FtpParams, FtpTested, SftpOpened, SftpParams};
use crate::files::model::error::FsError;
use crate::files::model::place::Place;
use crate::files::ports::primary::ConnectToHost;
use crate::files::ports::secondary::{FileSystem, FtpDialer, FtpTarget, SftpStarter, TrustCertificate};
use crate::hosts::model::secret::ftp_password_account;
use crate::hosts::ports::secondary::{SecretStore, TrustedCertificates};
use crate::sessions::model::sign_in::{Login, SignedIn, SshError, Trust};
use crate::sessions::ports::primary::SignIn;
use crate::shared::ports::secondary::Clock;

/// The time between two looks at a connection that nobody uses.
const WATCH: Duration = Duration::from_secs(2);

/// `C`: what an SSH connection is.
pub struct Connect<C> {
    pub places: Arc<Places>,
    pub ssh: Arc<dyn SignIn<C>>,
    pub sftp: Arc<dyn SftpStarter<C>>,
    pub ftp: Arc<dyn FtpDialer>,
    pub secrets: Arc<dyn SecretStore>,
    pub certificates: Arc<dyn TrustedCertificates>,
    pub clock: Arc<dyn Clock>,
}

/// The folder a pane opens on: the home folder, or the root of a server that does not say it.
async fn start_folder(remote: &dyn FileSystem) -> String {
    remote.home().await.unwrap_or_else(|_| "/".to_string())
}

fn ftp_method(params: &FtpParams) -> String {
    if params.anonymous { "anonymous".into() } else { "password".into() }
}

/// What signing in to an FTP host gives: the connection, and what could not be kept.
struct FtpSignedIn {
    ftp: Arc<dyn FileSystem>,
    learn_failed: Option<String>,
    keep_failed: Option<String>,
}

impl<C> Connect<C> {
    /// The milliseconds since `started`; none if the clock was set back.
    fn since(&self, started: i64) -> f64 {
        (self.clock.now() - started).max(0) as f64
    }

    /// Signs in to an FTP host: the password typed, or kept in the keyring, and the certificate of
    /// the server trusted for this time or for good. A kept password the server refuses is
    /// forgotten.
    async fn ftp_sign_in(&self, params: &FtpParams, keep: bool) -> Result<FtpSignedIn, ConnectError> {
        let tls = params.security.tls();
        let host = params.host.trim().to_string();
        let user = if params.anonymous { "anonymous".to_string() } else { params.user.trim().to_string() };
        let account = ftp_password_account(&user, &host, params.port, tls);
        let remembered = if tls { self.certificates.trusted(&host, params.port) } else { None };
        let trusts = || -> TrustCertificate {
            let trusted = [params.accept_certificate.clone(), remembered.clone()];
            Box::new(move |fingerprint| trusted.iter().flatten().any(|trusted| trusted == fingerprint))
        };
        // The panel says that a certificate trusted for good has changed.
        let changed = |e| match e {
            ConnectError::Certificate(mut unverified) => {
                unverified.previous = remembered.clone();
                ConnectError::Certificate(unverified)
            }
            e => e,
        };
        let target = |password: String| FtpTarget { host: host.clone(), port: params.port, security: params.security, user: user.clone(), password };
        let (password, typed) = match (params.anonymous, params.password.clone()) {
            // The address the custom gives to anonymous servers.
            (true, _) => ("anonymous@".to_string(), false),
            (false, Some(typed)) => (typed, true),
            (false, None) => match self.secrets.held(&account).await {
                Some(kept) => (kept, false),
                None => {
                    // The certificate is asked about before the password: the user trusts the server
                    // before typing anything for it.
                    self.ftp.check_certificate(&target(String::new()), trusts()).await.map_err(changed)?;
                    return Err(ConnectError::NeedPassword { refused: false });
                }
            },
        };
        let ftp = match self.ftp.dial(target(password.clone()), trusts()).await {
            Ok(ftp) => ftp,
            // The kept password no longer opens the account: it goes, and the pane asks for one.
            Err(ConnectError::Auth { .. }) if !typed && !params.anonymous => {
                let _ = self.secrets.forget(&account).await;
                return Err(ConnectError::NeedPassword { refused: true });
            }
            Err(e) => return Err(changed(e)),
        };
        let mut learn_failed = None;
        if params.remember_certificate
            && let Some(print) = params.accept_certificate.as_deref()
        {
            learn_failed = self.certificates.trust(&host, params.port, print).err();
        }
        let mut keep_failed = None;
        if keep && params.remember_secret && typed {
            keep_failed = self.secrets.keep(&account, &password).await.err();
        }
        Ok(FtpSignedIn { ftp, learn_failed, keep_failed })
    }
}

#[async_trait]
impl<C: Send + 'static> ConnectToHost for Connect<C> {
    async fn sftp(&self, params: SftpParams) -> Result<SftpOpened, SshError> {
        let started = self.clock.now();
        let login = Login {
            host: params.host,
            port: params.port,
            user: params.user,
            auth: params.auth,
            trust: Trust { accept: params.accept_fingerprint, remember: params.remember_host },
            remember_secret: params.remember_secret,
            tunnels: None,
        };
        let SignedIn { connection, known_host, learn_failed, auth_method, keep_failed, .. } = self.ssh.sign_in(login).await?;
        let remote = self.sftp.start(connection).await.map_err(SshError::other)?;
        let home = start_folder(&*remote).await;
        let id = self.places.add(remote).map_err(SshError::other)?;
        Ok(SftpOpened { id, home, known_host, learn_failed, auth_method, connect_ms: self.since(started), keep_failed })
    }

    async fn ftp(&self, params: FtpParams) -> Result<SftpOpened, ConnectError> {
        let started = self.clock.now();
        let FtpSignedIn { ftp, learn_failed, keep_failed } = self.ftp_sign_in(&params, true).await?;
        let home = start_folder(&*ftp).await;
        let id = self.places.add(ftp).map_err(ConnectError::other)?;
        Ok(SftpOpened { id, home, known_host: true, learn_failed, auth_method: ftp_method(&params), connect_ms: self.since(started), keep_failed })
    }

    async fn test_ftp(&self, params: FtpParams, folder: Option<String>) -> Result<FtpTested, ConnectError> {
        let started = self.clock.now();
        let FtpSignedIn { ftp, learn_failed, .. } = self.ftp_sign_in(&params, false).await?;
        let connect_ms = self.since(started);
        let folder = match folder.map(|f| f.trim().to_string()).filter(|f| !f.is_empty()) {
            Some(folder) => folder,
            None => start_folder(&*ftp).await,
        };
        let list_failed = match ftp.list(&folder).await {
            Ok(_) => None,
            Err(FsError::Other { message }) => Some(message),
            Err(_) => Some("The server closed the connection.".into()),
        };
        ftp.close().await;
        Ok(FtpTested { auth_method: ftp_method(&params), connect_ms, learn_failed, list_failed })
    }

    async fn until_lost(&self, id: u32) -> bool {
        let Ok(remote) = self.places.at(Place::Remote { id }) else { return false };
        // Watching a connection does not keep it open.
        let watched = Arc::downgrade(&remote);
        drop(remote);
        loop {
            tokio::time::sleep(WATCH).await;
            let Some(remote) = watched.upgrade() else { return false };
            if remote.is_lost() {
                let _ = self.places.remove(id);
                return true;
            }
        }
    }

    async fn close(&self, id: u32) -> Result<(), String> {
        if let Some(remote) = self.places.remove(id)? {
            remote.close().await;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::model::connection::Security;
    use crate::memory::files::{MemoryFs, MemoryFtp, MemorySftp};
    use crate::memory::hosts::{MemoryCertificates, MemoryKeys, MemoryKnownHosts, MemorySecrets};
    use crate::memory::sessions::MemoryServer;
    use crate::memory::shared::Counter;
    use crate::sessions::model::sign_in::Auth;
    use crate::sessions::use_cases::sign_in::SshSignIn;
    use crate::shared::model::user::User;

    /// Ada's servers: `web`, over SSH, that she knows, and an FTP server.
    struct World {
        web: MemoryServer,
        sftp: MemorySftp,
        ftp: MemoryFtp,
        known_hosts: Arc<MemoryKnownHosts>,
        certificates: Arc<dyn TrustedCertificates>,
        secrets: Arc<MemorySecrets>,
    }

    fn world() -> World {
        let web = MemoryServer::new("SHA256:web").password("right");
        World {
            known_hosts: Arc::new(MemoryKnownHosts::of("web", 22, web.key.clone())),
            web,
            sftp: MemorySftp(Some(MemoryFs::server())),
            ftp: MemoryFtp::new("ada", "right"),
            certificates: Arc::new(MemoryCertificates::default()),
            secrets: Arc::default(),
        }
    }

    impl World {
        fn connect(&self) -> Connect<MemoryServer> {
            Connect {
                places: Arc::new(Places::of(Arc::new(MemoryFs::machine()))),
                ssh: Arc::new(SshSignIn {
                    dialer: Arc::new(self.web.clone()),
                    known_hosts: self.known_hosts.clone(),
                    keys: Arc::new(MemoryKeys::default()),
                    secrets: self.secrets.clone(),
                    user: User::default(),
                }),
                sftp: Arc::new(self.sftp.clone()),
                ftp: Arc::new(self.ftp.clone()),
                secrets: self.secrets.clone(),
                certificates: self.certificates.clone(),
                clock: Arc::new(Counter::default()),
            }
        }
    }

    // --- SFTP ---

    fn sftp(password: &str) -> SftpParams {
        SftpParams {
            host: "web".into(),
            port: 22,
            user: "ada".into(),
            auth: Auth::Password { password: Some(password.into()) },
            accept_fingerprint: None,
            remember_host: false,
            remember_secret: false,
        }
    }

    #[tokio::test]
    async fn an_sftp_connection_is_a_place_until_it_is_closed() {
        let world = world();
        let connect = world.connect();
        let opened = connect.sftp(sftp("right")).await.unwrap();
        let expected = SftpOpened {
            id: 1,
            home: "/home/ada".into(),
            known_host: true,
            learn_failed: None,
            auth_method: "password".into(),
            // The clock counts its calls.
            connect_ms: 1.0,
            keep_failed: None,
        };
        assert_eq!(opened, expected);
        // No tunnel goes through it.
        assert_eq!(world.web.asked(), ["dial web:22", "password right of ada"]);
        assert!(connect.places.at(Place::Remote { id: 1 }).is_ok());
        assert_eq!(connect.sftp(sftp("right")).await.unwrap().id, 2);

        connect.close(1).await.unwrap();
        assert_eq!(connect.places.at(Place::Remote { id: 1 }).err(), Some(FsError::Lost));
        assert!(world.sftp.0.unwrap().is_lost());
        // Closed twice, or never opened: nothing to say.
        connect.close(1).await.unwrap();
    }

    #[tokio::test]
    async fn what_the_user_answered_goes_with_the_sign_in() {
        let world = World { known_hosts: Arc::default(), ..world() };
        let connect = world.connect();
        assert!(matches!(connect.sftp(sftp("right")).await, Err(SshError::HostKeyUnknown { .. })));
        let accepted = |remember_host| SftpParams { accept_fingerprint: Some("SHA256:web".into()), remember_host, remember_secret: true, ..sftp("right") };
        assert!(!connect.sftp(accepted(false)).await.unwrap().known_host);
        assert!(connect.sftp(accepted(true)).await.unwrap().known_host);
        assert_eq!(world.secrets.kept("ssh-password:ada@web:22").as_deref(), Some("right"));
        assert!(connect.sftp(sftp("right")).await.unwrap().known_host);
    }

    #[tokio::test]
    async fn a_server_without_sftp_is_no_place() {
        let world = World { sftp: MemorySftp(None), ..world() };
        let connect = world.connect();
        assert_eq!(connect.sftp(sftp("right")).await, Err(SshError::Other { message: "The server did not start SFTP.".into() }));
        assert_eq!(world.web.asked().last().unwrap(), "close");
        assert!(connect.places.at(Place::Remote { id: 1 }).is_err());
    }

    #[tokio::test]
    async fn a_pane_opens_on_the_root_of_a_server_that_does_not_say_its_home() {
        let world = World { sftp: MemorySftp(Some(MemoryFs::server().deny("/home/ada"))), ..world() };
        assert_eq!(world.connect().sftp(sftp("right")).await.unwrap().home, "/");
    }

    #[tokio::test(start_paused = true)]
    async fn a_connection_that_drops_while_nobody_uses_it_is_said() {
        let world = world();
        let connect = world.connect();
        let id = connect.sftp(sftp("right")).await.unwrap().id;
        // It holds for an hour.
        assert!(tokio::time::timeout(Duration::from_secs(3600), connect.until_lost(id)).await.is_err());
        world.sftp.0.unwrap().cut();
        assert!(tokio::time::timeout(WATCH * 2, connect.until_lost(id)).await.unwrap());
        assert!(connect.places.at(Place::Remote { id }).is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn a_connection_that_the_user_closes_is_not_said() {
        let connect = world().connect();
        let id = connect.sftp(sftp("right")).await.unwrap().id;
        let (said, closed) = tokio::join!(connect.until_lost(id), async {
            tokio::time::sleep(WATCH / 2).await;
            connect.close(id).await
        });
        assert_eq!((said, closed), (false, Ok(())));
        assert!(!connect.until_lost(id).await);
    }

    // --- FTP ---

    fn account() -> String {
        ftp_password_account("ada", "ftp.web", 21, true)
    }

    fn ftp(password: Option<&str>) -> FtpParams {
        FtpParams {
            host: " ftp.web ".into(),
            port: 21,
            security: Security::Explicit,
            user: " ada ".into(),
            anonymous: false,
            password: password.map(String::from),
            accept_certificate: None,
            remember_certificate: false,
            remember_secret: false,
        }
    }

    fn accepting(fingerprint: &str, remember_certificate: bool) -> FtpParams {
        FtpParams { accept_certificate: Some(fingerprint.into()), remember_certificate, ..ftp(Some("right")) }
    }

    /// The certificate asked about, and the one that was trusted for good before.
    fn asked_about(result: Result<SftpOpened, ConnectError>) -> (String, Option<String>) {
        let Err(ConnectError::Certificate(unverified)) = result else { panic!("the certificate should be asked about") };
        (unverified.fingerprint, unverified.previous)
    }

    #[tokio::test]
    async fn a_typed_ftp_password_opens_a_place_or_is_refused() {
        let world = world();
        let connect = world.connect();
        let opened = connect.ftp(ftp(Some("right"))).await.unwrap();
        assert_eq!((opened.id, opened.home.as_str(), opened.auth_method.as_str(), opened.known_host), (1, "/home/ada", "password", true));
        assert_eq!(world.ftp.asked(), ["reach ftp.web:21", "sign in ada with right"]);
        assert!(connect.places.at(Place::Remote { id: 1 }).is_ok());
        world.secrets.put(&account(), "right");
        let refused = ConnectError::Auth { message: "The server refused the user or the password.".into() };
        assert_eq!(connect.ftp(ftp(Some("wrong"))).await, Err(refused));
        // One typed wrong says nothing of the one kept.
        assert_eq!(world.secrets.kept(&account()).as_deref(), Some("right"));
    }

    #[tokio::test]
    async fn an_ftp_password_is_kept_only_if_asked_and_once_it_has_worked() {
        let world = world();
        let connect = world.connect();
        let keep = |password| FtpParams { remember_secret: true, ..ftp(Some(password)) };
        assert!(connect.ftp(keep("wrong")).await.is_err());
        assert!(connect.ftp(ftp(Some("right"))).await.is_ok());
        assert_eq!(world.secrets.kept(&account()), None);
        assert_eq!(connect.ftp(keep("right")).await.unwrap().keep_failed, None);
        assert_eq!(world.secrets.kept(&account()).as_deref(), Some("right"));

        let locked = World { secrets: Arc::new(MemorySecrets::locked()), ..world };
        assert_eq!(locked.connect().ftp(keep("right")).await.unwrap().keep_failed.as_deref(), Some("the keyring is locked"));
    }

    #[tokio::test]
    async fn a_kept_ftp_password_is_used_and_forgotten_once_refused() {
        let world = world();
        world.secrets.put(&account(), "right");
        assert!(world.connect().ftp(ftp(None)).await.is_ok());
        world.secrets.put(&account(), "old");
        // Nothing answers: that says nothing of the password.
        let down = World { ftp: world.ftp.clone().down("ftp.web:21 did not answer."), secrets: world.secrets.clone(), ..self::world() };
        assert_eq!(down.connect().ftp(ftp(None)).await, Err(ConnectError::other("ftp.web:21 did not answer.")));
        assert_eq!(world.secrets.kept(&account()).as_deref(), Some("old"));
        assert_eq!(world.connect().ftp(ftp(None)).await, Err(ConnectError::NeedPassword { refused: true }));
        assert_eq!(world.secrets.kept(&account()), None);
    }

    #[tokio::test]
    async fn the_certificate_is_asked_about_before_the_password() {
        let world = World { ftp: MemoryFtp::new("ada", "right").certificate("AB:12"), ..world() };
        let connect = world.connect();
        assert_eq!(asked_about(connect.ftp(ftp(None)).await), ("AB:12".into(), None));
        let accepted = FtpParams { password: None, ..accepting("AB:12", false) };
        assert_eq!(connect.ftp(accepted).await, Err(ConnectError::NeedPassword { refused: false }));
        // Neither the user nor a password went.
        assert_eq!(world.ftp.asked(), ["reach ftp.web:21", "reach ftp.web:21"]);
    }

    #[tokio::test]
    async fn a_certificate_is_trusted_for_this_time_or_for_good() {
        let mut world = World { ftp: MemoryFtp::new("ada", "right").certificate("AB:12"), ..world() };
        let again = || ftp(Some("right"));
        assert_eq!(asked_about(world.connect().ftp(accepting("CD:34", true)).await), ("AB:12".into(), None));
        assert!(world.connect().ftp(accepting("AB:12", false)).await.is_ok());
        assert_eq!(asked_about(world.connect().ftp(again()).await), ("AB:12".into(), None));
        assert_eq!(world.connect().ftp(accepting("AB:12", true)).await.unwrap().learn_failed, None);
        assert!(world.connect().ftp(again()).await.is_ok());

        // It changed: the one trusted before is said, and stays until the new one is.
        world.ftp = MemoryFtp::new("ada", "right").certificate("EF:56");
        assert_eq!(asked_about(world.connect().ftp(again()).await), ("EF:56".into(), Some("AB:12".into())));
        assert_eq!(asked_about(world.connect().ftp(ftp(None)).await), ("EF:56".into(), Some("AB:12".into())));
        assert_eq!(world.certificates.trusted("ftp.web", 21).as_deref(), Some("AB:12"));
        assert!(world.connect().ftp(accepting("EF:56", true)).await.is_ok());
        assert_eq!(world.certificates.trusted("ftp.web", 21).as_deref(), Some("EF:56"));
        // Plain FTP has none.
        let plain = FtpParams { security: Security::None, ..again() };
        world.ftp = MemoryFtp::new("ada", "right").certificate("00:00");
        assert!(world.connect().ftp(plain).await.is_ok());
    }

    #[tokio::test]
    async fn a_certificate_that_cannot_be_kept_is_trusted_for_this_time() {
        struct ReadOnly;
        impl TrustedCertificates for ReadOnly {
            fn trusted(&self, _: &str, _: u16) -> Option<String> {
                None
            }
            fn trust(&self, _: &str, _: u16, _: &str) -> Result<(), String> {
                Err("the host book cannot be written".into())
            }
            fn forget(&self, _: &str, _: u16) -> Result<(), String> {
                Ok(())
            }
        }
        let world = World { ftp: MemoryFtp::new("ada", "right").certificate("AB:12"), certificates: Arc::new(ReadOnly), ..world() };
        let opened = world.connect().ftp(accepting("AB:12", true)).await.unwrap();
        assert_eq!(opened.learn_failed.as_deref(), Some("the host book cannot be written"));
    }

    #[tokio::test]
    async fn an_anonymous_user_has_no_password_to_keep() {
        let world = World { ftp: MemoryFtp::new("anonymous", "anonymous@"), ..world() };
        let account = ftp_password_account("anonymous", "ftp.web", 21, true);
        world.secrets.put(&account, "untouched");
        let anonymous = || FtpParams { anonymous: true, remember_secret: true, ..ftp(Some("typed")) };
        assert_eq!(world.connect().ftp(anonymous()).await.unwrap().auth_method, "anonymous");
        assert_eq!(world.ftp.asked(), ["reach ftp.web:21", "sign in anonymous with anonymous@"]);
        // Refused, there is no password to ask for.
        let closed = World { ftp: MemoryFtp::new("ada", "right"), ..world };
        assert!(matches!(closed.connect().ftp(anonymous()).await, Err(ConnectError::Auth { .. })));
        assert_eq!(closed.secrets.kept(&account).as_deref(), Some("untouched"));
    }

    #[tokio::test]
    async fn a_test_signs_in_lists_a_folder_and_leaves_nothing() {
        let world = || {
            let mut ftp = MemoryFtp::new("ada", "right");
            ftp.files = MemoryFs::server().folder("/www").deny("/private");
            World { ftp, ..world() }
        };
        let list = async |folder: Option<&str>| {
            let world = world();
            let connect = world.connect();
            let params = FtpParams { remember_secret: true, ..ftp(Some("right")) };
            let tested = connect.test_ftp(params, folder.map(String::from)).await.unwrap();
            assert_eq!((tested.auth_method.as_str(), tested.connect_ms), ("password", 1.0));
            assert!(world.ftp.files.is_lost(), "the connection is closed");
            assert_eq!(world.secrets.kept(&account()), None);
            assert!(connect.places.at(Place::Remote { id: 1 }).is_err());
            tested.list_failed
        };
        // The home folder, unless another is given.
        for folder in [None, Some("  "), Some(" /www ")] {
            assert_eq!(list(folder).await, None);
        }
        assert_eq!(list(Some("/private")).await.as_deref(), Some("Access denied to /private."));
        assert!(world().connect().test_ftp(ftp(Some("wrong")), None).await.is_err());

        let cut = world();
        cut.ftp.files.cut();
        let tested = cut.connect().test_ftp(ftp(Some("right")), None).await.unwrap();
        assert_eq!(tested.list_failed.as_deref(), Some("The server closed the connection."));
    }
}
