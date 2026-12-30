//! The web address of an instance.

use std::fmt;

/// An address, written one way: two writings of it name the same instance, its token and its
/// certificate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    secure: bool,
    host: String,
    /// None for the usual one.
    port: Option<u16>,
    /// Empty, or `/gitlab`: an instance may live under a path.
    path: String,
}

const NOT_AN_ADDRESS: &str = "This is not a web address. Enter one such as https://git.example.com.";

impl Address {
    /// Reads what was typed or pasted. Without `http://` or `https://`, it is `https://`: a token
    /// only travels in clear when that was asked for. The error says what to do, and never repeats
    /// what was typed: a password may be in it.
    pub fn read(typed: &str) -> Result<Address, String> {
        let typed = typed.trim();
        if typed.is_empty() {
            return Err("Enter the address of the instance.".into());
        }
        let (secure, rest) = match typed.split_once("://") {
            None => (true, typed),
            Some((scheme, rest)) if scheme.eq_ignore_ascii_case("https") => (true, rest),
            Some((scheme, rest)) if scheme.eq_ignore_ascii_case("http") => (false, rest),
            Some(_) => return Err(NOT_AN_ADDRESS.into()),
        };
        // A page copied from the browser may end with these: they name no instance.
        let rest = rest.split(['?', '#']).next().unwrap_or_default();
        let (server, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        if server.contains('@') {
            return Err("Leave the user and the password out of the address: only the token signs in.".into());
        }
        // An IPv6 address holds colons, between brackets.
        let (host, port) = match server.rfind(':') {
            Some(at) if !server.ends_with(']') => (&server[..at], Some(server[at + 1..].parse().map_err(|_| NOT_AN_ADDRESS)?)),
            _ => (server, None),
        };
        let path = path.trim_end_matches('/');
        if !is_host(host) || port == Some(0) || path.chars().any(|c| c.is_whitespace() || c.is_control() || c == '\\') {
            return Err(NOT_AN_ADDRESS.into());
        }
        let port = port.filter(|port| *port != usual_port(secure));
        Ok(Address { secure, host: host.to_lowercase(), port, path: path.into() })
    }

    /// The connection is encrypted, and its certificate checked.
    pub fn secure(&self) -> bool {
        self.secure
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn port(&self) -> u16 {
        self.port.unwrap_or(usual_port(self.secure))
    }

    /// Both are on the same server, which has one certificate.
    pub fn shares_server(&self, other: &Address) -> bool {
        (self.secure, &self.host, self.port()) == (other.secure, &other.host, other.port())
    }
}

/// `https://example.com:8443/gitlab`, with nothing that goes without saying.
impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}://{}", if self.secure { "https" } else { "http" }, self.host)?;
        if let Some(port) = self.port {
            write!(f, ":{port}")?;
        }
        f.write_str(&self.path)
    }
}

fn usual_port(secure: bool) -> u16 {
    if secure { 443 } else { 80 }
}

fn is_host(host: &str) -> bool {
    match host.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
        Some(ip) => ip.contains(':') && ip.chars().all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.'),
        None => host.chars().any(char::is_alphanumeric) && host.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_')),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_written_one_way() {
        for (typed, read) in [
            ("https://git.example.com", "https://git.example.com"),
            (" https://git.example.com/ ", "https://git.example.com"),
            ("HTTPS://Git.Example.com:443", "https://git.example.com"),
            // Encrypted, unless the user says otherwise.
            ("git.example.com", "https://git.example.com"),
            ("git.example.com:8443/gitlab/", "https://git.example.com:8443/gitlab"),
            ("http://git.example.com:80", "http://git.example.com"),
            ("http://git.example.com:443", "http://git.example.com:443"),
            // The case of a path matters.
            ("https://example.com/GitLab", "https://example.com/GitLab"),
            ("https://git.example.com/?nav=home#top", "https://git.example.com"),
            ("localhost:8080", "https://localhost:8080"),
            ("http://[2001:DB8::7]:8080/git", "http://[2001:db8::7]:8080/git"),
            ("https://[::1]", "https://[::1]"),
        ] {
            assert_eq!(Address::read(typed).map(|address| address.to_string()).as_deref(), Ok(read), "{typed}");
        }
    }

    #[test]
    fn what_is_not_an_address_is_refused_without_being_repeated() {
        for typed in ["ssh://git.example.com", "https://", "https:///gitlab", "git example", "git.example.com:port", "git.example.com:0", "https://a.b/c d", "mailto:ada", "[git]", "-"] {
            assert_eq!(Address::read(typed), Err(NOT_AN_ADDRESS.to_string()), "{typed}");
        }
        assert_eq!(Address::read("  ").unwrap_err(), "Enter the address of the instance.");
        for typed in ["https://ada:s3cret@git.example.com", "git@git.example.com:shop/app.git"] {
            let error = Address::read(typed).unwrap_err();
            assert_eq!(error, "Leave the user and the password out of the address: only the token signs in.");
        }
    }

    #[test]
    fn a_server_is_a_host_a_port_and_whether_it_is_encrypted() {
        let read = |typed| Address::read(typed).unwrap();
        let one = read("https://example.com/gitlab");
        assert_eq!((one.host(), one.port(), one.secure()), ("example.com", 443, true));
        assert!(one.shares_server(&read("https://example.com:443/other")));
        assert!(!one.shares_server(&read("https://example.com:8443/gitlab")));
        assert!(!one.shares_server(&read("http://example.com:443/gitlab")));
    }
}
