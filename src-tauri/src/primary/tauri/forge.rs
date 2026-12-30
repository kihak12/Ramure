//! The forges: the instances of GitLab that Ramure may read.

use std::sync::Arc;

use ramure_domain::forge::model::connection::{Connected, ForgeError, ForgeParams, Instance};
use ramure_domain::forge::ports::primary::ConnectForge;
use tauri::State;

#[tauri::command]
pub async fn forge_instances(forges: State<'_, Arc<dyn ConnectForge>>) -> Result<Vec<Connected>, String> {
    forges.instances().await
}

#[tauri::command]
pub fn forge_token_page(forges: State<'_, Arc<dyn ConnectForge>>, address: String) -> Result<String, String> {
    forges.token_page(&address)
}

#[tauri::command]
pub async fn forge_connect(forges: State<'_, Arc<dyn ConnectForge>>, params: ForgeParams) -> Result<Instance, ForgeError> {
    forges.connect(params).await
}

#[tauri::command]
pub fn forge_cancel(forges: State<'_, Arc<dyn ConnectForge>>) {
    forges.cancel();
}

#[tauri::command]
pub async fn forge_disconnect(forges: State<'_, Arc<dyn ConnectForge>>, address: String) -> Result<(), String> {
    forges.disconnect(&address).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;
    use ramure_domain::hosts::model::certificate::Unverified;

    #[test]
    fn the_json_of_an_instance_is_frozen() {
        let instance = || Instance { address: "https://git.example.org".into(), username: "ada".into(), name: "Ada Lovelace".into(), version: "18.5.0".into() };
        frozen::sent("forge", "Instance", &[instance()]);
        frozen::sent("forge", "Connected", &[Connected { instance: instance(), token_kept: true }]);
        let params = |accepted: Option<&str>| ForgeParams {
            address: "https://git.example.org".into(),
            token: "typed".into(),
            accept_certificate: accepted.map(String::from),
        };
        frozen::received("forge", "ForgeParams", &[params(Some("AA:BB")), params(None)]);
        let unverified = Unverified {
            fingerprint: "AA:BB".into(),
            reason: "selfSigned".into(),
            names: vec!["git.example.org".into()],
            detail: String::new(),
            issued_by: "Example".into(),
            valid_from: Some(1_700_000_000),
            valid_until: Some(1_800_000_000),
            previous: None,
        };
        frozen::sent("forge", "ForgeError", &[
            ForgeError::address("Nothing answers."),
            ForgeError::token("The token is refused."),
            ForgeError::Certificate(Box::new(unverified)),
            ForgeError::Canceled,
            ForgeError::other("The keyring is locked."),
        ]);
    }
}
