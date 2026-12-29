//! FTP and FTPS hosts in the file explorer (guidelines, 9.24).
//!
//! A pane of an FTP host holds one connection to browse. A server closes a connection that waits
//! for a few minutes: the next action opens it again with the same password, kept in memory while
//! the pane lives, and the pane says nothing of it. A copy takes connections of its own, since an
//! FTP connection does one thing at a time; they wait for the next copy, two at the most.
//!
//! FTPS checks the certificate of the server against those this machine trusts. One it cannot
//! verify, self-signed or issued for another name, is asked about once (`Unverified`): the user
//! trusts it for this time or for good, and a certificate trusted for good that changes is said
//! as such.

use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{ready, Context, Poll};
use std::time::{Duration, Instant, UNIX_EPOCH};

use async_trait::async_trait;
use ramure_domain::files::model::entry::{Entry, Kind, Listing, Meta, Stamp, seconds};
use ramure_domain::files::model::error::FsError;
use ramure_domain::files::model::paths::{self, Paths};
use ramure_domain::files::ports::secondary::{FileSystem, Reader, Writer};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{CertificateError, DigitallySignedStruct, SignatureScheme};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use suppaftp::list::{File, ListParser};
use suppaftp::tokio::{AsyncRustlsConnector, AsyncRustlsStream, ImplAsyncFtpStream, TransferStream};
use suppaftp::types::FileType;
use suppaftp::{FtpError, Status};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// One FTP connection, plain or over TLS: the type of the TLS stream does not make it secure.
type Client = ImplAsyncFtpStream<AsyncRustlsStream>;

/// How long a server has to answer a command, and to accept a connection.
const ANSWER: Duration = Duration::from_secs(30);
const REACH: Duration = Duration::from_secs(15);
/// A connection that waited longer is checked before it is used: the server may have closed it.
const STALE: Duration = Duration::from_secs(15);
/// The copy connections that wait for the next copy.
const SPARE: usize = 2;

/// How the connection is protected, as the host form says it (guidelines, 9.21).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Security {
    /// `AUTH TLS` on the usual port, 21: what most providers call FTPS.
    #[default]
    Explicit,
    /// TLS from the first byte, on port 990.
    Implicit,
    /// Plain FTP: the password and the files travel in clear.
    None,
}

impl Security {
    pub fn tls(self) -> bool {
        self != Security::None
    }
}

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

/// SHA-256 of a certificate, as FileZilla and the browsers show it.
pub fn fingerprint(der: &[u8]) -> String {
    Sha256::digest(der).iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")
}

/// What the certificate says of itself: who issued it, to whom, until when.
fn describe(der: &[u8], error: &rustls::Error, previous: Option<String>) -> Unverified {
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
        previous,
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
/// renewed or not; one it refuses passes only if its fingerprint was trusted.
#[derive(Debug)]
struct Verifier {
    system: Arc<dyn ServerCertVerifier>,
    /// Trusted for this time, by an answer to the panel.
    accepted: Option<String>,
    /// Trusted for good, kept in the host book.
    remembered: Option<String>,
    /// The certificate refused last, for the panel.
    refused: Mutex<Option<Unverified>>,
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
                let print = fingerprint(end_entity);
                if self.accepted.as_deref() == Some(print.as_str()) || self.remembered.as_deref() == Some(print.as_str()) {
                    return Ok(ServerCertVerified::assertion());
                }
                let previous = self.remembered.clone();
                if let Ok(mut refused) = self.refused.lock() {
                    *refused = Some(describe(end_entity, &error, previous));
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

/// Why a connection could not be opened. The interface asks for what is missing, or says why.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ConnectError {
    /// No password was given and none is kept; `refused`: the kept one was refused, and forgotten.
    NeedPassword { refused: bool },
    /// The server refused the user or the password typed.
    Auth { message: String },
    /// The certificate could not be verified: the user decides (guidelines, 9.24).
    Certificate(Box<Unverified>),
    Other { message: String },
}

impl ConnectError {
    fn other(message: impl Into<String>) -> Self {
        ConnectError::Other { message: message.into() }
    }
}

/// What a connection needs to open, and to open again.
#[derive(Clone)]
pub struct Target {
    pub host: String,
    pub port: u16,
    pub security: Security,
    /// `anonymous` for an anonymous login.
    pub user: String,
    pub password: String,
}

/// The text of a reply, without its code.
fn reply_text(e: &FtpError) -> String {
    match e {
        FtpError::UnexpectedResponse(response) => {
            let body = String::from_utf8_lossy(&response.body);
            let text = body.trim();
            // "550 No such file" or "550-…": the code and its separator go.
            let text = text.get(..3).filter(|code| code.chars().all(|c| c.is_ascii_digit())).map_or(text, |_| text[3..].trim_start_matches(['-', ' ']));
            text.trim().to_string()
        }
        other => other.to_string(),
    }
}

fn status_of(e: &FtpError) -> Option<u32> {
    match e {
        FtpError::UnexpectedResponse(response) => Some(response.status.code()),
        _ => None,
    }
}

/// An error that says the connection itself is gone: it is opened again.
fn dropped(e: &FtpError) -> bool {
    matches!(e, FtpError::ConnectionError(_) | FtpError::SecureError(_) | FtpError::BadResponse) || status_of(e) == Some(421)
}

/// The connections whose copy finished, that wait for the next one, and since when.
type Spare = Arc<Mutex<Vec<(Client, Instant)>>>;

/// The connection of a pane of an FTP host.
pub struct Ftp {
    target: Target,
    tls: Option<Arc<rustls::ClientConfig>>,
    /// The folder the server opens the session in.
    home: String,
    /// The server lists with MLSD and describes a file with MLST: exact times, in UTC.
    mlst: bool,
    /// The server gives the exact modified time of a file (MDTM).
    mdtm: bool,
    browse: tokio::sync::Mutex<Option<(Client, Instant)>>,
    spare: Spare,
    /// The connection could not be opened again: the pane offers to connect.
    lost: AtomicBool,
}

/// The configuration of TLS for a connection, with its verifier.
fn tls_config(accepted: Option<String>, remembered: Option<String>) -> Result<(Arc<rustls::ClientConfig>, Arc<Verifier>), ConnectError> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let system = rustls_platform_verifier::Verifier::new(provider.clone())
        .map_err(|e| ConnectError::other(format!("The certificates of this machine could not be read: {e}")))?;
    let verifier = Arc::new(Verifier { system: Arc::new(system), accepted, remembered, refused: Mutex::new(None) });
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| ConnectError::other(format!("TLS could not be set up: {e}")))?
        .dangerous()
        .with_custom_certificate_verifier(verifier.clone())
        .with_no_client_auth();
    Ok((Arc::new(config), verifier))
}

