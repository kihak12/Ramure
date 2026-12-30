use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tokio::sync::oneshot;

use crate::forge::model::address::Address;
use crate::forge::model::connection::{Connected, ForgeError, ForgeParams, Identity, Instance, checked_token, token_account};
use crate::forge::ports::primary::ConnectForge;
use crate::forge::ports::secondary::{Access, Forge, ForgeBook};
use crate::hosts::ports::secondary::{SecretStore, TrustedCertificates};

pub struct Connecting {
    forge: Arc<dyn Forge>,
    book: Arc<dyn ForgeBook>,
    secrets: Arc<dyn SecretStore>,
    certificates: Arc<dyn TrustedCertificates>,
    /// Stops the connection being tried.
    stop: Mutex<Option<oneshot::Sender<()>>>,
}

impl Connecting {
    pub fn new(forge: Arc<dyn Forge>, book: Arc<dyn ForgeBook>, secrets: Arc<dyn SecretStore>, certificates: Arc<dyn TrustedCertificates>) -> Self {
        Connecting { forge, book, secrets, certificates, stop: Mutex::default() }
    }

    /// Asks the instance who the token belongs to, on a certificate trusted before or just now.
    async fn identify(&self, access: &Access, accepted: Option<String>) -> Result<Identity, ForgeError> {
        // Before anything is sent: a token that nothing keeps would be asked for at every launch.
        if !self.secrets.available().await {
            return Err(ForgeError::other("The system keyring does not respond, and a token is kept nowhere else. Unlock the keyring, or start one, then try again."));
        }
        let remembered = if access.address.secure() { self.certificates.trusted(access.address.host(), access.address.port()) } else { None };
        let trusted = [accepted, remembered.clone()];
        let trusts = Box::new(move |fingerprint: &str| trusted.iter().flatten().any(|trusted| trusted == fingerprint));
        self.forge.identify(access, trusts).await.map_err(|e| match e {
            // The question says that the certificate trusted for this instance has changed.
            ForgeError::Certificate(mut unverified) => {
                unverified.previous = remembered;
                ForgeError::Certificate(unverified)
            }
            e => e,
        })
    }

    /// Keeps the instance last: without its token or its certificate, it could not be read.
    async fn keep(&self, access: &Access, accepted: Option<String>, instance: &Instance) -> Result<(), String> {
        if let Some(fingerprint) = accepted.filter(|_| access.address.secure()) {
            self.certificates
                .trust(access.address.host(), access.address.port(), &fingerprint)
                .map_err(|e| format!("The certificate could not be remembered. Check that the disk is not full, then connect again. ({e})"))?;
        }
        self.secrets
            .keep(&token_account(&access.address), &access.token)
            .await
            .map_err(|e| format!("The system keyring refused the token. Unlock the keyring, then connect again. ({e})"))?;
        self.book
            .write(instance)
            .map_err(|e| format!("The instance could not be saved. Check that the disk is not full, then connect again. ({e})"))
    }

    fn known(&self) -> Result<Vec<Instance>, String> {
        self.book.instances().map_err(|e| format!("The instances connected could not be read. Restart Ramure, then try again. ({e})"))
    }

    /// Forgets the token of an instance, and its certificate unless another instance is on the same
    /// server.
    async fn forget_secrets(&self, address: &Address) -> Result<(), String> {
        self.secrets
            .forget(&token_account(address))
            .await
            .map_err(|e| format!("The system keyring could not forget the token. Unlock the keyring, then disconnect again. ({e})"))?;
        let others = self.known()?.into_iter().filter_map(|other| Address::read(&other.address).ok());
        if address.secure() && !others.filter(|other| other != address).any(|other| other.shares_server(address)) {
            self.certificates
                .forget(address.host(), address.port())
                .map_err(|e| format!("Its token is forgotten, but not its certificate. Check that the disk is not full, then disconnect again. ({e})"))?;
        }
        Ok(())
    }
}

