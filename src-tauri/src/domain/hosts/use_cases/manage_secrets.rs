use std::sync::Arc;

use async_trait::async_trait;

use crate::hosts::model::secret::Secret;
use crate::hosts::ports::primary::ManageSecrets;
use crate::hosts::ports::secondary::SecretStore;
use crate::shared::model::user::User;

pub struct Secrets {
    pub store: Arc<dyn SecretStore>,
    pub user: User,
}

#[async_trait]
impl ManageSecrets for Secrets {
    async fn available(&self) -> bool {
        self.store.available().await
    }

    async fn held(&self, secrets: &[Secret]) -> Vec<bool> {
        let mut held = Vec::with_capacity(secrets.len());
        for secret in secrets {
            held.push(self.store.held(&secret.account(&self.user)).await.is_some());
        }
        held
    }

    async fn forget(&self, secret: &Secret) -> Result<(), String> {
        self.store.forget(&secret.account(&self.user)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::hosts::MemorySecrets;

    #[tokio::test]
    async fn a_secret_is_kept_found_and_forgotten() {
        let store = Arc::new(MemorySecrets::default());
        let secrets = Secrets { store: store.clone(), user: User { name: "ada".into(), home: Some("/home/ada".into()) } };
        let asked = [
            Secret::Password { user: "camille".into(), host: "test.example".into(), port: 22 },
            Secret::Passphrase { path: "~/.ssh/id_ed25519".into() },
        ];
        assert_eq!(secrets.held(&asked).await, [false, false]);
        // The path is the same key, written in full.
        store.put(&Secret::Passphrase { path: "/home/ada/.ssh/id_ed25519".into() }.account(&User::default()), "s3cret");
        assert_eq!(secrets.held(&asked).await, [false, true]);
        secrets.forget(&asked[1]).await.unwrap();
        assert_eq!(secrets.held(&asked).await, [false, false]);
        // Forgetting what is not kept is not an error.
        secrets.forget(&asked[1]).await.unwrap();
        assert!(secrets.available().await);
        assert!(!Secrets { store: Arc::new(MemorySecrets::locked()), user: User::default() }.available().await);
    }
}
