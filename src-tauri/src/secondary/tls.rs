//! TLS to a server whose certificate this machine may not know: an FTPS server, a self-hosted GitLab
//! (guidelines, 9.24).
//!
//! The certificate is checked against those this machine trusts. One it cannot verify, self-signed or
//! issued for another name, passes only if the user trusted it; else the connection stops there,
//! before any secret goes, and the certificate is described for the question.

use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use ramure_domain::hosts::model::certificate::Unverified;
use ramure_domain::hosts::ports::secondary::TrustCertificate;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{CertificateError, DigitallySignedStruct, SignatureScheme};
use sha2::{Digest, Sha256};

/// SHA-256 of a certificate, as FileZilla and the browsers show it.
fn fingerprint(der: &[u8]) -> String {
    Sha256::digest(der).iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")
}

/// What the certificate says of itself: who issued it, to whom, until when.
fn describe(der: &[u8], error: &rustls::Error) -> Unverified {
    use x509_cert::der::Decode;
    use x509_cert::ext::pkix::name::GeneralName;
    use x509_cert::ext::pkix::SubjectAltName;
    let cert = x509_cert::Certificate::from_der(der).ok();
    let tbs = cert.as_ref().map(|c| c.tbs_certificate());
    let label = |name: &x509_cert::name::Name| {
        name.common_name()
            .ok()
            .flatten()
            .map(|n| n.value().to_string())
            .or_else(|| name.organization().ok().flatten().map(|n| n.value().to_string()))
            .unwrap_or_else(|| name.to_string())
    };
    let issued_by = tbs.map(|t| label(t.issuer())).unwrap_or_default();
    let self_signed = tbs.is_some_and(|t| t.issuer() == t.subject());
    let seconds = |time: &x509_cert::time::Time| i64::try_from(time.to_unix_duration().as_secs()).ok();
    let valid_from = tbs.and_then(|t| seconds(&t.validity().not_before));
    let valid_until = tbs.and_then(|t| seconds(&t.validity().not_after));
    let mut names: Vec<String> = tbs
        .and_then(|t| t.get_extension::<SubjectAltName>().ok().flatten())
        .map(|(_, alt)| {
            alt.0
                .iter()
                .filter_map(|n| match n {
                    GeneralName::DnsName(dns) => Some(dns.to_string()),
                    GeneralName::IpAddress(ip) => ip_text(ip.as_bytes()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    if names.is_empty()
        && let Some(cn) = tbs.and_then(|t| t.subject().common_name().ok().flatten())
    {
        names.push(cn.value().to_string());
    }
    let now = UNIX_EPOCH.elapsed().map(|d| d.as_secs() as i64).unwrap_or(0);
    let reason = match error {
        rustls::Error::InvalidCertificate(CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. }) => "otherName",
        rustls::Error::InvalidCertificate(CertificateError::Expired | CertificateError::ExpiredContext { .. }) => "expired",
        rustls::Error::InvalidCertificate(CertificateError::NotValidYet | CertificateError::NotValidYetContext { .. }) => "notYetValid",
        _ if valid_until.is_some_and(|until| until < now) => "expired",
        _ if self_signed => "selfSigned",
        rustls::Error::InvalidCertificate(CertificateError::UnknownIssuer) => "unknownIssuer",
        _ => "other",
    };
    Unverified {
        fingerprint: fingerprint(der),
        reason: reason.into(),
        detail: if reason == "other" { error.to_string() } else { String::new() },
        names,
        issued_by,
        valid_from,
        valid_until,
        previous: None,
    }
}

/// An address of a certificate, as it is written: `192.0.2.7`, `2001:db8::7`.
fn ip_text(bytes: &[u8]) -> Option<String> {
    match bytes.len() {
        4 => Some(std::net::Ipv4Addr::new(bytes[0], bytes[1], bytes[2], bytes[3]).to_string()),
        16 => <[u8; 16]>::try_from(bytes).ok().map(|b| std::net::Ipv6Addr::from(b).to_string()),
        _ => None,
    }
}

/// The system's check, then the certificates the user trusted: one verified by the system passes,
/// renewed or not; one it refuses passes only if it is trusted.
struct Verifier {
    system: Arc<dyn ServerCertVerifier>,
    trusts: TrustCertificate,
    /// The certificate refused last, for the panel.
    refused: Mutex<Option<Unverified>>,
}

/// Asked for by rustls: a function has nothing to show.
impl fmt::Debug for Verifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Verifier").finish_non_exhaustive()
    }
}

impl ServerCertVerifier for Verifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        match self.system.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now) {
            Ok(verified) => Ok(verified),
            Err(error) => {
                if (self.trusts)(&fingerprint(end_entity)) {
                    return Ok(ServerCertVerified::assertion());
                }
                if let Ok(mut refused) = self.refused.lock() {
                    *refused = Some(describe(end_entity, &error));
                }
                Err(error)
            }
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.system.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.system.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.system.supported_verify_schemes()
    }
}

