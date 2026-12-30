use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use ramure_domain::forge::model::address::Address;
use ramure_domain::forge::model::connection::{ForgeError, Identity, Instance};
use ramure_domain::forge::ports::secondary::{Access, Forge, ForgeBook};
use ramure_domain::hosts::model::certificate::Unverified;
use ramure_domain::hosts::ports::secondary::TrustCertificate;

/// An instance where Ada has an account, which one token opens.
#[derive(Clone, Default)]
pub struct MemoryForge {
    token: Arc<Mutex<String>>,
    /// The fingerprint of its certificate, that this machine cannot verify.
    certificate: Arc<Mutex<Option<String>>>,
    /// What is said of it when nothing answers.
    down: Option<String>,
    /// It takes the connection, then never answers.
    silent: bool,
    asked: Arc<Mutex<Vec<String>>>,
}

impl MemoryForge {
    pub fn new(token: &str) -> Self {
        let forge = MemoryForge::default();
        forge.takes(token);
        forge
    }

    pub fn certificate(self, fingerprint: &str) -> Self {
        self.shows(fingerprint);
        self
    }

    pub fn down(self, said: &str) -> Self {
        MemoryForge { down: Some(said.into()), ..self }
    }

    pub fn silent(self) -> Self {
        MemoryForge { silent: true, ..self }
    }

    /// From now on, this token opens the account, and no other.
    pub fn takes(&self, token: &str) {
        *self.token.lock().unwrap() = token.into();
    }

    /// From now on, the server shows this certificate.
    pub fn shows(&self, fingerprint: &str) {
        *self.certificate.lock().unwrap() = Some(fingerprint.into());
    }

    /// The tokens received since the last call, and where.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }
}

#[async_trait]
impl Forge for MemoryForge {
    fn token_page(&self, address: &Address) -> String {
        format!("{address}/token")
    }

    async fn identify(&self, access: &Access, trusts: TrustCertificate) -> Result<Identity, ForgeError> {
        if self.silent {
            std::future::pending::<()>().await;
        }
        if let Some(said) = &self.down {
            return Err(ForgeError::address(said.as_str()));
        }
        let certificate = self.certificate.lock().unwrap().clone();
        if let Some(fingerprint) = certificate.filter(|fingerprint| access.address.secure() && !trusts(fingerprint)) {
            return Err(ForgeError::Certificate(Box::new(Unverified {
                fingerprint,
                reason: "selfSigned".into(),
                names: vec![],
                detail: String::new(),
                issued_by: String::new(),
                valid_from: None,
                valid_until: None,
                previous: None,
            })));
        }
        self.asked.lock().unwrap().push(format!("{} with {}", access.address, access.token));
        if access.token != *self.token.lock().unwrap() {
            return Err(ForgeError::token("The token is refused."));
        }
        Ok(Identity { username: "ada".into(), name: "Ada Lovelace".into(), version: "18.5.0".into() })
    }
}

#[derive(Default)]
pub struct MemoryForgeBook {
    instances: Mutex<Vec<Instance>>,
    /// Takes nothing, as a disk that is full.
    full: bool,
}

impl MemoryForgeBook {
    pub fn full() -> Self {
        MemoryForgeBook { full: true, ..Default::default() }
    }
}

impl ForgeBook for MemoryForgeBook {
    fn instances(&self) -> Result<Vec<Instance>, String> {
        let mut instances = self.instances.lock().unwrap().clone();
        instances.sort_by(|a, b| a.address.cmp(&b.address));
        Ok(instances)
    }

    fn write(&self, instance: &Instance) -> Result<(), String> {
        if self.full {
            return Err("the disk is full".into());
        }
        self.remove(&instance.address)?;
        self.instances.lock().unwrap().push(instance.clone());
        Ok(())
    }

    fn remove(&self, address: &str) -> Result<(), String> {
        self.instances.lock().unwrap().retain(|instance| instance.address != address);
        Ok(())
    }
}