/// Opens and signs in one connection. `verifier` is read when TLS fails, for the certificate.
async fn open(target: &Target, tls: Option<&Arc<rustls::ClientConfig>>, verifier: Option<&Verifier>) -> Result<Client, ConnectError> {
    reach(target, tls, verifier, true).await
}

/// Opens one connection, secured as `target` says, and signs it in when `sign_in`; without it,
/// the connection stops once TLS is set up: the certificate is known, no password has gone.
async fn reach(target: &Target, tls: Option<&Arc<rustls::ClientConfig>>, verifier: Option<&Verifier>, sign_in: bool) -> Result<Client, ConnectError> {
    let place = format!("{}:{}", target.host, target.port);
    let refused_certificate = || verifier.and_then(|v| v.refused.lock().ok().and_then(|mut r| r.take())).map(|u| ConnectError::Certificate(Box::new(u)));
    let stream = tokio::time::timeout(REACH, tokio::net::TcpStream::connect((target.host.as_str(), target.port)))
        .await
        .map_err(|_| ConnectError::other(format!("{place} did not answer. Check the address and the port, and that this machine reaches the server.")))?
        .map_err(|e| {
            ConnectError::other(match e.kind() {
                io::ErrorKind::ConnectionRefused => format!("{place} refused the connection. Check the port: 21 for FTP and FTPS, 990 for TLS from the start."),
                _ => format!("{place} could not be reached: {e}."),
            })
        })?;
    let connector = || tls.map(|config| AsyncRustlsConnector::from(suppaftp::tokio_rustls::TlsConnector::from(config.clone())));
    let first = async {
        let mut client = match (target.security, connector()) {
            (Security::Implicit, Some(connector)) => {
                let mut client = Client::connect_secure_implicit_with_stream(stream, connector, &target.host).await.map_err(|e| ("tls", e))?;
                // Implicit FTPS protects the files too, as `AUTH TLS` asks with these two.
                client.custom_command("PBSZ 0", &[Status::CommandOk]).await.map_err(|e| ("tls", e))?;
                client.custom_command("PROT P", &[Status::CommandOk]).await.map_err(|e| ("tls", e))?;
                client
            }
            (Security::Explicit, Some(connector)) => {
                let mut client = Client::connect_with_stream(stream).await.map_err(|e| ("welcome", e))?;
                client.set_passive_nat_workaround(true);
                client.into_secure(connector, &target.host).await.map_err(|e| ("tls", e))?
            }
            _ => Client::connect_with_stream(stream).await.map_err(|e| ("welcome", e))?,
        };
        // A server behind a router may name its private address for the files: the address
        // Ramure reached it at is used instead, as FileZilla does.
        client.set_passive_nat_workaround(true);
        if !sign_in {
            return Ok::<_, (&str, FtpError)>(client);
        }
        client.login(target.user.as_str(), target.password.as_str()).await.map_err(|e| ("login", e))?;
        // Files as they are: ASCII would change the line ends of a text file.
        client.transfer_type(FileType::Binary).await.map_err(|e| ("type", e))?;
        let _ = client.custom_command("OPTS UTF8 ON", &[Status::CommandOk]).await;
        Ok::<_, (&str, FtpError)>(client)
    };
    match tokio::time::timeout(ANSWER, first).await {
        Err(_) => Err(ConnectError::other(format!("{place} accepted the connection, then did not answer. Check that it is an FTP server, and the encryption chosen for the host."))),
        Ok(Ok(client)) => Ok(client),
        Ok(Err((step, e))) => {
            if let Some(certificate) = refused_certificate() {
                return Err(certificate);
            }
            Err(match (step, status_of(&e)) {
                ("login", Some(530)) | ("login", Some(332)) => ConnectError::Auth { message: format!("The server refused the user or the password: {}", reply_text(&e)) },
                (_, Some(421)) => ConnectError::other(format!("The server accepts no more connections from you: {} Close another pane of this host, or wait for a copy to finish, then try again.", reply_text(&e))),
                ("tls", Some(code)) if target.security == Security::Explicit && (500..600).contains(&code) => ConnectError::other(
                    "The server does not offer TLS. If your provider only has plain FTP, set “Encryption” to “None” in the form of the host.",
                ),
                ("tls", _) => ConnectError::other(format!("The secure connection to {place} failed: {}. Check the encryption chosen for the host.", reply_text(&e))),
                _ => ConnectError::other(format!("{place}: {}", reply_text(&e))),
            })
        }
    }
}

