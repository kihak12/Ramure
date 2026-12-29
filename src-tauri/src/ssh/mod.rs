//! Interactive SSH sessions: the terminal, once the user is signed in to the server.
//!
//! Each session lives in a tokio task. The interface talks to it through commands
//! (`ssh_write`, `ssh_resize`, `ssh_close`) and receives the output of the terminal as raw bytes
//! on a Tauri channel.

pub mod socks;
pub mod tunnels;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ramure_domain::sessions::model::sign_in::{Auth, Login, SignedIn, SshError, Trust};
use ramure_domain::sessions::ports::primary::SignIn;
use ramure_domain::sessions::ports::secondary::SshConnection;
use russh::client;
use russh::{ChannelMsg, Disconnect};
use serde::{Deserialize, Serialize};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::mpsc;

use crate::secondary::russh::dialer::Connection;
use tunnels::Tunnels;

enum Cmd {
    Data(Vec<u8>),
    Resize(u32, u32),
    Close,
}

#[derive(Default)]
pub struct SshState {
    sessions: Mutex<HashMap<u32, mpsc::UnboundedSender<Cmd>>>,
    next_id: AtomicU32,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(rename_all = "camelCase")]
pub struct ConnectParams {
    host: String,
    port: u16,
    user: String,
    auth: Auth,
    cols: u32,
    rows: u32,
    /// Fingerprint the user has just accepted for an unknown server.
    accept_fingerprint: Option<String>,
    /// True to add this fingerprint to `known_hosts`; otherwise it is good for this session only.
    #[serde(default)]
    remember_host: bool,
    /// Command sent to the terminal as soon as the shell is ready.
    startup_command: Option<String>,
    /// True to keep the typed secret in the system keyring, once it has worked.
    #[serde(default)]
    remember_secret: bool,
    /// The log to open before the output arrives: the option of the host, or a resumed log.
    #[serde(default)]
    journal: Option<crate::journal::JournalOpen>,
    /// The stable key of the tab: its tunnels outlive a connection. Empty: no tunnels.
    #[serde(default)]
    group: String,
}

/// What testing a host needs: connecting and authenticating, without opening a terminal.
#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(rename_all = "camelCase")]
pub struct TestParams {
    host: String,
    port: u16,
    user: String,
    auth: Auth,
    accept_fingerprint: Option<String>,
    #[serde(default)]
    remember_host: bool,
}

/// Result of a test that succeeded: how the server was recognized and the user authenticated.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tested {
    known_host: bool,
    /// The fingerprint was to be remembered and `known_hosts` could not be written: why.
    learn_failed: Option<String>,
    auth_method: String,
    connect_ms: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Connected {
    id: u32,
    fingerprint: String,
    /// False if the fingerprint was accepted for this session only.
    known_host: bool,
    /// The fingerprint was to be remembered and `known_hosts` could not be written: why.
    learn_failed: Option<String>,
    auth_method: String,
    connect_ms: f64,
    /// The secret was to be kept and the keyring refused it: what the keyring says, without the secret.
    keep_failed: Option<String>,
    /// The requested log could not be opened: why. The session opens all the same.
    journal_failed: Option<String>,
}

/// Why a session ended. Only a lost connection opens again by itself.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Ending {
    /// The user closed the tab or clicked “Disconnect”.
    User,
    /// The server closed the session: `exit`, end of the shell, exit code.
    Exit,
    /// The connection dropped without anyone closing it: network cut, sleep, timed out.
    Lost,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Closed {
    id: u32,
    exit_status: Option<u32>,
    reason: Option<String>,
    ending: Ending,
}

/// Loop of a session: relays the keystrokes to the server and the output to the interface.
async fn pump(
    mut channel: russh::Channel<client::Msg>,
    mut rx: mpsc::UnboundedReceiver<Cmd>,
    on_data: Channel,
    mut startup: Option<String>,
    key: &str,
) -> (Option<u32>, Option<String>, Ending) {
    let mut exit_status = None;
    // The server said the session was ending (exit code, end of stream): it is not lost.
    let mut ended_by_server = false;
    // The startup command is sent once the shell has been quiet for 250 ms, and after 3 s at the latest.
    let quiet = tokio::time::sleep(Duration::from_secs(3));
    tokio::pin!(quiet);

    let (reason, ending) = loop {
        tokio::select! {
            _ = &mut quiet, if startup.is_some() => {
                if let Some(command) = startup.take() {
                    let line = format!("{command}\n");
                    if let Err(e) = channel.data(line.as_bytes()).await {
                        break (Some(e.to_string()), Ending::Lost);
                    }
                }
            }
            cmd = rx.recv() => match cmd {
                Some(Cmd::Data(bytes)) => {
                    if let Err(e) = channel.data(&bytes[..]).await {
                        break (Some(e.to_string()), Ending::Lost);
                    }
                }
                Some(Cmd::Resize(cols, rows)) => {
                    let _ = channel.window_change(cols, rows, 0, 0).await;
                }
                Some(Cmd::Close) | None => {
                    let _ = channel.eof().await;
                    let _ = channel.close().await;
                    break (None, Ending::User);
                }
            },
            msg = channel.wait() => match msg {
                Some(ChannelMsg::Data { data }) => {
                    if startup.is_some() {
                        quiet.as_mut().reset(tokio::time::Instant::now() + Duration::from_millis(250));
                    }
                    crate::journal::feed(key, &data);
                    let _ = on_data.send(InvokeResponseBody::Raw(data.to_vec()));
                }
                Some(ChannelMsg::ExtendedData { data, .. }) => {
                    crate::journal::feed(key, &data);
                    let _ = on_data.send(InvokeResponseBody::Raw(data.to_vec()));
                }
                Some(ChannelMsg::ExitStatus { exit_status: code }) => {
                    exit_status = Some(code);
                    ended_by_server = true;
                }
                Some(ChannelMsg::ExitSignal { .. }) | Some(ChannelMsg::Eof) => ended_by_server = true,
                Some(ChannelMsg::Close) => break (None, Ending::Exit),
                None => break (None, ending_without_close(ended_by_server)),
                _ => {}
            },
        }
    };
    (exit_status, reason, ending)
}

