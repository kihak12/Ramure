//! The SSH keys of `~/.ssh`, and the names they may take there.

use std::path::Path;

use serde::Serialize;

/// Keys tried in automatic mode, in the order of OpenSSH.
pub const DEFAULT_KEYS: [&str; 3] = ["id_ed25519", "id_ecdsa", "id_rsa"];

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyInfo {
    pub name: String,
    /// Path of the private key, as it is written in a host: `~/.ssh/id_ed25519`.
    pub path: String,
    /// Full line of the public key, to paste on a server or a Git host.
    pub public: String,
    pub algorithm: String,
    pub fingerprint: String,
    pub comment: String,
    /// The private key is protected by a passphrase.
    pub encrypted: bool,
}

/// A key file name without surprises: no path, no space, no hidden file.
fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

/// The name of a key to generate, as the user typed it.
pub fn name_typed(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if !plain_name(name) {
        return Err("Use only letters, digits, “_”, “-” and “.” in the name of the key.".into());
    }
    Ok(name)
}

/// The name that the private key `source` takes in `~/.ssh`: its own. A PuTTY key, converted,
/// loses its extension: it is no longer a .ppk file.
pub fn name_of(source: &Path) -> Result<&str, String> {
    let file_name = source.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let name = file_name.strip_suffix(".ppk").unwrap_or(file_name);
    if !plain_name(name) {
        return Err("Rename the file before importing it: the name of a key can only contain letters, digits, \
             “_”, “-” and “.”, with no spaces."
            .into());
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_takes_a_plain_name() {
        assert_eq!(name_typed(" id_web-2.old "), Ok("id_web-2.old"));
        for name in ["", " ", ".hidden", "../elsewhere", "a/b", "a\\b", "my key", "clé"] {
            assert!(name_typed(name).unwrap_err().starts_with("Use only letters"), "{name}");
        }
    }

    #[test]
    fn an_imported_key_keeps_its_name_and_a_putty_key_loses_its_extension() {
        assert_eq!(name_of(Path::new("/usb/id_web")), Ok("id_web"));
        assert_eq!(name_of(Path::new("/usb/deploy.pem")), Ok("deploy.pem"));
        assert_eq!(name_of(Path::new("/usb/server.ppk")), Ok("server"));
        for source in ["/usb/my key", "/usb/.ppk", "/"] {
            assert!(name_of(Path::new(source)).unwrap_err().starts_with("Rename the file"), "{source}");
        }
    }
}