/// Builds an entry from a line of a listing; none for `.`, `..` and lines that are not files.
fn parse_line(line: &str, mlsd: bool) -> Option<(File, Option<u32>)> {
    let (file, mode_known) = if mlsd {
        let file = ListParser::parse_mlsd(line).ok()?;
        let known = line.to_ascii_lowercase().contains("unix.mode=");
        (file, known)
    } else if let Ok(file) = ListParser::parse_posix(line) {
        (file, true)
    } else {
        (ListParser::parse_dos(line).ok()?, false)
    };
    let name = file.name();
    // A name never holds "/": MLSD names the current folder by its path on some servers.
    if name.is_empty() || name == "." || name == ".." || name.contains('/') {
        return None;
    }
    let mode = mode_known.then(|| mode_of(&file));
    Some((file, mode))
}

fn mode_of(file: &File) -> u32 {
    use suppaftp::list::PosixPexQuery;
    let mut mode = 0;
    for (shift, who) in [(6, PosixPexQuery::Owner), (3, PosixPexQuery::Group), (0, PosixPexQuery::Others)] {
        mode |= (u32::from(file.can_read(who)) << 2 | u32::from(file.can_write(who)) << 1 | u32::from(file.can_execute(who))) << shift;
    }
    mode
}

fn kind_of(file: &File) -> Kind {
    if file.is_symlink() {
        Kind::Link
    } else if file.is_directory() {
        Kind::Dir
    } else if file.is_file() {
        Kind::File
    } else {
        Kind::Other
    }
}

fn modified_of(file: &File) -> Option<i64> {
    seconds(file.modified()).filter(|s| *s > 0)
}

fn meta_of(file: &File, mode: Option<u32>) -> Meta {
    Meta { kind: kind_of(file), size: file.size() as u64, mode, modified: modified_of(file) }
}

/// A date and a time of UTC, as MDTM gives them, in seconds since 1970.
fn utc_seconds(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64) -> i64 {
    // Days from the civil calendar (Howard Hinnant's algorithm).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400 + hour * 3_600 + minute * 60 + second
}

impl Ftp {
    /// Opens the connection of a pane. `accepted`: the fingerprint the user trusted this time;
    /// `remembered`: the one trusted for good for this server.
    pub async fn connect(target: Target, accepted: Option<String>, remembered: Option<String>) -> Result<Ftp, ConnectError> {
        let (tls, verifier) = if target.security.tls() {
            let (config, verifier) = tls_config(accepted, remembered)?;
            (Some(config), Some(verifier))
        } else {
            (None, None)
        };
        let mut client = open(&target, tls.as_ref(), verifier.as_deref()).await?;
        let answered = async {
            let home = client.pwd().await.unwrap_or_else(|_| "/".into());
            let features = client.feat().await.unwrap_or_default();
            Ok::<_, FtpError>((home, features))
        };
        let (home, features) = tokio::time::timeout(ANSWER, answered)
            .await
            .map_err(|_| ConnectError::other("The server signed in, then did not answer."))?
            .map_err(|e| ConnectError::other(reply_text(&e)))?;
        let has = |name: &str| features.keys().any(|k| k.eq_ignore_ascii_case(name));
        let ftp = Ftp {
            mlst: has("MLST"),
            mdtm: has("MDTM"),
            target,
            tls,
            home: if home.is_empty() { "/".into() } else { home },
            browse: tokio::sync::Mutex::new(Some((client, Instant::now()))),
            spare: Spare::default(),
            lost: AtomicBool::new(false),
        };
        Ok(ftp)
    }

