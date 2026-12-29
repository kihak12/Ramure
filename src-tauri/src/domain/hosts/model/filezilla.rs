//! The sites of a FileZilla export (File, Export) or of its Site Manager (`sitemanager.xml`), as
//! hosts of the book (guidelines, 9.15, "Importing and exporting hosts").
//!
//! An SFTP, FTP or FTPS site becomes a host; one of another protocol (S3, WebDAV) is listed, not
//! imported. A password FileZilla kept in clear (base64) is read, and kept in the system keyring
//! only when the user asks; one it kept encrypted with a master password cannot be read.

use base64::Engine;

use super::hostfile::{Found, plan_key};
use super::store::Host;

/// Where the hosts of a FileZilla export land.
pub const GROUP: &str = "Imported from FileZilla";

/// The text of the child `name` of `node`, trimmed.
fn child<'a>(node: roxmltree::Node<'a, 'a>, name: &str) -> Option<&'a str> {
    node.children().find(|c| c.has_tag_name(name)).and_then(|c| c.text()).map(str::trim).filter(|t| !t.is_empty())
}

/// The "Default remote directory" of a site, which FileZilla writes as the kind of its server, then
/// its prefix and each of its folders after their length in characters: "1 0 4 home 5 alice" is
/// `/home/alice`, "1 0" the root. Only a path of the Unix kind (0, the default, or 1): an FTP server
/// of another kind, DOS or VMS, opens on its own folder.
fn remote_dir(safe: &str) -> Option<String> {
    /// The next part, `length text`, taken from the front of `rest`.
    fn part(rest: &mut &str) -> Option<String> {
        let (length, after) = rest.split_once(' ').unwrap_or((rest, ""));
        let length: usize = length.parse().ok()?;
        let end = after.char_indices().nth(length).map_or(after.len(), |(at, _)| at);
        let text = &after[..end];
        if text.chars().count() != length {
            return None;
        }
        *rest = after[end..].strip_prefix(' ').unwrap_or(&after[end..]);
        Some(text.to_string())
    }
    let (kind, mut rest) = safe.split_once(' ')?;
    if kind != "0" && kind != "1" {
        return None;
    }
    // A prefix is for the paths of VMS and the like: none in a Unix path.
    if !part(&mut rest)?.is_empty() {
        return None;
    }
    let mut folders = Vec::new();
    while !rest.is_empty() {
        folders.push(part(&mut rest)?);
    }
    Some(format!("/{}", folders.join("/")))
}

/// The sites of a FileZilla export, or why it is not one.
pub fn read(text: &str) -> Result<Vec<Found>, String> {
    let not_ours = || "This is not a FileZilla export: in FileZilla, use File, then Export, and choose the file it writes.".to_string();
    let doc = roxmltree::Document::parse(text.trim_start_matches('\u{feff}')).map_err(|_| not_ours())?;
    let root = doc.root_element();
    if !root.has_tag_name("FileZilla3") {
        return Err(not_ours());
    }
    let Some(servers) = root.children().find(|c| c.has_tag_name("Servers")) else {
        return Err(not_ours());
    };
    // Every site, in the order of the file, those of the folders included.
    Ok(servers.descendants().filter(|n| n.has_tag_name("Server")).map(site).collect())
}

