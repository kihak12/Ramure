//! GitLab, over its REST API, version 4: https://docs.gitlab.com/api/rest/.
//!
//! The token goes in a header to the address of the instance, and nowhere else: no redirect is
//! followed, and it is only sent once the address has answered as a GitLab does. No message holds it.

use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use ramure_domain::forge::model::address::Address;
use ramure_domain::forge::model::connection::{ForgeError, Identity};
use ramure_domain::forge::ports::secondary::{Access, Forge};
use ramure_domain::hosts::model::certificate::Unverified;
use ramure_domain::hosts::ports::secondary::TrustCertificate;
use reqwest::header::LOCATION;
use reqwest::redirect::Policy;
use reqwest::{Client, Response, StatusCode, Url};
use serde_json::Value;

/// What says which certificate a connection refused last.
type Refused = Box<dyn Fn() -> Option<Unverified> + Send + Sync>;

/// Makes the configuration of TLS for a server, which trusts what it is told to trust.
pub type Tls = fn(TrustCertificate) -> Result<(Arc<rustls::ClientConfig>, Refused), String>;

/// How long a server has to accept a connection, and to answer a request.
const REACH: Duration = Duration::from_secs(15);
const ANSWER: Duration = Duration::from_secs(30);
/// An answer of the API is far shorter: another server may send anything.
const LONGEST: usize = 1 << 20;

/// The scope that reads everything the API gives, and changes nothing.
const SCOPE: &str = "read_api";
/// Those that allow it: `api` also writes, and the permissions of a `granular` token are not in its
/// scopes.
const ENOUGH: [&str; 3] = [SCOPE, "api", "granular"];

pub struct GitLab {
    pub tls: Tls,
}

#[async_trait]
impl Forge for GitLab {
    fn token_page(&self, address: &Address) -> String {
        format!("{address}/-/user_settings/personal_access_tokens?name=Ramure&scopes={SCOPE}")
    }

    async fn identify(&self, access: &Access, trusts: TrustCertificate) -> Result<Identity, ForgeError> {
        let (config, refused) = (self.tls)(trusts).map_err(ForgeError::other)?;
        let client = Client::builder()
            .tls_backend_preconfigured(Arc::unwrap_or_clone(config))
            .redirect(Policy::none())
            .http1_only()
            .connect_timeout(REACH)
            .timeout(ANSWER)
            .user_agent("Ramure")
            .build()
            .map_err(|e| ForgeError::other(format!("The connection could not be prepared. Restart Ramure, then try again. ({})", reason(&e))))?;
        let session = Session { client, access, refused };
        session.is_gitlab().await?;
        let user = session.read("user").await?;
        session.allows_enough().await?;
        let version = session.read("version").await?;
        let text = |value: &Value, name: &str| value[name].as_str().map(String::from).ok_or_else(|| not_gitlab(&access.address));
        Ok(Identity { username: text(&user, "username")?, name: text(&user, "name")?, version: text(&version, "version")? })
    }
}

/// What a request got: its status, and its JSON when it is some.
struct Answer {
    status: StatusCode,
    json: Option<Value>,
}

impl Answer {
    /// A field of the JSON of a refusal; empty without one.
    fn says(&self, name: &str) -> &str {
        self.json.as_ref().and_then(|json| json[name].as_str()).unwrap_or_default()
    }
}

/// The requests to one instance.
struct Session<'a> {
    client: Client,
    access: &'a Access,
    refused: Refused,
}