    /// Checks the certificate of an FTPS server before any password is asked for: TLS only, then
    /// the connection closes (guidelines, 9.24). Plain FTP has none to check.
    pub async fn check_certificate(target: &Target, accepted: Option<String>, remembered: Option<String>) -> Result<(), ConnectError> {
        if !target.security.tls() {
            return Ok(());
        }
        let (config, verifier) = tls_config(accepted, remembered)?;
        let mut client = reach(target, Some(&config), Some(&verifier), false).await?;
        let _ = tokio::time::timeout(Duration::from_secs(5), client.quit()).await;
        Ok(())
    }

    /// A connection that is still open, or none: a NOOP tells after a wait.
    async fn alive(mut client: Client, since: Instant) -> Option<Client> {
        if since.elapsed() < STALE {
            return Some(client);
        }
        match tokio::time::timeout(Duration::from_secs(10), client.noop()).await {
            Ok(Ok(())) => Some(client),
            _ => None,
        }
    }

    /// A new connection, with the trust of the first one.
    async fn reopen(&self) -> Result<Client, FsError> {
        match open(&self.target, self.tls.as_ref(), None).await {
            Ok(client) => {
                self.lost.store(false, Ordering::Relaxed);
                Ok(client)
            }
            Err(e) => {
                log::warn!("ftp: {}:{} could not be opened again: {e:?}", self.target.host, self.target.port);
                self.lost.store(true, Ordering::Relaxed);
                Err(FsError::Lost)
            }
        }
    }

    /// The connection to browse, opened again if the server closed it.
    async fn session(&self) -> Result<tokio::sync::MutexGuard<'_, Option<(Client, Instant)>>, FsError> {
        let mut guard = self.browse.lock().await;
        let alive = match guard.take() {
            Some((client, since)) => Self::alive(client, since).await,
            None => None,
        };
        let client = match alive {
            Some(client) => client,
            None => self.reopen().await?,
        };
        *guard = Some((client, Instant::now()));
        Ok(guard)
    }

    /// An error of the server, said with the path it is about.
    fn error(&self, e: &FtpError, about: &str) -> FsError {
        if self.is_lost() {
            return FsError::Lost;
        }
        let text = reply_text(e);
        FsError::other(match status_of(e) {
            Some(550) | Some(450) if text.is_empty() => format!("{about} does not exist, or access to it is denied."),
            Some(550) | Some(450) => format!("{about}: {text}"),
            Some(552) => format!("No space left on the server for {about}."),
            Some(553) => format!("The server refused the name {about}: {text}"),
            Some(425) | Some(426) => format!(
                "The server could not open a connection for the files of {about}: {text} Check that your firewall allows passive FTP."
            ),
            Some(502) | Some(504) => format!("The server does not support this operation on {about}."),
            Some(_) => format!("{about}: {text}"),
            None => match e {
                FtpError::ConnectionError(io) => format!(
                    "The connection for the files of {about} failed: {io}. If it happens on every folder, check that your firewall allows passive FTP."
                ),
                other => format!("{about}: {other}"),
            },
        })
    }
}

/// Runs a command on the connection to browse: once more on a new connection if the server had
/// closed it, and never longer than `ANSWER`.
macro_rules! run {
    ($ftp:expr, $about:expr, |$client:ident| $body:expr) => {{
        let ftp: &Ftp = $ftp;
        let mut again = true;
        loop {
            let mut guard = ftp.session().await?;
            let Some(($client, used)) = guard.as_mut() else { break Err(FsError::Lost) };
            match tokio::time::timeout(ANSWER, $body).await {
                Err(_) => {
                    *guard = None;
                    break Err(FsError::other(format!(
                        "The server did not answer in time about {}. If it happens on every folder, check that your firewall allows passive FTP.",
                        $about
                    )));
                }
                Ok(Ok(value)) => {
                    *used = Instant::now();
                    break Ok(value);
                }
                Ok(Err(e)) if dropped(&e) => {
                    *guard = None;
                    if again {
                        again = false;
                        continue;
                    }
                    break Err(ftp.error(&e, $about));
                }
                Ok(Err(e)) => break Err(ftp.error(&e, $about)),
            }
        }
    }};
}

impl Ftp {
    /// The folder `path`, as the server names it: `~` is the home folder, a relative path starts
    /// there, and the server follows links and `..`.
    async fn resolve(&self, path: &str) -> Result<String, FsError> {
        let path = path.trim();
        let wanted = match path {
            "" | "~" | "~/" => return Ok(self.home.clone()),
            _ => match path.strip_prefix("~/") {
                Some(rest) => paths::remote_join(&self.home, rest),
                None if path.starts_with('/') => path.to_string(),
                None => paths::remote_join(&self.home, path),
            },
        };
        run!(self, path, |client| async {
            client.cwd(&wanted).await?;
            client.pwd().await
        })
    }

