//! The tunnels of a session: where each one is, what it needs to start, and what is said of it.
//!
//! They belong to a group, the stable key of a tab, which outlives a connection: a reconnection
//! opens another one in the same group.

use std::io;

use serde::Serialize;

use crate::hosts::model::host::{Tunnel, TunnelKind};

/// Where a tunnel is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Starting,
    Listening,
    /// The group has no connection: it is being reestablished.
    Waiting,
    Stopped,
    Failed,
}

/// The last connection the other side refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastFailure {
    pub message: String,
    /// In milliseconds since the epoch.
    pub at: i64,
}

/// The payload of the `tunnel-state` event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TunnelState {
    pub group: String,
    pub id: String,
    pub state: Phase,
    /// Open connections through the tunnel.
    pub connections: u32,
    /// When `failed`: why, and what to do.
    pub error: Option<String>,
    pub last_failure: Option<LastFailure>,
}

// The messages the guidelines quote (9.15).

pub fn in_use_here(port: u16) -> String {
    format!("Port {port} is already in use on this machine. Change the local port, or stop the program that uses it.")
}

pub fn in_use_by(port: u16, owner: &str) -> String {
    if owner.is_empty() {
        format!("Port {port} is already in use by the tunnel of another session. Change the local port, or stop that tunnel.")
    } else {
        format!("Port {port} is already in use by the tunnel of {owner}. Change the local port, or stop that tunnel.")
    }
}

const NEEDS_ADMINISTRATOR: &str = "Ports under 1024 need administrator rights on this machine.";

pub fn refused_by_server(port: u16) -> String {
    format!("The server refused to listen on port {port}. It may be in use, or its SSH settings may not allow it.")
}

/// `host:port`, with an IPv6 address in brackets.
fn address(host: &str, port: u16) -> String {
    if host.contains(':') { format!("[{host}]:{port}") } else { format!("{host}:{port}") }
}

pub fn nothing_on_server(host: &str, port: u16) -> String {
    format!("Last connection refused: nothing answers at {} on the server.", address(host, port))
}

pub fn nothing_here(host: &str, port: u16) -> String {
    format!("Last connection refused: nothing answers at {} on this machine.", address(host, port))
}

/// What a failure to listen on `port` of this machine says. `tunnel`: the owner of the tunnel of
/// Ramure that holds the port, if one does.
pub fn bind_message(port: u16, error: &io::Error, tunnel: Option<&str>) -> String {
    match error.kind() {
        io::ErrorKind::AddrInUse => match tunnel {
            Some(owner) => in_use_by(port, owner),
            None => in_use_here(port),
        },
        io::ErrorKind::PermissionDenied if port < 1024 => NEEDS_ADMINISTRATOR.to_string(),
        _ => format!("Port {port} could not be opened: {error}"),
    }
}

/// A malformed call: the interface checks these before it calls.
pub fn check(group: &str, tunnel: &Tunnel) -> Result<(), String> {
    if group.is_empty() || tunnel.id.is_empty() {
        return Err("This tunnel belongs to no session, or has no identifier: it was not started. Remove it, then add it again.".into());
    }
    if tunnel.listen_port == 0 {
        return Err("Choose a port from 1 to 65535 for the tunnel to listen on.".into());
    }
    if tunnel.kind != TunnelKind::Socks {
        if tunnel.target_host.trim().is_empty() {
            return Err("Enter the host the tunnel reaches.".into());
        }
        if tunnel.target_port == 0 {
            return Err("Choose a port from 1 to 65535 for the tunnel to reach.".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(id: &str, listen_port: u16, target_port: u16) -> Tunnel {
        Tunnel {
            id: id.into(),
            kind: TunnelKind::Local,
            listen_port,
            target_host: "127.0.0.1".into(),
            target_port,
            ..Tunnel::default()
        }
    }

    fn remote(id: &str, listen_port: u16, target_port: u16) -> Tunnel {
        Tunnel { kind: TunnelKind::Remote, ..local(id, listen_port, target_port) }
    }

    fn socks_proxy(id: &str, listen_port: u16) -> Tunnel {
        Tunnel { id: id.into(), kind: TunnelKind::Socks, listen_port, ..Tunnel::default() }
    }

    #[test]
    fn the_messages_say_what_happened_and_what_to_do() {
        let in_use = io::Error::from(io::ErrorKind::AddrInUse);
        assert_eq!(
            bind_message(5433, &in_use, None),
            "Port 5433 is already in use on this machine. Change the local port, or stop the program that uses it."
        );
        assert_eq!(
            bind_message(5433, &in_use, Some("web-staging")),
            "Port 5433 is already in use by the tunnel of web-staging. Change the local port, or stop that tunnel."
        );
        let denied = io::Error::from(io::ErrorKind::PermissionDenied);
        assert_eq!(bind_message(80, &denied, None), "Ports under 1024 need administrator rights on this machine.");
        // Any other refusal is said in the words of the system.
        let other = io::Error::new(io::ErrorKind::AddrNotAvailable, "Cannot assign requested address");
        assert_eq!(bind_message(5433, &other, None), "Port 5433 could not be opened: Cannot assign requested address");
        assert_eq!(bind_message(5433, &denied, None), "Port 5433 could not be opened: permission denied");

        assert_eq!(
            refused_by_server(8080),
            "The server refused to listen on port 8080. It may be in use, or its SSH settings may not allow it."
        );
        assert_eq!(
            nothing_on_server("localhost", 5432),
            "Last connection refused: nothing answers at localhost:5432 on the server."
        );
        assert_eq!(nothing_here("localhost", 3000), "Last connection refused: nothing answers at localhost:3000 on this machine.");
        assert_eq!(nothing_on_server("::1", 5432), "Last connection refused: nothing answers at [::1]:5432 on the server.");
    }

    #[test]
    fn a_malformed_call_is_an_error() {
        assert!(check("g", &local("t", 5433, 5432)).is_ok());
        assert!(check("g", &socks_proxy("t", 1080)).is_ok());
        assert!(check("", &local("t", 5433, 5432)).is_err());
        assert!(check("g", &local("", 5433, 5432)).is_err());
        assert!(check("g", &local("t", 0, 5432)).is_err());
        assert!(check("g", &local("t", 5433, 0)).is_err());
        assert!(check("g", &Tunnel { target_host: " ".into(), ..remote("t", 8080, 3000) }).is_err());
    }

    #[test]
    fn the_event_has_the_shape_of_the_contract() {
        let state = TunnelState {
            group: "g".into(),
            id: "t".into(),
            state: Phase::Waiting,
            connections: 2,
            error: None,
            last_failure: Some(LastFailure { message: "m".into(), at: 1 }),
        };
        assert_eq!(
            serde_json::to_value(&state).unwrap(),
            serde_json::json!({
                "group": "g", "id": "t", "state": "waiting", "connections": 2, "error": null,
                "lastFailure": { "message": "m", "at": 1 },
            })
        );
    }
}
