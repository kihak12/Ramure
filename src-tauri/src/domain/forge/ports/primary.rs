//! What can be asked of the forges.

use async_trait::async_trait;

use crate::forge::model::connection::{Connected, ForgeError, ForgeParams, Instance};

/// The instances that Ramure may read (guidelines, 9.18, "GitLab").
#[async_trait]
pub trait ConnectForge: Send + Sync {
    /// The instances connected, by address.
    async fn instances(&self) -> Result<Vec<Connected>, String>;
    /// The page of the instance that makes a token, with what Ramure needs filled in. The error says
    /// what is wrong with the address.
    fn token_page(&self, address: &str) -> Result<String, String>;
    /// Asks the instance who the token belongs to, then keeps both. An instance that is already
    /// connected takes the new token. Refused, nothing is kept.
    async fn connect(&self, params: ForgeParams) -> Result<Instance, ForgeError>;
    /// Stops the connection being tried, which then fails with `ForgeError::Canceled`.
    fn cancel(&self);
    /// Forgets an instance, its token and the certificate trusted for it.
    async fn disconnect(&self, address: &str) -> Result<(), String>;
}