    async fn lines(&self, path: &str) -> Result<(Vec<String>, bool), FsError> {
        let mlsd = self.mlst;
        let lines = run!(self, path, |client| async { if mlsd { client.mlsd(Some(path)).await } else { client.list(Some(path)).await } })?;
        Ok((lines, mlsd))
    }

    /// A connection for a copy: one that waits, or a new one.
    async fn spare_client(&self) -> Result<Client, FsError> {
        loop {
            let waiting = self.spare.lock().ok().and_then(|mut spare| spare.pop());
            let Some((client, since)) = waiting else { break };
            if let Some(client) = Self::alive(client, since).await {
                return Ok(client);
            }
        }
        match open(&self.target, self.tls.as_ref(), None).await {
            Ok(client) => Ok(client),
            Err(ConnectError::Other { message }) => Err(FsError::other(message)),
            Err(_) => Err(FsError::Lost),
        }
    }
}

#[async_trait]
impl FileSystem for Ftp {
    fn paths(&self) -> Paths {
        Paths::Remote
    }

    fn trusts_names(&self) -> bool {
        false
    }

    /// Some servers refuse to rename onto a file that exists.
    fn replaces_in_one_step(&self) -> bool {
        false
    }

    fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    async fn home(&self) -> Result<String, FsError> {
        Ok(self.home.clone())
    }

    async fn list(&self, path: &str) -> Result<Listing, FsError> {
        let path = self.resolve(path).await?;
        let (lines, mlsd) = self.lines(&path).await?;
        let mut entries = Vec::new();
        for (file, mode) in lines.iter().filter_map(|line| parse_line(line, mlsd)) {
            let name = file.name().to_string();
            let kind = kind_of(&file);
            // A link opens like a folder when the server enters it.
            let dir = match kind {
                Kind::Dir => true,
                Kind::Link => {
                    let target = paths::remote_join(&path, &name);
                    run!(self, &target, |client| client.cwd(&target)).is_ok()
                }
                _ => false,
            };
            entries.push(Entry {
                hidden: name.starts_with('.'),
                kind,
                dir,
                size: if dir { 0 } else { file.size() as u64 },
                modified: modified_of(&file),
                mode,
                name,
            });
        }
        let parent = paths::remote_parent(&path);
        Ok(Listing { path, parent, entries })
    }

    async fn children(&self, path: &str) -> Result<Vec<(String, Meta)>, FsError> {
        let (lines, mlsd) = self.lines(path).await?;
        Ok(lines
            .iter()
            .filter_map(|line| parse_line(line, mlsd))
            .map(|(file, mode)| (file.name().to_string(), meta_of(&file, mode)))
            .collect())
    }

    /// What is at `path`; none when nothing is there.
    async fn lstat(&self, path: &str) -> Result<Option<Meta>, FsError> {
        let Some(parent) = paths::remote_parent(path) else {
            return Ok(Some(Meta { kind: Kind::Dir, size: 0, mode: None, modified: None }));
        };
        if self.mlst {
            let answer = run!(self, path, |client| async {
                match client.mlst(Some(path)).await {
                    Ok(line) => Ok(Some(line)),
                    Err(e) if matches!(status_of(&e), Some(550) | Some(450) | Some(501)) => Ok(None),
                    Err(e) => Err(e),
                }
            })?;
            return Ok(answer.and_then(|line| {
                let line = line.lines().find(|l| l.contains('=')).unwrap_or(&line).trim_start().to_string();
                let file = ListParser::parse_mlst(&line).ok()?;
                let mode = line.to_ascii_lowercase().contains("unix.mode=").then(|| mode_of(&file));
                Some(meta_of(&file, mode))
            }));
        }
        let name = paths::remote_name(path);
        let children = match self.children(&parent).await {
            Ok(children) => children,
            // The folder above is gone, or cannot be read: nothing is known there.
            Err(FsError::Other { .. }) => return Ok(None),
            Err(e) => return Err(e),
        };
        Ok(children.into_iter().find(|(n, _)| *n == name).map(|(_, meta)| meta))
    }

    /// What is at `path`, a link followed as far as the server says.
    async fn stat(&self, path: &str) -> Result<Meta, FsError> {
        let meta = self.lstat(path).await?.ok_or_else(|| FsError::other(format!("{path} does not exist, or no longer does.")))?;
        if meta.kind != Kind::Link {
            return Ok(meta);
        }
        if run!(self, path, |client| client.cwd(path)).is_ok() {
            return Ok(Meta { kind: Kind::Dir, ..meta });
        }
        let size = run!(self, path, |client| client.size(path)).ok();
        Ok(Meta { kind: if size.is_some() { Kind::File } else { Kind::Other }, size: size.unwrap_or(0) as u64, ..meta })
    }

