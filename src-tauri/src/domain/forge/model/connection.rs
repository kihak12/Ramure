//! An instance, and what connecting to it needs and refuses.

use serde::{Deserialize, Serialize};

use super::address::Address;
use crate::hosts::model::certificate::Unverified;

/// Who a token belongs to, and what the server runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Identity {
    /// The name of the account: `ada`.
    pub username: String,
    /// The name of the person: `Ada Lovelace`.
    pub name: String,
    pub version: String,
}

/// An instance that is connected, as it is kept. Its token is not here: the keyring has it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Instance {
    /// As `Address` writes it: it names the instance.
    pub address: String,
    pub username: String,
    pub name: String,
    pub version: String,
}

/// An instance of the list.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Connected {
    #[serde(flatten)]
    pub instance: Instance,
    /// The keyring gives its token. False when it was removed there, or when the keyring is locked.
    pub token_kept: bool,
}

/// What the user entered. It holds a secret: it is never written, nor shown.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgeParams {
    pub address: String,
    pub token: String,
    /// The fingerprint of a certificate the user trusted, on the question that asked.
    pub accept_certificate: Option<String>,
}

/// Why an instance could not be connected. Each says what it is about, so that the interface shows
/// it there: a message never holds the token.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ForgeError {
    /// Nothing answers there, or something else does.
    Address { message: String },
    /// The token is refused, or does not allow enough.
    Token { message: String },
    /// The certificate could not be verified: the user decides (guidelines, 9.24).
    Certificate(Box<Unverified>),
    /// The user stopped it.
    Canceled,
    Other { message: String },
}

impl ForgeError {
    pub fn address(message: impl Into<String>) -> Self {
        ForgeError::Address { message: message.into() }
    }

    pub fn token(message: impl Into<String>) -> Self {
        ForgeError::Token { message: message.into() }
    }

    pub fn other(message: impl Into<String>) -> Self {
        ForgeError::Other { message: message.into() }
    }
}

/// The name under which the keyring keeps the token of an instance. It follows the whole address: a
/// token never goes to another server, nor in clear when it was given for an encrypted one.
pub fn token_account(address: &Address) -> String {
    format!("forge-token:{address}")
}

/// The token as it is sent, without what a copy may have taken around it.
pub fn checked_token(typed: &str) -> Result<String, String> {
    let token = typed.trim();
    if token.is_empty() {
        return Err("Enter a token.".into());
    }
    if !token.chars().all(|c| c.is_ascii_graphic()) {
        return Err("This token holds a space or a character that no token has. Copy it again.".into());
    }
    Ok(token.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_belongs_to_the_whole_address() {
        let account = |typed| token_account(&Address::read(typed).unwrap());
        assert_eq!(account("Example.com/gitlab/"), "forge-token:https://example.com/gitlab");
        assert_ne!(account("http://example.com/gitlab"), account("https://example.com/gitlab"));
        assert_ne!(account("https://example.com"), account("https://example.com/gitlab"));
    }

    #[test]
    fn a_token_is_sent_without_what_was_copied_around_it() {
        assert_eq!(checked_token(" glpat-abc_123\n").as_deref(), Ok("glpat-abc_123"));
        assert_eq!(checked_token(" ").unwrap_err(), "Enter a token.");
        for typed in ["glpat-abc 123", "glpat-abc\r\nX-Other: 1", "glpat-é"] {
            let error = checked_token(typed).unwrap_err();
            assert!(error.contains("Copy it again") && !error.contains("glpat"), "{error}");
        }
    }
}
