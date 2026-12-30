//! What the forges need from outside. The token and the certificates go through the ports of `hosts`.

use async_trait::async_trait;

use crate::forge::model::address::Address;
use crate::forge::model::connection::{ForgeError, Identity, Instance};
use crate::hosts::ports::secondary::TrustCertificate;

/// An instance, and what signs in to it.
#[derive(Clone)]
pub struct Access {
    pub address: Address,
    pub token: String,
}

/// The server of an instance. The token goes to the address of the access and nowhere else, not even
/// where the server sends to.
#[async_trait]
pub trait Forge: Send + Sync {
    /// The page that makes a token, with its name and its scope filled in.
    fn token_page(&self, address: &Address) -> String;
    /// Who the token belongs to. A token that does not allow what Ramure reads is refused here, not
    /// later. Never fails with `Canceled`, and leaves `Unverified::previous` empty: it knows nothing
    /// of what was kept.
    async fn identify(&self, access: &Access, trusts: TrustCertificate) -> Result<Identity, ForgeError>;
}

/// Where the instances are kept. No secret is: the token is in the keyring.
pub trait ForgeBook: Send + Sync {
    /// The instances, by address.
    fn instances(&self) -> Result<Vec<Instance>, String>;
    /// Writes the instance, in place of the one with its address if there is one.
    fn write(&self, instance: &Instance) -> Result<(), String>;
    /// Having nothing to remove is not an error.
    fn remove(&self, address: &str) -> Result<(), String>;
}
