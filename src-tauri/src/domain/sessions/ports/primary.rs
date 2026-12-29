//! What can be asked of the sessions.

use async_trait::async_trait;

use crate::sessions::model::sign_in::{Login, SignedIn, SshError};

/// Opens connections of the type `C`, which only the adapters look into.
#[async_trait]
pub trait SignIn<C>: Send + Sync {
    /// Connects to a server, checks its key and authenticates the user. A failure leaves no
    /// connection open.
    async fn sign_in(&self, login: Login) -> Result<SignedIn<C>, SshError>;
}