    /// From the exact time the server gives; an error when it gives none.
    async fn stamp(&self, path: &str) -> Result<Option<Stamp>, FsError> {
        if self.mlst {
            return Ok(self.lstat(path).await?.map(|meta| Stamp { size: meta.size, modified: meta.modified.unwrap_or(0) }));
        }
        if !self.mdtm {
            return Err(FsError::other(format!("The server does not say when {path} was changed.")));
        }
        let found = run!(self, path, |client| async {
            match client.mdtm(path).await {
                Ok(t) => {
                    let seconds = utc_seconds(t.year().into(), t.month().into(), t.day().into(), t.hour().into(), t.minute().into(), t.second().into());
                    Ok(Some((seconds, client.size(path).await.unwrap_or(0))))
                }
                Err(e) if matches!(status_of(&e), Some(550) | Some(450)) => Ok(None),
                Err(e) => Err(e),
            }
        })?;
        Ok(found.map(|(modified, size)| Stamp { size: size as u64, modified }))
    }

    async fn mkdir(&self, path: &str) -> Result<(), FsError> {
        run!(self, path, |client| client.mkdir(path))
    }

    async fn create_file(&self, path: &str) -> Result<(), FsError> {
        if self.lstat(path).await?.is_some() {
            return Err(FsError::other(format!("{path} already exists.")));
        }
        run!(self, path, |client| async { client.put_file(path, &mut tokio::io::empty()).await.map(drop) })
    }

    async fn rename(&self, from: &str, to: &str) -> Result<(), FsError> {
        run!(self, from, |client| client.rename(from, to))
    }

    async fn remove_file(&self, path: &str) -> Result<(), FsError> {
        run!(self, path, |client| client.rm(path))
    }

    async fn remove_dir(&self, path: &str) -> Result<(), FsError> {
        run!(self, path, |client| client.rmdir(path))
    }

    /// Opens a file to read it, on a connection of its own.
    async fn reader(&self, path: &str) -> Result<Reader, FsError> {
        let mut client = self.spare_client().await?;
        let stream = match tokio::time::timeout(ANSWER, client.retr_as_stream(path)).await {
            Ok(Ok(stream)) => stream,
            Ok(Err(e)) => return Err(self.error(&e, path)),
            Err(_) => return Err(FsError::other(format!("The server did not answer in time about {path}."))),
        };
        Ok(Box::new(Copying { spare: self.spare.clone(), client: Some(client), stream: Some(stream), finishing: None }))
    }

    /// Creates a file, or empties the one there, to write it, on a connection of its own.
    async fn writer(&self, path: &str) -> Result<Writer, FsError> {
        let mut client = self.spare_client().await?;
        let stream = match tokio::time::timeout(ANSWER, client.put_with_stream(path)).await {
            Ok(Ok(stream)) => stream,
            Ok(Err(e)) => return Err(self.error(&e, path)),
            Err(_) => return Err(FsError::other(format!("The server did not answer in time about {path}."))),
        };
        Ok(Box::new(Copying { spare: self.spare.clone(), client: Some(client), stream: Some(stream), finishing: None }))
    }

    /// Best effort: a server without `SITE CHMOD` keeps its default permissions.
    async fn set_mode(&self, path: &str, mode: u32) {
        let command = format!("SITE CHMOD {mode:o} {path}");
        let _: Result<_, FsError> = async { run!(self, path, |client| client.custom_command(command.as_str(), &[Status::CommandOk])) }.await;
    }

    async fn close(&self) {
        if let Some((mut client, _)) = self.browse.lock().await.take() {
            let _ = tokio::time::timeout(Duration::from_secs(3), client.quit()).await;
        }
        if let Ok(mut spare) = self.spare.lock() {
            spare.clear();
        }
    }
}

type Finishing = Pin<Box<dyn Future<Output = Result<(), FtpError>> + Send>>;

/// A file being read or written over a connection of its own. The end of the file, or the close
/// of the writer, reads the reply of the server: only that reply says that the file is whole.
/// The connection then waits for the next copy; one dropped before is closed.
struct Copying {
    /// Where the connection goes once the file is whole.
    spare: Spare,
    client: Option<Client>,
    stream: Option<TransferStream<AsyncRustlsStream>>,
    finishing: Option<Finishing>,
}

impl Copying {
    /// A connection whose copy finished: it waits for the next one.
    fn give_back(&self, client: Client) {
        if let Ok(mut spare) = self.spare.lock()
            && spare.len() < SPARE
        {
            spare.push((client, Instant::now()));
        }
    }

    /// Polls the end of the transfer, started the first time.
    fn poll_finish(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        if self.finishing.is_none() {
            let Some(stream) = self.stream.take() else { return Poll::Ready(Ok(())) };
            self.finishing = Some(Box::pin(stream.finish()));
        }
        let Some(finishing) = self.finishing.as_mut() else { return Poll::Ready(Ok(())) };
        let result = ready!(finishing.as_mut().poll(cx));
        self.finishing = None;
        match result {
            Ok(()) => {
                if let Some(client) = self.client.take() {
                    self.give_back(client);
                }
                Poll::Ready(Ok(()))
            }
            Err(e) => {
                self.client = None;
                Poll::Ready(Err(io::Error::other(format!("the server says: {}", reply_text(&e)))))
            }
        }
    }
}