/// The channel fell silent without a close message: the session was ending if the server had said
/// so, otherwise the connection is lost.
fn ending_without_close(ended_by_server: bool) -> Ending {
    if ended_by_server { Ending::Exit } else { Ending::Lost }
}

/// Tests a host: connection, fingerprint and authentication, then disconnects at once.
/// No terminal is opened, nothing is saved, except the fingerprint the user asks to remember.
#[tauri::command]
pub async fn ssh_test(ssh: State<'_, Arc<dyn SignIn<Connection>>>, params: TestParams) -> Result<Tested, SshError> {
    let started = Instant::now();
    let signed = ssh
        .sign_in(Login {
            host: params.host,
            port: params.port,
            user: params.user,
            auth: params.auth,
            trust: Trust { accept: params.accept_fingerprint, remember: params.remember_host },
            remember_secret: false,
            tunnels: None,
        })
        .await?;
    signed.connection.close().await;
    Ok(Tested {
        known_host: signed.known_host,
        learn_failed: signed.learn_failed,
        auth_method: signed.auth_method,
        connect_ms: started.elapsed().as_secs_f64() * 1000.0,
    })
}

#[tauri::command]
pub async fn ssh_connect(
    app: AppHandle,
    state: State<'_, SshState>,
    tunnels: State<'_, Tunnels>,
    ssh: State<'_, Arc<dyn SignIn<Connection>>>,
    params: ConnectParams,
    on_data: Channel,
) -> Result<Connected, SshError> {
    let started = Instant::now();
    let group = params.group.clone();
    let SignedIn { connection: Connection(handle), fingerprint, known_host, learn_failed, auth_method, keep_failed } = ssh
        .sign_in(Login {
            host: params.host,
            port: params.port,
            user: params.user,
            auth: params.auth,
            trust: Trust { accept: params.accept_fingerprint, remember: params.remember_host },
            remember_secret: params.remember_secret,
            tunnels: (!group.is_empty()).then(|| group.clone()),
        })
        .await?;

    let channel = handle.channel_open_session().await.map_err(SshError::other)?;
    channel
        .request_pty(false, "xterm-256color", params.cols.max(2), params.rows.max(2), 0, 0, &[])
        .await
        .map_err(SshError::other)?;
    channel.request_shell(false).await.map_err(SshError::other)?;

    let id = state.next_id.fetch_add(1, Ordering::Relaxed) + 1;
    let (tx, rx) = mpsc::unbounded_channel();
    state
        .sessions
        .lock()
        .map_err(|_| SshError::other("The session state is unavailable. Restart Ramure."))?
        .insert(id, tx);

    // The log opens before the output is read: nothing escapes it.
    let key = format!("ssh:{id}");
    let journal_failed = params.journal.as_ref().and_then(|open| crate::journal::start(&key, open).err());

    let startup = params.startup_command.filter(|command| !command.trim().is_empty());
    // The session is ready: its tunnels go through this connection until its pump ends.
    let handle = Arc::new(handle);
    let tunnels = tunnels.inner().clone();
    if !group.is_empty() {
        tunnels.attach(&group, &handle);
    }
    tauri::async_runtime::spawn(async move {
        let (exit_status, reason, ending) = pump(channel, rx, on_data, startup, &key).await;
        crate::journal::stop(&key);
        // Before the interface hears of the end: its tunnels wait for the next connection.
        if !group.is_empty() {
            tunnels.detach(&group, &handle);
        }
        let _ = handle.disconnect(Disconnect::ByApplication, "", "en").await;
        if let Ok(mut sessions) = app.state::<SshState>().sessions.lock() {
            sessions.remove(&id);
        }
        let _ = app.emit("ssh-closed", Closed { id, exit_status, reason, ending });
    });

    Ok(Connected {
        id,
        fingerprint,
        known_host,
        learn_failed,
        auth_method,
        connect_ms: started.elapsed().as_secs_f64() * 1000.0,
        keep_failed,
        journal_failed,
    })
}

