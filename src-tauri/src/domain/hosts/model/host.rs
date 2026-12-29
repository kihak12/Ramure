//! A host of the book and its tunnels (guidelines, 9.15 and 9.21).

use serde::{Deserialize, Serialize};

/// The kind of a tunnel, named after the flags of `ssh`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TunnelKind {
    /// `-L`: a port of this machine reaches a host and a port as the server sees them.
    #[default]
    Local,
    /// `-R`: a port of the server reaches a host and a port as this machine sees them.
    Remote,
    /// `-D`: a port of this machine is a SOCKS5 proxy that goes out through the server.
    Socks,
}

/// A tunnel of a host, kept in the book with it (guidelines, 9.15 and 9.21).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Tunnel {
    /// Made by the interface.
    pub id: String,
    /// Empty for none: the interface shows the summary instead.
    pub name: String,
    pub kind: TunnelKind,
    /// Where it listens: this machine for a local forward and a SOCKS proxy, the server for a
    /// remote forward.
    pub listen_port: u16,
    /// As seen from the other side: the server for a local forward, this machine for a remote
    /// one. Empty for a SOCKS proxy.
    pub target_host: String,
    /// 0 for a SOCKS proxy.
    pub target_port: u16,
    /// “Let other machines connect”: listen on every interface, not on localhost only.
    pub bind_any: bool,
    /// “Start with the session”.
    pub autostart: bool,
}