#[async_trait]
impl ConnectForge for Connecting {
    async fn instances(&self) -> Result<Vec<Connected>, String> {
        let mut all = Vec::new();
        for instance in self.known()? {
            let token_kept = match Address::read(&instance.address) {
                Ok(address) => self.secrets.held(&token_account(&address)).await.is_some(),
                Err(_) => false,
            };
            all.push(Connected { instance, token_kept });
        }
        Ok(all)
    }

    fn token_page(&self, address: &str) -> Result<String, String> {
        Ok(self.forge.token_page(&Address::read(address)?))
    }

    async fn connect(&self, params: ForgeParams) -> Result<Instance, ForgeError> {
        let access = Access {
            address: Address::read(&params.address).map_err(ForgeError::address)?,
            token: checked_token(&params.token).map_err(ForgeError::token)?,
        };
        let (stop, stopped) = oneshot::channel();
        *self.stop.lock().unwrap() = Some(stop);
        let identity = tokio::select! {
            identity = self.identify(&access, params.accept_certificate.clone()) => identity,
            // Only a cancel: another connection that starts drops this sender.
            Ok(()) = stopped => Err(ForgeError::Canceled),
        }?;
        let Identity { username, name, version } = identity;
        let instance = Instance { address: access.address.to_string(), username, name, version };
        let known = self.known().map_err(ForgeError::other)?.iter().any(|other| other.address == instance.address);
        if let Err(e) = self.keep(&access, params.accept_certificate, &instance).await {
            // Kept whole or not at all; one that was there before keeps what it had.
            if !known {
                let _ = self.forget_secrets(&access.address).await;
            }
            return Err(ForgeError::other(e));
        }
        Ok(instance)
    }

    fn cancel(&self) {
        if let Some(stop) = self.stop.lock().unwrap().take() {
            let _ = stop.send(());
        }
    }