impl Session<'_> {
    /// Asks for `path` of the API, with the token or without it.
    async fn ask(&self, path: &str, signed: bool) -> Result<Answer, ForgeError> {
        let address = &self.access.address;
        let mut request = self.client.get(format!("{address}/api/v4/{path}"));
        if signed {
            request = request.bearer_auth(&self.access.token);
        }
        let mut response = request.send().await.map_err(|e| self.failed(&e))?;
        let status = response.status();
        if status.is_redirection() {
            return Err(ForgeError::address(sent_elsewhere(&response, path)));
        }
        let mut body = Vec::new();
        while let Some(part) = response.chunk().await.map_err(|e| self.failed(&e))? {
            body.extend_from_slice(&part);
            if body.len() > LONGEST {
                return Err(not_gitlab(address));
            }
        }
        Ok(Answer { status, json: serde_json::from_slice::<Value>(&body).ok().filter(Value::is_object) })
    }

    /// Why no answer came.
    fn failed(&self, error: &reqwest::Error) -> ForgeError {
        if let Some(certificate) = (self.refused)() {
            return ForgeError::Certificate(Box::new(certificate));
        }
        let address = &self.access.address;
        ForgeError::address(if error.is_timeout() {
            format!("{address} does not answer. Check the address, and that this machine reaches the server, through a VPN if it takes one.")
        } else if error.is_builder() {
            format!("{address} is not an address that can be reached. Check it.")
        } else {
            format!("{address} could not be reached: {}. Check the address, and that this machine reaches the server, through a VPN if it takes one.", reason(error))
        })
    }

    /// Checks that a GitLab answers, before it is given the token: without one, it refuses in JSON.
    async fn is_gitlab(&self) -> Result<(), ForgeError> {
        let answer = self.ask("version", false).await?;
        match answer.status {
            StatusCode::OK | StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN if answer.json.is_some() => Ok(()),
            StatusCode::TOO_MANY_REQUESTS => Err(self.refusal(&answer)),
            status if status.is_server_error() => Err(self.refusal(&answer)),
            _ => Err(not_gitlab(&self.access.address)),
        }
    }

    async fn read(&self, path: &str) -> Result<Value, ForgeError> {
        let answer = self.ask(path, true).await?;
        if answer.status != StatusCode::OK {
            return Err(self.refusal(&answer));
        }
        answer.json.ok_or_else(|| not_gitlab(&self.access.address))
    }

    /// Checks the scopes of the token: `read_user` alone reads the account and the version, and would
    /// be refused at the first merge request. An instance that cannot say (before GitLab 15.5), or a
    /// token of another kind, is not asked more.
    async fn allows_enough(&self) -> Result<(), ForgeError> {
        let answer = self.ask("personal_access_tokens/self", true).await?;
        match (answer.status, answer.json.as_ref().and_then(|json| json["scopes"].as_array())) {
            (StatusCode::OK, Some(scopes)) if !scopes.iter().filter_map(Value::as_str).any(|scope| ENOUGH.contains(&scope)) => Err(without_scope()),
            (StatusCode::OK | StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND, _) => Ok(()),
            _ => Err(self.refusal(&answer)),
        }
    }

    /// Why an answer is a refusal, and what to do.
    fn refusal(&self, answer: &Answer) -> ForgeError {
        let status = answer.status;
        if status == StatusCode::UNAUTHORIZED {
            let why = answer.says("error_description").to_lowercase();
            return ForgeError::token(if why.contains("expired") {
                "This token has expired. Make another one on GitLab."
            } else if why.contains("revoked") {
                "This token was revoked. Make another one on GitLab."
            } else {
                "GitLab does not know this token. Check that it was copied whole, or make another one."
            });
        }
        if status == StatusCode::FORBIDDEN {
            if answer.says("error").starts_with("insufficient_") {
                return without_scope();
            }
            // What GitLab says may repeat what it received: never with the token.
            let said = answer.says("message").trim_start_matches("403 Forbidden").trim_start_matches([' ', '-']).trim_end_matches('.');
            let said = if said.is_empty() || said.contains(&self.access.token) { "it gives no reason" } else { said };
            return ForgeError::other(format!("GitLab refused to answer: {said}. Sign in to it in your browser to see what it asks."));
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            return ForgeError::other("GitLab received too many requests. Wait a minute, then try again.");
        }
        if status.is_server_error() {
            return ForgeError::other(format!("The server answers with an error ({}). Try again in a while, or ask who runs it.", status.as_u16()));
        }
        not_gitlab(&self.access.address)
    }
}