impl Default for Tunnel {
    fn default() -> Self {
        Tunnel {
            id: String::new(),
            name: String::new(),
            kind: TunnelKind::Local,
            listen_port: 0,
            target_host: String::new(),
            target_port: 0,
            bind_any: false,
            // Checked at first in the form.
            autostart: true,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Host {
    /// Empty for a host that is not saved yet.
    pub id: String,
    pub alias: String,
    pub hostname: String,
    pub port: u16,
    pub user: String,
    /// `ssh`, or `ftp` for a host that has no SSH: no terminal, its files only (guidelines, 9.21).
    pub protocol: String,
    /// For FTP: `explicit` (TLS on port 21), `implicit` (TLS from the start, port 990) or `none`.
    pub encryption: String,
    /// SSH: `auto` (agent, then default keys), `keyFile` or `password`. FTP: `password` or
    /// `anonymous`.
    pub auth: String,
    pub key_path: String,
    pub group: String,
    pub tags: Vec<String>,
    /// Index of the color in the palette of the interface, or empty.
    pub color: String,
    pub startup_command: String,
    /// The folder a pane of the Files module opens it on, when it chooses it: empty for the home
    /// folder (guidelines, 9.21 and 9.24). Kept in the column `sftp_remote_dir`.
    pub default_folder: String,
    /// The host goes through a bastion: imported, but it cannot be connected to yet.
    pub proxy_jump: bool,
    /// Every session of this host records its log.
    #[serde(default)]
    pub log_sessions: bool,
    /// The tunnels that start with its sessions, unless “Start with the session” is unchecked.
    pub tunnels: Vec<Tunnel>,
    /// Last modification, in Unix milliseconds.
    pub updated_at: i64,
}

impl Host {
    /// The host as the book keeps it: without the spaces typed around its fields, with the usual
    /// port and the values its protocol knows; or what is missing from it.
    pub fn checked(self) -> Result<Host, String> {
        let mut host = self;
        host.alias = host.alias.trim().to_string();
        host.hostname = host.hostname.trim().to_string();
        host.user = host.user.trim().to_string();
        host.group = host.group.trim().to_string();
        host.tags = host.tags.iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
        host.default_folder = host.default_folder.trim().to_string();
        if host.alias.is_empty() {
            return Err("Enter a name for the host.".into());
        }
        if host.hostname.is_empty() {
            return Err("Enter an address for the host.".into());
        }
        if host.protocol == "ftp" {
            if !["explicit", "implicit", "none"].contains(&host.encryption.as_str()) {
                host.encryption = "explicit".into();
            }
            if host.port == 0 {
                host.port = if host.encryption == "implicit" { 990 } else { 21 };
            }
            if !["password", "anonymous"].contains(&host.auth.as_str()) {
                host.auth = "password".into();
            }
            // What only SSH does: a terminal, keys, tunnels, a bastion.
            host.key_path.clear();
            host.startup_command.clear();
            host.log_sessions = false;
            host.proxy_jump = false;
            host.tunnels.clear();
        } else {
            host.protocol = "ssh".into();
            host.encryption = "explicit".into();
            if host.port == 0 {
                host.port = 22;
            }
            if !["auto", "keyFile", "password"].contains(&host.auth.as_str()) {
                host.auth = "auto".into();
            }
        }
        for tunnel in &mut host.tunnels {
            tunnel.name = tunnel.name.trim().to_string();
            tunnel.target_host = tunnel.target_host.trim().to_string();
        }
        Ok(host)
    }
}

/// The port a host connects to: the one given, or the usual one of its protocol.
pub fn port_of(host: &Host) -> u16 {
    match (host.port, host.protocol.as_str(), host.encryption.as_str()) {
        (0, "ftp", "implicit") => 990,
        (0, "ftp", _) => 21,
        (0, _, _) => 22,
        (port, _, _) => port,
    }
}

/// The address of a host as the interface shows it (guidelines, 9.21): `deploy@10.0.0.9:2222`;
/// for FTP, its protocol first, `ftps://u123@ftp.example.com`, `ftp://…` in clear, and the port
/// only when it is not the usual one.
pub fn shown_address(host: &Host) -> String {
    let (user, hostname, port) = (host.user.trim(), host.hostname.trim(), port_of(host));
    let ftp = host.protocol == "ftp";
    let usual = if !ftp { 22 } else if host.encryption == "implicit" { 990 } else { 21 };
    let user = if ftp && host.auth == "anonymous" { "" } else { user };
    let scheme = match (ftp, host.encryption.as_str()) {
        (false, _) => "",
        (true, "none") => "ftp://",
        (true, _) => "ftps://",
    };
    let at = if user.is_empty() { hostname.to_string() } else { format!("{user}@{hostname}") };
    if port == usual { format!("{scheme}{at}") } else { format!("{scheme}{at}:{port}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(alias: &str) -> Host {
        Host { alias: alias.into(), hostname: format!("{alias}.example.net"), port: 22, ..Host::default() }
    }

    #[test]
    fn a_host_needs_a_name_and_an_address() {
        assert_eq!(Host { alias: "  ".into(), ..host("x") }.checked().unwrap_err(), "Enter a name for the host.");
        assert_eq!(Host { hostname: " ".into(), ..host("x") }.checked().unwrap_err(), "Enter an address for the host.");
    }

    #[test]
    fn a_host_loses_the_spaces_around_its_fields_and_takes_the_values_it_lacks() {
        let tunnel = Tunnel { name: " database ".into(), target_host: " localhost ".into(), ..Tunnel::default() };
        let typed = Host {
            alias: " vps ".into(),
            hostname: " vps.example.net ".into(),
            user: " deploy ".into(),
            group: " Servers ".into(),
            tags: vec![" prod ".into(), "".into(), "web".into()],
            default_folder: "  /var/www ".into(),
            auth: "anything".into(),
            tunnels: vec![tunnel.clone()],
            ..Host::default()
        };
        let checked = typed.checked().unwrap();
        assert_eq!(
            checked,
            Host {
                alias: "vps".into(),
                hostname: "vps.example.net".into(),
                user: "deploy".into(),
                group: "Servers".into(),
                tags: vec!["prod".into(), "web".into()],
                default_folder: "/var/www".into(),
                auth: "auto".into(),
                protocol: "ssh".into(),
                encryption: "explicit".into(),
                port: 22,
                tunnels: vec![Tunnel { name: "database".into(), target_host: "localhost".into(), ..tunnel }],
                ..Host::default()
            }
        );
        // Checked again, it does not change.
        assert_eq!(checked.clone().checked(), Ok(checked));
    }

    #[test]
    fn an_ftp_host_keeps_only_what_ftp_does() {
        let site = Host {
                protocol: "ftp".into(),
                encryption: "implicit".into(),
                auth: "keyFile".into(),
                key_path: "~/.ssh/id_ed25519".into(),
                startup_command: "cd /srv".into(),
                tunnels: vec![Tunnel::default()],
                port: 0,
                ..host("site")
            }
            .checked()
            .unwrap();
        assert_eq!((site.port, site.auth.as_str(), site.key_path.as_str(), site.startup_command.as_str()), (990, "password", "", ""));
        assert!(site.tunnels.is_empty());
        assert_eq!(site.encryption, "implicit");
        // A protocol it does not know is SSH.
        let odd = Host { protocol: "gopher".into(), port: 0, ..host("odd") }.checked().unwrap();
        assert_eq!((odd.protocol.as_str(), odd.port), ("ssh", 22));
    }

    #[test]
    fn the_address_shown_has_a_scheme_for_ftp_and_a_port_only_when_it_is_not_the_usual_one() {
        let server = Host { user: "deploy".into(), hostname: " 10.0.0.9 ".into(), port: 22, protocol: "ssh".into(), ..Host::default() };
        assert_eq!(shown_address(&server), "deploy@10.0.0.9");
        assert_eq!(shown_address(&Host { port: 2222, ..server.clone() }), "deploy@10.0.0.9:2222");
        // Without a port, the usual one of the protocol.
        assert_eq!(port_of(&Host { port: 0, ..server }), 22);
        let site = Host { hostname: "site.example.net".into(), protocol: "ftp".into(), encryption: "implicit".into(), auth: "password".into(), ..Host::default() };
        assert_eq!(port_of(&site), 990);
        assert_eq!(port_of(&Host { encryption: "explicit".into(), ..site.clone() }), 21);
        assert_eq!(shown_address(&Host { user: "u123".into(), ..site.clone() }), "ftps://u123@site.example.net");
        assert_eq!(shown_address(&Host { encryption: "none".into(), port: 2121, user: "u123".into(), ..site.clone() }), "ftp://u123@site.example.net:2121");
        assert_eq!(shown_address(&Host { auth: "anonymous".into(), user: "anonymous".into(), ..site.clone() }), "ftps://site.example.net");
    }

    #[test]
    fn a_host_and_its_tunnels_keep_their_shape_in_json() {
        let tunnel = Tunnel {
            id: "t2".into(),
            kind: TunnelKind::Remote,
            listen_port: 8080,
            target_host: "localhost".into(),
            target_port: 3000,
            bind_any: true,
            autostart: false,
            ..Tunnel::default()
        };
        let saved = Host { alias: "vps".into(), hostname: "vps.example.net".into(), port: 22, tunnels: vec![tunnel], ..Host::default() };

        // The shape the interface sends and reads.
        let json = serde_json::to_value(&saved.tunnels[0]).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "id": "t2", "name": "", "kind": "remote", "listenPort": 8080, "targetHost": "localhost",
                "targetPort": 3000, "bindAny": true, "autostart": false,
            })
        );
        let back: Host = serde_json::from_value(serde_json::to_value(&saved).unwrap()).unwrap();
        assert_eq!(back, saved);

        // Every field has a default: a host sent without tunnels has none, a tunnel without its
        // options starts with the session.
        let bare: Host = serde_json::from_str(r#"{"alias": "x", "hostname": "y"}"#).unwrap();
        assert!(bare.tunnels.is_empty());
        let socks: Tunnel = serde_json::from_str(r#"{"id": "s", "kind": "socks", "listenPort": 1080}"#).unwrap();
        assert_eq!(socks, Tunnel { id: "s".into(), kind: TunnelKind::Socks, listen_port: 1080, ..Tunnel::default() });
        assert!(socks.autostart && !socks.bind_any);
    }
}