impl AsyncRead for Copying {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if this.finishing.is_none()
            && let Some(stream) = this.stream.as_mut()
        {
            let before = buf.filled().len();
            ready!(Pin::new(stream).poll_read(cx, buf))?;
            if buf.filled().len() > before || buf.remaining() == 0 {
                return Poll::Ready(Ok(()));
            }
        }
        // The end of the file: the server says whether it sent all of it.
        this.poll_finish(cx)
    }
}

impl AsyncWrite for Copying {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        match self.get_mut().stream.as_mut() {
            Some(stream) => Pin::new(stream).poll_write(cx, buf),
            None => Poll::Ready(Err(io::Error::other("the file is already closed"))),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut().stream.as_mut() {
            Some(stream) => Pin::new(stream).poll_flush(cx),
            None => Poll::Ready(Ok(())),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.get_mut().poll_finish(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;

    #[test]
    fn a_fingerprint_is_written_in_pairs_of_capitals() {
        let print = fingerprint(b"certificate");
        assert_eq!(print.len(), 32 * 3 - 1);
        assert!(print.split(':').all(|pair| pair.len() == 2 && pair.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase())));
    }

    #[test]
    fn the_lines_of_a_listing_give_their_files() {
        let (file, mode) = parse_line("-rw-r--r--    1 1000     1000         1024 Jan 31  2024 notes.txt", false).unwrap();
        assert_eq!((file.name(), file.size(), mode), ("notes.txt", 1024, Some(0o644)));
        let (file, _) = parse_line("drwxr-xr-x    2 1000     1000         4096 Jan 31  2024 my site", false).unwrap();
        assert_eq!((file.name(), kind_of(&file)), ("my site", Kind::Dir));
        let (file, mode) = parse_line("01-31-24  12:00PM       <DIR>          www", false).unwrap();
        assert_eq!((file.name(), kind_of(&file), mode), ("www", Kind::Dir, None));
        let (file, mode) = parse_line("type=file;size=12;modify=20240131120000;UNIX.mode=0640; a; b.txt", true).unwrap();
        assert_eq!((file.name(), file.size(), mode), ("a; b.txt", 12, Some(0o640)));
        assert_eq!(modified_of(&file), Some(1_706_702_400));
        let (_, mode) = parse_line("type=file;size=12;modify=20240131120000; plain.txt", true).unwrap();
        assert_eq!(mode, None);
        // The folder itself, its parent, and the path some servers give for the folder: left out.
        assert!(parse_line("type=cdir;modify=20240131120000; .", true).is_none());
        assert!(parse_line("type=pdir;modify=20240131120000; ..", true).is_none());
        assert!(parse_line("type=cdir;modify=20240131120000; /home/u123", true).is_none());
        assert!(parse_line("total 12", false).is_none());
    }

    #[test]
    fn a_reply_is_said_without_its_code() {
        let e = FtpError::UnexpectedResponse(suppaftp::types::Response::new(Status::FileUnavailable, b"550 No such file or directory\r\n".to_vec()));
        assert_eq!(reply_text(&e), "No such file or directory");
        assert_eq!(status_of(&e), Some(550));
        assert!(!dropped(&e));
        let gone = FtpError::UnexpectedResponse(suppaftp::types::Response::new(Status::NotAvailable, b"421 Timeout.\r\n".to_vec()));
        assert!(dropped(&gone));
    }

    #[test]
    fn a_time_of_mdtm_is_counted_from_1970() {
        assert_eq!(utc_seconds(1970, 1, 1, 0, 0, 0), 0);
        assert_eq!(utc_seconds(2024, 1, 31, 12, 0, 0), 1_706_702_400);
        assert_eq!(utc_seconds(2000, 2, 29, 23, 59, 59), 951_868_799);
    }

    /// An FTP server for the tests that need one: `RAMURE_FTP_TEST` names it as
    /// `user:password@host:port:explicit|implicit|none`. Without it, those tests return at once.
    fn test_target() -> Option<Target> {
        let spec = std::env::var("RAMURE_FTP_TEST").ok()?;
        let read = || {
            let (account, rest) = spec.rsplit_once('@')?;
            let (user, password) = account.split_once(':')?;
            let mut parts = rest.split(':');
            let (host, port, security) = (parts.next()?, parts.next()?.parse().ok()?, parts.next()?);
            let security = match security {
                "explicit" => Security::Explicit,
                "implicit" => Security::Implicit,
                "none" => Security::None,
                _ => return None,
            };
            Some(Target { host: host.into(), port, security, user: user.into(), password: password.into() })
        };
        Some(read().expect("RAMURE_FTP_TEST is user:password@host:port:explicit|implicit|none"))
    }

    #[tokio::test]
    async fn files_go_to_an_ftp_server_and_come_back() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let Some(target) = test_target() else { return };
        // A self-signed certificate is asked about, then trusted for this time.
        let accepted = if target.security.tls() {
            match Ftp::connect(target.clone(), None, None).await {
                Err(ConnectError::Certificate(unverified)) => {
                    assert_eq!(unverified.reason, "selfSigned");
                    assert!(unverified.valid_until.is_some());
                    Some(unverified.fingerprint)
                }
                Ok(_) => None,
                Err(e) => panic!("{e:?}"),
            }
        } else {
            None
        };
        // The certificate is known before any password: none is sent to check it.
        let blank = Target { password: String::new(), ..target.clone() };
        let checked = Ftp::check_certificate(&blank, None, None).await;
        assert_eq!(matches!(checked, Err(ConnectError::Certificate(_))), accepted.is_some(), "{checked:?}");
        assert!(Ftp::check_certificate(&blank, accepted.clone(), None).await.is_ok());
        let wrong = Target { password: "not-it".into(), ..target.clone() };
        assert!(matches!(Ftp::connect(wrong, accepted.clone(), None).await, Err(ConnectError::Auth { .. })));
        let ftp = Ftp::connect(target, accepted, None).await.unwrap();
        let base = paths::remote_join(&ftp.home().await.unwrap(), &format!("ramure-ftp-{}", uuid::Uuid::new_v4()));
        ftp.mkdir(&base).await.unwrap();
        assert_eq!(ftp.resolve(&base).await.unwrap(), base);

        // Written whole, on a connection of its own, while the connection to browse lists.
        let file = paths::remote_join(&base, "notes v2.txt");
        let body = "line one\r\nline two\n".repeat(20_000);
        let mut writer = ftp.writer(&file).await.unwrap();
        writer.write_all(body.as_bytes()).await.unwrap();
        let listing = ftp.list(&base).await.unwrap();
        assert!(listing.entries.is_empty() || listing.entries.iter().all(|e| e.name == "notes v2.txt"));
        writer.shutdown().await.unwrap();
        drop(writer);

        let listing = ftp.list(&base).await.unwrap();
        let entry = listing.entries.iter().find(|e| e.name == "notes v2.txt").unwrap();
        assert_eq!((entry.kind, entry.size), (Kind::File, body.len() as u64));
        assert_eq!(ftp.lstat(&file).await.unwrap().map(|m| m.size), Some(body.len() as u64));
        assert_eq!(ftp.stamp(&file).await.unwrap().map(|stamp| stamp.size), Some(body.len() as u64));

        // Read back byte for byte: binary, not ASCII.
        let mut back = Vec::new();
        ftp.reader(&file).await.unwrap().read_to_end(&mut back).await.unwrap();
        assert_eq!(back, body.as_bytes());
        // The connection of the upload served the download, and waits for the next copy.
        assert_eq!(ftp.spare.lock().unwrap().len(), 1);

        let moved = paths::remote_join(&base, "notes.txt");
        ftp.rename(&file, &moved).await.unwrap();
        assert_eq!(ftp.lstat(&file).await.unwrap(), None);
        ftp.create_file(&file).await.unwrap();
        assert!(ftp.create_file(&file).await.is_err());

        // The server closes a connection that waits: the next action opens another.
        if let Some(wait) = std::env::var("RAMURE_FTP_IDLE").ok().and_then(|s| s.parse().ok()) {
            tokio::time::sleep(Duration::from_secs(wait)).await;
            assert_eq!(ftp.list(&base).await.unwrap().entries.len(), 2);
            assert!(!ftp.is_lost());
        }

        let missing = paths::remote_join(&base, "missing.txt");
        assert!(matches!(ftp.remove_file(&missing).await, Err(FsError::Other { .. })));
        ftp.remove_file(&moved).await.unwrap();
        ftp.remove_file(&file).await.unwrap();
        ftp.remove_dir(&base).await.unwrap();
        ftp.close().await;
    }

    #[test]
    fn the_json_is_frozen() {
        frozen::received("files", "Security", &[Security::Explicit, Security::Implicit, Security::None]);
        let unverified = Unverified {
            fingerprint: "SHA256:AA:BB".into(),
            reason: "selfSigned".into(),
            names: vec!["ftp.example.org".into()],
            detail: "unknown issuer".into(),
            issued_by: "Example".into(),
            valid_from: Some(1_700_000_000),
            valid_until: Some(1_800_000_000),
            previous: Some("SHA256:CC:DD".into()),
        };
        let bare = Unverified { names: vec![], valid_from: None, valid_until: None, previous: None, ..unverified.clone() };
        frozen::sent("files", "ConnectError", &[
            ConnectError::NeedPassword { refused: true },
            ConnectError::Auth { message: "The server refused the password.".into() },
            ConnectError::Certificate(Box::new(unverified.clone())),
            ConnectError::Other { message: "The server does not answer.".into() },
        ]);
        frozen::sent("files", "Unverified", &[unverified, bare]);
    }
}