fn not_gitlab(address: &Address) -> ForgeError {
    ForgeError::address(format!("No GitLab answers at {address}. Enter the address of its home page, with its path if it has one."))
}

fn without_scope() -> ForgeError {
    ForgeError::token(format!("This token does not have the scope {SCOPE}. Make another one with it: “Open token page” checks it for you."))
}

/// Where the server sends to instead of answering. Only the server of the other address is named: the
/// rest may hold anything.
fn sent_elsewhere(response: &Response, path: &str) -> String {
    let location = response.headers().get(LOCATION).and_then(|to| to.to_str().ok()).and_then(|to| response.url().join(to).ok());
    let Some(location) = location else { return "The server sends to another address, which it does not give. Check the address.".into() };
    match location.as_str().strip_suffix(&format!("/api/v4/{path}")) {
        Some(home) => format!("This address moved to {home}. Enter that one."),
        None => format!("The server sends to {} instead of answering: another sign-in stands before GitLab, and a token does not open it. Ask who runs it whether its API can be reached without that sign-in.", origin(&location)),
    }
}

fn origin(url: &Url) -> String {
    url.origin().ascii_serialization()
}

/// The first cause of an error, which is what tells the user something: "Connection refused", not
/// "error sending request".
fn reason(error: &reqwest::Error) -> String {
    let mut cause: &dyn Error = error;
    while let Some(deeper) = cause.source() {
        cause = deeper;
    }
    cause.to_string().trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secondary::tls;
    use std::sync::Mutex;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    const REFUSED: (&str, &str) = ("401 Unauthorized", r#"{"message":"401 Unauthorized"}"#);
    const ADA: (&str, &str) = ("200 OK", r#"{"id":7,"username":"ada","name":"Ada Lovelace","state":"active"}"#);
    const VERSION: (&str, &str) = ("200 OK", r#"{"version":"18.5.0-ee","revision":"abc","enterprise":true}"#);
    const READS: (&str, &str) = ("200 OK", r#"{"name":"Ramure","scopes":["read_api"]}"#);

    /// The requests a server received: its path, and the token that came with it.
    type Received = Arc<Mutex<Vec<(String, Option<String>)>>>;

    /// A server that answers what `answer` says to a path, with a token or without: a status, its
    /// headers after it if there are some, and a body.
    async fn server(answer: impl Fn(&str, bool) -> (String, String) + Send + Sync + 'static) -> (String, Received) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let received = Received::default();
        let (answer, log) = (Arc::new(answer), received.clone());
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let (answer, log) = (answer.clone(), log.clone());
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    while !request.ends_with(b"\r\n\r\n") {
                        let Ok(byte) = stream.read_u8().await else { return };
                        request.push(byte);
                        // The greeting of TLS, which this server does not speak: it hangs up.
                        if request[0] == 0x16 {
                            return;
                        }
                    }
                    let request = String::from_utf8(request).unwrap();
                    let path = request.split(' ').nth(1).unwrap().to_string();
                    let token = request.lines().find_map(|line| line.strip_prefix("authorization: Bearer ")).map(String::from);
                    let (status, body) = answer(&path, token.is_some());
                    log.lock().unwrap().push((path, token));
                    let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = stream.write_all((head + &body).as_bytes()).await;
                });
            }
        });
        (address, received)
    }

    /// A GitLab where Ada's token gets these answers.
    async fn gitlab(user: (&'static str, &'static str), token: (&'static str, &'static str)) -> (String, Received) {
        server(move |path, signed| {
            let (status, body) = match path {
                _ if !signed => REFUSED,
                "/gitlab/api/v4/user" => user,
                "/gitlab/api/v4/personal_access_tokens/self" => token,
                "/gitlab/api/v4/version" => VERSION,
                _ => ("404 Not Found", r#"{"error":"404 Not Found"}"#),
            };
            (status.into(), body.into())
        })
        .await
    }

    async fn identify(address: &str) -> Result<Identity, ForgeError> {
        let access = Access { address: Address::read(address).unwrap(), token: "glpat-secret".into() };
        let found = GitLab { tls: tls::trusting }.identify(&access, Box::new(|_| false)).await;
        assert!(!format!("{found:?}").contains("glpat-secret"), "a message holds the token");
        found
    }

    /// The message of a refusal, with what it is about.
    async fn refusal(address: &str) -> (&'static str, String) {
        match identify(address).await.unwrap_err() {
            ForgeError::Address { message } => ("address", message),
            ForgeError::Token { message } => ("token", message),
            ForgeError::Other { message } => ("other", message),
            e => panic!("{e:?}"),
        }
    }

    #[test]
    fn the_token_page_is_filled_in() {
        let page = GitLab { tls: tls::trusting }.token_page(&Address::read("example.com/gitlab").unwrap());
        assert_eq!(page, "https://example.com/gitlab/-/user_settings/personal_access_tokens?name=Ramure&scopes=read_api");
    }

    #[tokio::test]
    async fn an_instance_says_who_the_token_belongs_to() {
        let (address, received) = gitlab(ADA, READS).await;
        let ada = Identity { username: "ada".into(), name: "Ada Lovelace".into(), version: "18.5.0-ee".into() };
        assert_eq!(identify(&format!("{address}/gitlab")).await, Ok(ada.clone()));
        let received = std::mem::take(&mut *received.lock().unwrap());
        // The first request finds a GitLab: the token goes after it.
        assert_eq!(received[0], ("/gitlab/api/v4/version".into(), None));
        assert_eq!(received.len(), 4);
        assert!(received[1..].iter().all(|(_, token)| token.as_deref() == Some("glpat-secret")));
        // An older instance does not know its tokens; the other scopes that are enough.
        for token in [("404 Not Found", r#"{"error":"404 Not Found"}"#), ("200 OK", r#"{"scopes":["read_user","api"]}"#), ("200 OK", r#"{"scopes":["granular"]}"#)] {
            let (address, _) = gitlab(ADA, token).await;
            assert_eq!(identify(&format!("{address}/gitlab")).await, Ok(ada.clone()), "{token:?}");
        }
    }

    #[tokio::test]
    async fn a_refused_token_says_why() {
        let expired = r#"{"error":"invalid_token","error_description":"Token is expired. You can either do re-authorization or token refresh."}"#;
        let revoked = r#"{"error":"invalid_token","error_description":"Token was revoked. You have to re-authorize from the user."}"#;
        let scope = r#"{"error":"insufficient_scope","error_description":"The request requires higher privileges than provided by the access token.","scope":"api read_api"}"#;
        let blocked = r#"{"message":"403 Forbidden - Your account has been blocked."}"#;
        let echo = r#"{"message":"403 Forbidden - glpat-secret is not welcome"}"#;
        for (user, token, about, said) in [
            (REFUSED, READS, "token", "GitLab does not know this token."),
            (("401 Unauthorized", expired), READS, "token", "This token has expired."),
            (("401 Unauthorized", revoked), READS, "token", "This token was revoked."),
            (("403 Forbidden", scope), READS, "token", "This token does not have the scope read_api."),
            // Enough for the account and the version, not for what comes next.
            (ADA, ("200 OK", r#"{"scopes":["read_user"]}"#), "token", "This token does not have the scope read_api."),
            (("403 Forbidden", blocked), READS, "other", "GitLab refused to answer: Your account has been blocked."),
            (("403 Forbidden", echo), READS, "other", "GitLab refused to answer: it gives no reason."),
            (("429 Too Many Requests", "Retry later"), READS, "other", "GitLab received too many requests."),
            (("502 Bad Gateway", "<html>"), READS, "other", "The server answers with an error (502)."),
        ] {
            let (address, _) = gitlab(user, token).await;
            let (kind, message) = refusal(&format!("{address}/gitlab")).await;
            assert_eq!((kind, message.starts_with(said)), (about, true), "{message}");
        }
    }

    #[tokio::test]
    async fn another_server_never_receives_the_token() {
        // A site, an API that is not that of GitLab, the wrong path of a GitLab, and a wall of HTML.
        for (status, body) in [("200 OK", "<html>"), ("404 Not Found", r#"{"error":"nothing"}"#), ("404 Not Found", "<html>"), ("401 Unauthorized", "<html>")] {
            let (address, received) = server(move |_, _| (status.into(), body.into())).await;
            assert_eq!(refusal(&address).await, ("address", format!("No GitLab answers at {address}. Enter the address of its home page, with its path if it has one.")));
            assert!(received.lock().unwrap().iter().all(|(_, token)| token.is_none()));
        }
    }

    #[tokio::test]
    async fn no_redirect_is_followed() {
        let (other, reached) = gitlab(ADA, READS).await;
        let moved = format!("302 Found\r\nLocation: {other}/gitlab/api/v4/version");
        let (address, _) = server(move |_, _| (moved.clone(), String::new())).await;
        assert_eq!(refusal(&address).await, ("address", format!("This address moved to {other}/gitlab. Enter that one.")));

        let (address, _) = server(|_, _| ("302 Found\r\nLocation: https://sso.example.com/login?back=secret".into(), String::new())).await;
        let (kind, message) = refusal(&address).await;
        assert_eq!(kind, "address");
        assert!(message.starts_with("The server sends to https://sso.example.com instead of answering"), "{message}");

        // Not even once the token is on its way.
        let back = format!("307 Temporary Redirect\r\nLocation: {other}/gitlab/api/v4/user");
        let (address, _) = server(move |_, signed| if signed { (back.clone(), String::new()) } else { (REFUSED.0.into(), REFUSED.1.into()) }).await;
        assert_eq!(refusal(&address).await.0, "address");
        assert!(reached.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_server_that_is_not_there_is_said() {
        let closed = TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap();
        let (kind, message) = refusal(&format!("http://{closed}")).await;
        assert_eq!(kind, "address");
        assert!(message.starts_with(&format!("http://{closed} could not be reached: ")), "{message}");
        // Plain HTTP where TLS is expected.
        let (address, received) = gitlab(ADA, READS).await;
        assert_eq!(refusal(&address.replace("http:", "https:")).await.0, "address");
        assert!(received.lock().unwrap().is_empty());
    }

    /// A GitLab for the test that needs one: `RAMURE_GITLAB_TEST` gives its token and its address, as
    /// `token@https://git.example.com`. Without it, this test returns at once.
    #[tokio::test]
    async fn a_real_instance_is_connected() {
        let Ok(given) = std::env::var("RAMURE_GITLAB_TEST") else { return };
        let (token, address) = given.split_once('@').expect("RAMURE_GITLAB_TEST is token@address");
        let access = Access { address: Address::read(address).unwrap(), token: token.into() };
        let gitlab = GitLab { tls: tls::trusting };
        // A self-signed certificate is asked about, then trusted for this time.
        let found = match gitlab.identify(&access, Box::new(|_| false)).await {
            Err(ForgeError::Certificate(asked)) => {
                assert!(!asked.fingerprint.is_empty() && !asked.reason.is_empty());
                gitlab.identify(&access, Box::new(move |fingerprint| fingerprint == asked.fingerprint)).await
            }
            found => found,
        };
        let found = found.unwrap();
        assert!(!found.username.is_empty() && !found.version.is_empty());
    }
}