/// The certificate that a connection refused last, for the question; none once it was taken.
type Refused = Box<dyn Fn() -> Option<Unverified> + Send + Sync>;

/// The configuration of TLS for one server, which trusts what `trusts` says, and the certificate it
/// refused.
pub fn trusting(trusts: TrustCertificate) -> Result<(Arc<rustls::ClientConfig>, Refused), String> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let system = rustls_platform_verifier::Verifier::new(provider.clone())
        .map_err(|e| format!("The certificates of this machine could not be read. Restart Ramure, then try again. ({e})"))?;
    let verifier = Arc::new(Verifier { system: Arc::new(system), trusts, refused: Mutex::new(None) });
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("The encrypted connection could not be prepared. Restart Ramure, then try again. ({e})"))?
        .dangerous()
        .with_custom_certificate_verifier(verifier.clone())
        .with_no_client_auth();
    Ok((Arc::new(config), Box::new(move || verifier.refused.lock().ok()?.take())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fingerprint_is_written_in_pairs_of_capitals() {
        let print = fingerprint(b"certificate");
        assert_eq!(print.len(), 32 * 3 - 1);
        assert!(print.split(':').all(|pair| pair.len() == 2 && pair.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase())));
    }

    /// This machine, that knows no certificate.
    #[derive(Debug)]
    struct KnowsNone;

    impl ServerCertVerifier for KnowsNone {
        fn verify_server_cert(
            &self,
            _: &CertificateDer<'_>,
            _: &[CertificateDer<'_>],
            _: &ServerName<'_>,
            _: &[u8],
            _: UnixTime,
        ) -> Result<ServerCertVerified, rustls::Error> {
            Err(rustls::Error::InvalidCertificate(CertificateError::UnknownIssuer))
        }

        fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
            unreachable!()
        }

        fn verify_tls13_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
            unreachable!()
        }

        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            vec![]
        }
    }

    #[test]
    fn a_certificate_this_machine_refuses_passes_only_if_it_is_trusted() {
        let trusted = fingerprint(b"trusted");
        let verifier = Verifier { system: Arc::new(KnowsNone), trusts: Box::new(move |print| print == trusted), refused: Mutex::new(None) };
        let passes = |certificate: &[u8]| {
            let name = ServerName::try_from("example.org").unwrap();
            verifier.verify_server_cert(&CertificateDer::from(certificate), &[], &name, &[], UnixTime::now()).is_ok()
        };
        assert!(passes(b"trusted"));
        assert_eq!(*verifier.refused.lock().unwrap(), None);
        assert!(!passes(b"another"));
        let refused = verifier.refused.lock().unwrap().take().unwrap();
        assert_eq!((refused.fingerprint, refused.reason.as_str()), (fingerprint(b"another"), "unknownIssuer"));
    }
}