/// A site of FileZilla as a host of the book.
fn site(node: roxmltree::Node) -> Found {
    let hostname = child(node, "Host").unwrap_or_default().to_string();
    let alias = child(node, "Name").map(str::to_string).unwrap_or_else(|| hostname.clone());
    let user = child(node, "User").unwrap_or_default().to_string();
    let default_folder = child(node, "RemoteDir").and_then(remote_dir).unwrap_or_default();

    // The numbers of `ServerProtocol` in FileZilla (`src/include/server.h`): 0 is FTP with TLS when
    // the server has it, 1 SFTP, 3 FTP over implicit TLS, 4 over explicit TLS, 6 plain FTP; the
    // others are HTTP and the storage services. 0 comes with explicit TLS: Ramure does not go back
    // to plain FTP on its own.
    let (protocol, encryption) = match child(node, "Protocol").unwrap_or("0") {
        "1" => ("ssh", ""),
        "0" | "4" => ("ftp", "explicit"),
        "3" => ("ftp", "implicit"),
        "6" => ("ftp", "none"),
        _ => ("", ""),
    };
    let ftp = protocol == "ftp";
    let mut host = Host {
        alias,
        hostname,
        user,
        auth: if ftp { "password" } else { "auto" }.into(),
        group: GROUP.into(),
        default_folder,
        protocol: if ftp { "ftp" } else { "ssh" }.into(),
        ..Host::default()
    };
    if ftp {
        host.encryption = encryption.into();
    }
    host.port = child(node, "Port").and_then(|p| p.parse().ok()).unwrap_or_else(|| super::store::port_of(&host));
    let refused = protocol
        .is_empty()
        .then(|| "This protocol is not supported: Ramure opens SSH, SFTP and FTP.".to_string())
        .or_else(|| host.hostname.is_empty().then(|| "It has no address.".to_string()));

    // How it signs in: 0 anonymous, 1 normal, 2 ask, 3 interactive, 4 account, 5 key file.
    let mut password = None;
    let mut key = None;
    match child(node, "Logontype").unwrap_or("1") {
        "0" if ftp => (host.auth, host.user) = ("anonymous".into(), String::new()),
        // A key is for SSH alone.
        "5" if !ftp => {
            let path = child(node, "Keyfile").unwrap_or_default().to_string();
            host.auth = "keyFile".into();
            host.key_path = path.clone();
            key = plan_key(&path);
        }
        "1" | "4" => {
            host.auth = "password".into();
            let pass = node.children().find(|c| c.has_tag_name("Pass"));
            // A password in clear, written in base64; "crypt" is encrypted by a master password.
            if let Some(pass) = pass.filter(|p| p.attribute("encoding") == Some("base64")) {
                password = pass
                    .text()
                    .and_then(|t| base64::engine::general_purpose::STANDARD.decode(t.trim()).ok())
                    .and_then(|bytes| String::from_utf8(bytes).ok())
                    .filter(|p| !p.is_empty());
            } else if let Some(text) = pass.and_then(|p| p.text()).map(str::trim).filter(|t| !t.is_empty()) {
                if pass.and_then(|p| p.attribute("encoding")).is_none() {
                    password = Some(text.to_string());
                }
            }
        }
        "2" | "3" => host.auth = "password".into(),
        _ => {}
    }
    Found { host, refused, password, key }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPORT: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes" ?>
<FileZilla3 version="3.66.4" platform="windows">
  <Servers>
    <Server>
      <Host>files.example.com</Host>
      <Port>22</Port>
      <Protocol>1</Protocol>
      <Type>0</Type>
      <User>alice</User>
      <RemoteDir>1 0 4 home 5 alice 6 my www</RemoteDir>
      <Pass encoding="base64">czNjcmV0</Pass>
      <Logontype>1</Logontype>
      <Name>Files</Name>
    </Server>
    <Folder expanded="1">Clients
      <Server>
        <Host>ftp.acme.example</Host>
        <Port>21</Port>
        <Protocol>0</Protocol>
        <User>acme</User>
        <Logontype>1</Logontype>
        <Name>Acme FTP</Name>
      </Server>
      <Server>
        <Host>10.0.0.9</Host>
        <Port>2222</Port>
        <Protocol>1</Protocol>
        <User>deploy</User>
        <Logontype>5</Logontype>
        <Keyfile>/nowhere/id_deploy.ppk</Keyfile>
        <Name>Acme web</Name>
      </Server>
      <Server>
        <Host>vault.acme.example</Host>
        <Protocol>1</Protocol>
        <User>ops</User>
        <Pass encoding="crypt" pubkey="abc">xyz</Pass>
        <Logontype>1</Logontype>
        <Name>Vault</Name>
      </Server>
    </Folder>
  </Servers>
</FileZilla3>"#;

    #[test]
    fn the_sftp_and_ftp_sites_become_hosts() {
        let found = read(EXPORT).unwrap();
        assert_eq!(found.len(), 4);
        let files = &found[0];
        assert_eq!((files.host.alias.as_str(), files.host.hostname.as_str(), files.host.port), ("Files", "files.example.com", 22));
        assert_eq!((files.host.user.as_str(), files.host.auth.as_str(), files.host.group.as_str()), ("alice", "password", GROUP));
        assert_eq!(files.password.as_deref(), Some("s3cret"));
        assert_eq!(files.host.default_folder, "/home/alice/my www");
        assert!(files.refused.is_none());
        assert_eq!(found[2].host.default_folder, "");

        let acme = &found[1];
        assert!(acme.refused.is_none());
        assert_eq!((acme.host.protocol.as_str(), acme.host.encryption.as_str(), acme.host.port), ("ftp", "explicit", 21));
        assert_eq!((acme.host.user.as_str(), acme.host.auth.as_str()), ("acme", "password"));

        let web = &found[2];
        assert_eq!((web.host.port, web.host.auth.as_str(), web.host.key_path.as_str()), (2222, "keyFile", "/nowhere/id_deploy.ppk"));
        assert!(matches!(web.key, Some(super::super::hostfile::KeyPlan::Missing { .. })));

        // A password encrypted with a master password cannot be read: it is asked when connecting.
        assert_eq!((found[3].host.auth.as_str(), found[3].password.as_deref()), ("password", None));
    }

    /// The only site of an export, from its elements.
    fn only(site: &str) -> Found {
        read(&format!("<FileZilla3><Servers><Server><Host>ftp.acme.example</Host>{site}</Server></Servers></FileZilla3>")).unwrap().remove(0)
    }

    #[test]
    fn each_protocol_of_filezilla_comes_with_its_encryption() {
        let kind = |number: &str| {
            let found = only(&format!("<Protocol>{number}</Protocol><User>acme</User>"));
            (found.host.protocol, found.host.encryption, found.host.port, found.refused.is_none())
        };
        let ftp = |encryption: &str, port| ("ftp".to_string(), encryption.to_string(), port, true);
        // TLS "if available" never becomes plain FTP on its own.
        assert_eq!(kind("0"), ftp("explicit", 21));
        assert_eq!(kind("4"), ftp("explicit", 21));
        assert_eq!(kind("3"), ftp("implicit", 990));
        assert_eq!(kind("6"), ftp("none", 21));
        let sftp = kind("1");
        assert_eq!((sftp.0.as_str(), sftp.2, sftp.3), ("ssh", 22, true));
        // HTTP, HTTPS, S3, WebDAV.
        for other in ["2", "5", "7", "9", "x"] {
            let refused = only(&format!("<Protocol>{other}</Protocol>")).refused;
            assert_eq!(refused.as_deref(), Some("This protocol is not supported: Ramure opens SSH, SFTP and FTP."), "protocol {other}");
        }
    }

    #[test]
    fn an_ftp_site_signs_in_with_a_password_or_anonymously() {
        let anonymous = only("<Protocol>6</Protocol><Logontype>0</Logontype><User>anonymous</User>");
        assert_eq!((anonymous.host.auth.as_str(), anonymous.host.user.as_str(), anonymous.password), ("anonymous", "", None));
        let kept = only(r#"<Protocol>4</Protocol><Port>2121</Port><Logontype>1</Logontype><User>u123</User><Pass encoding="base64">czNjcmV0</Pass>"#);
        assert_eq!((kept.host.auth.as_str(), kept.host.port, kept.password.as_deref()), ("password", 2121, Some("s3cret")));
        // A key file has no meaning over FTP: the password is asked.
        let key = only("<Protocol>0</Protocol><Logontype>5</Logontype><User>u123</User><Keyfile>/nowhere/id</Keyfile>");
        assert_eq!((key.host.auth.as_str(), key.host.key_path.as_str(), key.key), ("password", "", None));
    }

    #[test]
    fn the_default_remote_directory_is_read_from_its_lengths() {
        assert_eq!(remote_dir("1 0 4 home 5 alice").as_deref(), Some("/home/alice"));
        assert_eq!(remote_dir("1 0").as_deref(), Some("/"));
        assert_eq!(remote_dir("0 0 3 srv 9 my  files").as_deref(), Some("/srv/my  files"));
        assert_eq!(remote_dir("1 0 7 données").as_deref(), Some("/données"));
        // Another kind of server, a prefix, a length that does not match: none.
        assert_eq!(remote_dir("8 0 5 Users"), None);
        assert_eq!(remote_dir("2 5 DISK1 4 home"), None);
        assert_eq!(remote_dir("1 0 9 home"), None);
        assert_eq!(remote_dir("1 0 x home"), None);
        assert_eq!(remote_dir("/home/alice"), None);
    }

    #[test]
    fn another_file_is_not_a_filezilla_export() {
        assert!(read("{\"format\":\"ramure-hosts\"}").unwrap_err().starts_with("This is not a FileZilla export"));
        assert!(read("<Other><Servers/></Other>").unwrap_err().starts_with("This is not a FileZilla export"));
    }
}