fn send(state: &SshState, id: u32, cmd: Cmd) -> Result<(), String> {
    let sessions = state.sessions.lock().map_err(|_| "The session state is unavailable. Restart Ramure.".to_string())?;
    let tx = sessions.get(&id).ok_or_else(|| "This session is closed.".to_string())?;
    tx.send(cmd).map_err(|_| "This session is closed.".to_string())
}

#[tauri::command]
pub fn ssh_write(state: State<'_, SshState>, id: u32, data: String) -> Result<(), String> {
    send(&state, id, Cmd::Data(data.into_bytes()))
}

#[tauri::command]
pub fn ssh_resize(state: State<'_, SshState>, id: u32, cols: u32, rows: u32) -> Result<(), String> {
    send(&state, id, Cmd::Resize(cols.max(2), rows.max(2)))
}

#[tauri::command]
pub fn ssh_close(state: State<'_, SshState>, id: u32) -> Result<(), String> {
    send(&state, id, Cmd::Close)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;
    use ramure_domain::sessions::model::sign_in::Refused;

    #[test]
    fn a_channel_that_falls_silent_is_lost_unless_the_server_ended_it() {
        assert_eq!(ending_without_close(false), Ending::Lost);
        assert_eq!(ending_without_close(true), Ending::Exit);
    }

    #[test]
    fn the_json_of_what_is_asked_is_frozen() {
        let some = |text: &str| Some(text.to_string());
        frozen::received("sessions", "Auth", &[
            Auth::Auto,
            Auth::KeyFile { path: "~/.ssh/id_ed25519".into(), passphrase: some("typed") },
            Auth::Password { password: some("typed") },
        ]);
        let connect = |text: Option<String>, journal: Option<crate::journal::JournalOpen>| ConnectParams {
            host: "example.org".into(),
            port: 22,
            user: "ada".into(),
            auth: Auth::Auto,
            cols: 80,
            rows: 24,
            accept_fingerprint: text.clone(),
            remember_host: true,
            startup_command: text,
            remember_secret: true,
            journal,
            group: "tab-1".into(),
        };
        let journal = crate::journal::JournalOpen { path: "/logs/web.log".into(), header: "web".into(), note: None, backlog: None };
        frozen::received("sessions", "ConnectParams", &[connect(some("text"), Some(journal)), connect(None, None)]);
        let test = |accept_fingerprint: Option<String>| TestParams { host: "example.org".into(), port: 22, user: "ada".into(), auth: Auth::Auto, accept_fingerprint, remember_host: true };
        frozen::received("sessions", "TestParams", &[test(some("SHA256:abc")), test(None)]);
    }

    #[test]
    fn the_json_of_what_is_answered_is_frozen() {
        let some = |text: &str| Some(text.to_string());
        let tested = |learn_failed: Option<String>| Tested { known_host: true, learn_failed, auth_method: "agent".into(), connect_ms: 12.5 };
        frozen::sent("sessions", "Tested", &[tested(some("known_hosts cannot be written.")), tested(None)]);
        frozen::sent("sessions", "SshError", &[
            SshError::HostKeyUnknown { fingerprint: "SHA256:abc".into(), algorithm: "ssh-ed25519".into() },
            SshError::HostKeyChanged { fingerprint: "SHA256:abc".into(), line: 4 },
            SshError::NeedPassphrase { path: "~/.ssh/id_ed25519".into(), refused: Some(Refused::Typed) },
            SshError::NeedPassphrase { path: "~/.ssh/id_ed25519".into(), refused: None },
            SshError::NeedPassword { refused: true },
            SshError::Auth { message: "The server refused the password.".into() },
            SshError::Other { message: "The server does not answer.".into() },
        ]);
        frozen::sent("sessions", "Refused", &[Refused::Typed, Refused::Retained]);
        let connected = |failed: Option<String>| Connected {
            id: 1,
            fingerprint: "SHA256:abc".into(),
            known_host: true,
            learn_failed: failed.clone(),
            auth_method: "agent".into(),
            connect_ms: 12.5,
            keep_failed: failed.clone(),
            journal_failed: failed,
        };
        frozen::sent("sessions", "Connected", &[connected(some("Permission denied.")), connected(None)]);
        frozen::sent("sessions", "Ending", &[Ending::User, Ending::Exit, Ending::Lost]);
        frozen::sent("sessions", "Closed (ssh)", &[
            Closed { id: 1, exit_status: Some(0), reason: some("Connection reset."), ending: Ending::Lost },
            Closed { id: 1, exit_status: None, reason: None, ending: Ending::User },
        ]);
    }
}
