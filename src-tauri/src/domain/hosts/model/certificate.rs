//! The certificate of a server, when this machine cannot verify it: an FTPS server, a GitLab.

use serde::Serialize;

/// What a certificate that could not be verified is, for the panel that asks (guidelines, 9.24).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Unverified {
    /// SHA-256 of the certificate, in pairs of capitals: `AB:12:…`.
    pub fingerprint: String,
    /// `selfSigned`, `otherName`, `expired`, `notYetValid`, `unknownIssuer` or `other`.
    pub reason: String,
    /// For `otherName`: the names it is issued for.
    pub names: Vec<String>,
    /// For `other`: what the check said.
    pub detail: String,
    /// The common name, or the organization, of who issued it.
    pub issued_by: String,
    /// Seconds since 1970.
    pub valid_from: Option<i64>,
    pub valid_until: Option<i64>,
    /// The certificate trusted for good before, when it is another one: it changed.
    pub previous: Option<String>,
}
