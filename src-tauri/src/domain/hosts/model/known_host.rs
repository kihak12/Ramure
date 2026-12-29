//! The key by which a server is recognized.

/// The key a server shows as a connection opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerKey {
    /// `ssh-ed25519`, `rsa-sha2-512`…
    pub algorithm: String,
    /// `SHA256:…`, as OpenSSH shows it: what the user compares.
    pub fingerprint: String,
    /// The key itself, as `known_hosts` writes it: `ssh-ed25519 AAAA…`.
    pub public: String,
}

/// What `known_hosts` says of a server and its key.
#[derive(Debug, PartialEq)]
pub enum Known {
    /// A line for this server holds this key.
    Trusted,
    /// No line holds this key, but line `line` gives another one of the same type.
    Changed { line: usize },
    /// Nothing on this server for this type of key, or no file.
    Unknown,
}