    async fn disconnect(&self, address: &str) -> Result<(), String> {
        // The row goes last: what could not be forgotten can be tried again.
        self.forget_secrets(&Address::read(address)?).await?;
        self.book
            .remove(address)
            .map_err(|e| format!("Its token is forgotten, but the instance is still in the list. Check that the disk is not full, then disconnect again. ({e})"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::forge::{MemoryForge, MemoryForgeBook};
    use crate::memory::hosts::{MemoryCertificates, MemorySecrets};

    const HOME: &str = "https://git.example.com";
    const ACCOUNT: &str = "forge-token:https://git.example.com";

    struct Bench {
        forge: MemoryForge,
        secrets: Arc<MemorySecrets>,
        certificates: Arc<MemoryCertificates>,
        connecting: Connecting,
    }

    fn bench_with(forge: MemoryForge, book: MemoryForgeBook, secrets: MemorySecrets) -> Bench {
        let (secrets, certificates) = (Arc::new(secrets), Arc::new(MemoryCertificates::default()));
        let connecting = Connecting::new(Arc::new(forge.clone()), Arc::new(book), secrets.clone(), certificates.clone());
        Bench { forge, secrets, certificates, connecting }
    }

    /// Ada's account opens with the token `right`.
    fn bench(forge: MemoryForge) -> Bench {
        bench_with(forge, MemoryForgeBook::default(), MemorySecrets::default())
    }

    fn params(address: &str, token: &str) -> ForgeParams {
        ForgeParams { address: address.into(), token: token.into(), accept_certificate: None }
    }

    fn accepting(fingerprint: &str) -> ForgeParams {
        ForgeParams { accept_certificate: Some(fingerprint.into()), ..params(HOME, "right") }
    }

    fn ada() -> Instance {
        Instance { address: HOME.into(), username: "ada".into(), name: "Ada Lovelace".into(), version: "18.5.0".into() }
    }

    #[tokio::test]
    async fn an_instance_is_checked_then_kept_and_its_token_goes_to_the_keyring() {
        let Bench { connecting, secrets, forge, .. } = bench(MemoryForge::new("right"));
        assert_eq!(connecting.instances().await, Ok(vec![]));
        // However it is typed.
        assert_eq!(connecting.connect(params(" Git.example.com/ ", " right\n")).await, Ok(ada()));
        assert_eq!(forge.asked(), ["https://git.example.com with right"]);
        assert_eq!(secrets.kept(ACCOUNT).as_deref(), Some("right"));
        assert_eq!(connecting.instances().await, Ok(vec![Connected { instance: ada(), token_kept: true }]));
        // Its token removed from the keyring by hand: the instance is there, and says so.
        secrets.forget_later(ACCOUNT);
        assert_eq!(connecting.instances().await, Ok(vec![Connected { instance: ada(), token_kept: false }]));
    }

    #[tokio::test]
    async fn a_refusal_keeps_nothing() {
        let Bench { connecting, secrets, forge, .. } = bench(MemoryForge::new("right"));
        assert_eq!(connecting.connect(params(HOME, "wrong")).await, Err(ForgeError::token("The token is refused.")));
        assert_eq!(forge.asked().len(), 1);
        // What cannot be right is not sent.
        assert!(matches!(connecting.connect(params("ssh://git.example.com", "right")).await, Err(ForgeError::Address { .. })));
        assert!(matches!(connecting.connect(params(HOME, " ")).await, Err(ForgeError::Token { .. })));
        assert!(forge.asked().is_empty());
        assert_eq!(connecting.instances().await, Ok(vec![]));
        assert_eq!(secrets.kept(ACCOUNT), None);

        let Bench { connecting, .. } = bench(MemoryForge::new("right").down("Nothing answers."));
        assert_eq!(connecting.connect(params(HOME, "right")).await, Err(ForgeError::address("Nothing answers.")));
        assert_eq!(connecting.instances().await, Ok(vec![]));
    }

    #[tokio::test]
    async fn a_certificate_not_verified_is_asked_about_then_remembered_with_the_instance() {
        let Bench { connecting, certificates, forge, .. } = bench(MemoryForge::new("right").certificate("AB:CD"));
        let Err(ForgeError::Certificate(asked)) = connecting.connect(params(HOME, "right")).await else { panic!("not asked") };
        assert_eq!((asked.fingerprint.as_str(), asked.previous), ("AB:CD", None));
        assert_eq!(certificates.trusted("git.example.com", 443), None);
        // The token waited for the answer.
        assert_eq!(forge.asked(), Vec::<String>::new());
        // Another certificate than the one shown is not trusted.
        assert!(matches!(connecting.connect(accepting("EF:01")).await, Err(ForgeError::Certificate(_))));
        assert_eq!(certificates.trusted("git.example.com", 443), None);

        connecting.connect(accepting("AB:CD")).await.unwrap();
        assert_eq!(certificates.trusted("git.example.com", 443).as_deref(), Some("AB:CD"));
        // Asked once.
        connecting.connect(params(HOME, "right")).await.unwrap();
        // It changed: the question says so.
        forge.shows("EF:01");
        let Err(ForgeError::Certificate(asked)) = connecting.connect(params(HOME, "right")).await else { panic!("not asked") };
        assert_eq!((asked.fingerprint.as_str(), asked.previous.as_deref()), ("EF:01", Some("AB:CD")));
        assert_eq!(certificates.trusted("git.example.com", 443).as_deref(), Some("AB:CD"));
        // Trusted in its turn, it takes the place of the other.
        connecting.connect(accepting("EF:01")).await.unwrap();
        assert_eq!(certificates.trusted("git.example.com", 443).as_deref(), Some("EF:01"));
        // Disconnected, it is forgotten: it is asked about as a first one.
        connecting.disconnect(HOME).await.unwrap();
        let Err(ForgeError::Certificate(asked)) = connecting.connect(params(HOME, "right")).await else { panic!("not asked") };
        assert_eq!(asked.previous, None);
    }

    #[tokio::test]
    async fn a_new_token_takes_the_place_of_the_old_one() {
        let Bench { connecting, secrets, forge, .. } = bench(MemoryForge::new("right"));
        connecting.connect(params(HOME, "right")).await.unwrap();
        forge.takes("newer");
        assert!(connecting.connect(params(HOME, "typo")).await.is_err());
        // Refused, the instance keeps the one it had.
        assert_eq!(secrets.kept(ACCOUNT).as_deref(), Some("right"));
        connecting.connect(params(HOME, "newer")).await.unwrap();
        assert_eq!(secrets.kept(ACCOUNT).as_deref(), Some("newer"));
        assert_eq!(connecting.instances().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn disconnecting_forgets_the_token_the_certificate_and_the_instance() {
        let Bench { connecting, secrets, certificates, .. } = bench(MemoryForge::new("right").certificate("AB:CD"));
        let twin = "https://git.example.com/second";
        connecting.connect(accepting("AB:CD")).await.unwrap();
        connecting.connect(params(twin, "right")).await.unwrap();

        connecting.disconnect(HOME).await.unwrap();
        assert_eq!(secrets.kept(ACCOUNT), None);
        assert_eq!(connecting.instances().await.unwrap().iter().map(|c| c.instance.address.as_str()).collect::<Vec<_>>(), [twin]);
        // The other instance of the server still needs the certificate, and has its own token.
        assert_eq!(certificates.trusted("git.example.com", 443).as_deref(), Some("AB:CD"));
        assert_eq!(secrets.kept("forge-token:https://git.example.com/second").as_deref(), Some("right"));

        connecting.disconnect(twin).await.unwrap();
        assert_eq!(certificates.trusted("git.example.com", 443), None);
        assert_eq!(connecting.instances().await, Ok(vec![]));
    }

    #[tokio::test]
    async fn without_a_keyring_nothing_is_sent() {
        let Bench { connecting, forge, .. } = bench_with(MemoryForge::new("right"), MemoryForgeBook::default(), MemorySecrets::locked());
        let Err(ForgeError::Other { message }) = connecting.connect(params(HOME, "right")).await else { panic!("not refused") };
        assert!(message.starts_with("The system keyring does not respond"), "{message}");
        assert!(forge.asked().is_empty());
    }

    #[tokio::test]
    async fn an_instance_that_cannot_be_saved_leaves_nothing_behind() {
        let Bench { connecting, secrets, certificates, .. } =
            bench_with(MemoryForge::new("right").certificate("AB:CD"), MemoryForgeBook::full(), MemorySecrets::default());
        assert_eq!(connecting.connect(accepting("AB:CD")).await, Err(ForgeError::other("The instance could not be saved. Check that the disk is not full, then connect again. (the disk is full)")));
        assert_eq!(secrets.kept(ACCOUNT), None);
        assert_eq!(certificates.trusted("git.example.com", 443), None);
    }

    #[tokio::test]
    async fn a_connection_being_tried_can_be_stopped() {
        let Bench { connecting, secrets, .. } = bench(MemoryForge::new("right").silent());
        let (tried, ()) = tokio::join!(connecting.connect(params(HOME, "right")), async { connecting.cancel() });
        assert_eq!(tried, Err(ForgeError::Canceled));
        assert_eq!(secrets.kept(ACCOUNT), None);
        // Nothing to stop: nothing happens.
        connecting.cancel();
    }

    #[test]
    fn the_page_that_makes_a_token_follows_the_address() {
        let Bench { connecting, .. } = bench(MemoryForge::new("right"));
        assert_eq!(connecting.token_page("example.com/gitlab/").as_deref(), Ok("https://example.com/gitlab/token"));
        assert_eq!(connecting.token_page("").unwrap_err(), "Enter the address of the instance.");
    }
}
