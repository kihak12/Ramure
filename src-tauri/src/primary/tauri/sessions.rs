//! The sessions: the terminals of the servers and of this machine, their logs, and the tunnels.
//!
//! A terminal, whichever it is, is written to and resized through commands. What it shows goes to
//! the interface as raw bytes on a channel, and its end as an event.

use std::sync::Arc;

use ramure_domain::hosts::model::host::Tunnel;
use ramure_domain::sessions::model::local_terminal::Opened;
use ramure_domain::sessions::model::log::JournalOpen;
use ramure_domain::sessions::model::sign_in::SshError;
use ramure_domain::sessions::model::ssh_session::{ConnectParams, Connected, TestParams, Tested};
use ramure_domain::sessions::model::tunnel::TunnelState;
use ramure_domain::sessions::ports::primary::{KeepSessionLog, RunLocalTerminal, RunSshSession, RunTunnels, Show};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Emitter, State};

/// Shows a terminal on the channel that its command received.
fn show_on(channel: Channel) -> Show {
    Box::new(move |data| channel.send(InvokeResponseBody::Raw(data)).is_ok())
}

// --- On a server ---------------------------------------------------------------------------------

#[tauri::command]
pub async fn ssh_test(sessions: State<'_, Arc<dyn RunSshSession>>, params: TestParams) -> Result<Tested, SshError> {
    sessions.test(params).await
}

/// Opens a session, then shows its terminal until it ends.
#[tauri::command]
pub async fn ssh_connect(
    app: AppHandle,
    sessions: State<'_, Arc<dyn RunSshSession>>,
    params: ConnectParams,
    on_data: Channel,
) -> Result<Connected, SshError> {
    let connected = sessions.open(params).await?;
    let (sessions, id) = (sessions.inner().clone(), connected.id);
    tauri::async_runtime::spawn(async move {
        if let Some(closed) = sessions.until_closed(id, show_on(on_data)).await {
            let _ = app.emit("ssh-closed", closed);
        }
    });
    Ok(connected)
}

#[tauri::command]
pub fn ssh_write(sessions: State<'_, Arc<dyn RunSshSession>>, id: u32, data: String) -> Result<(), String> {
    sessions.write(id, data)
}

#[tauri::command]
pub fn ssh_resize(sessions: State<'_, Arc<dyn RunSshSession>>, id: u32, cols: u32, rows: u32) -> Result<(), String> {
    sessions.resize(id, cols, rows)
}

#[tauri::command]
pub fn ssh_close(sessions: State<'_, Arc<dyn RunSshSession>>, id: u32) -> Result<(), String> {
    sessions.close(id)
}

// --- The tunnels ---------------------------------------------------------------------------------

/// Tells the interface every change of a tunnel: they come from its connections, not from a command.
pub fn tunnel_changes(app: AppHandle) -> impl Fn(&TunnelState) + Send + Sync + 'static {
    move |state| {
        let _ = app.emit("tunnel-state", state);
    }
}

#[tauri::command]
pub async fn tunnel_start(tunnels: State<'_, Arc<dyn RunTunnels>>, group: String, owner: String, tunnel: Tunnel) -> Result<(), String> {
    tunnels.start(&group, &owner, tunnel).await
}

#[tauri::command]
pub async fn tunnel_stop(tunnels: State<'_, Arc<dyn RunTunnels>>, group: String, id: String) -> Result<(), String> {
    tunnels.stop(&group, &id).await;
    Ok(())
}

#[tauri::command]
pub async fn tunnels_close(tunnels: State<'_, Arc<dyn RunTunnels>>, group: String) -> Result<(), String> {
    tunnels.close(&group).await;
    Ok(())
}

// --- On this machine -----------------------------------------------------------------------------

/// Opens a terminal, then shows it until its shell ends. Reading it and waiting for its shell both
/// block: each has a thread of its own.
#[tauri::command]
pub fn local_open(
    app: AppHandle,
    terminals: State<'_, Arc<dyn RunLocalTerminal>>,
    cols: u16,
    rows: u16,
    cwd: Option<String>,
    journal: Option<JournalOpen>,
    on_data: Channel,
) -> Result<Opened, String> {
    let opened = terminals.open(cols, rows, cwd.as_deref(), journal.as_ref())?;
    let id = opened.id;
    let shown = terminals.inner().clone();
    std::thread::spawn(move || shown.relay(id, show_on(on_data)));
    let waited = terminals.inner().clone();
    std::thread::spawn(move || {
        if let Some(closed) = waited.until_closed(id) {
            let _ = app.emit("local-closed", closed);
        }
    });
    Ok(opened)
}

#[tauri::command]
pub fn local_write(terminals: State<'_, Arc<dyn RunLocalTerminal>>, id: u32, data: String) -> Result<(), String> {
    terminals.write(id, &data)
}

#[tauri::command]
pub fn local_resize(terminals: State<'_, Arc<dyn RunLocalTerminal>>, id: u32, cols: u16, rows: u16) -> Result<(), String> {
    terminals.resize(id, cols, rows)
}

/// `local-closed` follows.
#[tauri::command]
pub fn local_close(terminals: State<'_, Arc<dyn RunLocalTerminal>>, id: u32) -> Result<(), String> {
    terminals.close(id)
}

#[tauri::command]
pub fn local_busy(terminals: State<'_, Arc<dyn RunLocalTerminal>>, ids: Vec<u32>) -> Result<Vec<Option<bool>>, String> {
    terminals.busy(&ids)
}

// --- The logs ------------------------------------------------------------------------------------

#[tauri::command]
pub fn journal_start(logs: State<'_, Arc<dyn KeepSessionLog>>, key: String, open: JournalOpen) -> Result<String, String> {
    logs.start(&key, &open)
}

#[tauri::command]
pub fn journal_stop(logs: State<'_, Arc<dyn KeepSessionLog>>, key: String) -> Option<String> {
    logs.stop(&key)
}

#[tauri::command]
pub fn journal_default_dir(logs: State<'_, Arc<dyn KeepSessionLog>>) -> Option<String> {
    logs.default_folder()
}

#[tauri::command]
pub fn journal_open_dir(logs: State<'_, Arc<dyn KeepSessionLog>>, path: String) -> Result<(), String> {
    logs.show_folder(&path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;
    use ramure_domain::sessions::model::local_terminal;
    use ramure_domain::sessions::model::sign_in::{Auth, Refused};
    use ramure_domain::sessions::model::ssh_session::{Closed, Ending};
    use ramure_domain::sessions::model::tunnel::{LastFailure, Phase};

    #[test]
    fn the_json_of_a_session_that_is_asked_is_frozen() {
        let some = |text: &str| Some(text.to_string());
        frozen::received("sessions", "Auth", &[
            Auth::Auto,
            Auth::KeyFile { path: "~/.ssh/id_ed25519".into(), passphrase: some("typed") },
            Auth::Password { password: some("typed") },
        ]);
        let connect = |text: Option<String>, journal: Option<JournalOpen>| ConnectParams {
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
        let journal = JournalOpen { path: "/logs/web.log".into(), header: "web".into(), note: None, backlog: None };
        frozen::received("sessions", "ConnectParams", &[connect(some("text"), Some(journal)), connect(None, None)]);
        let test = |accept_fingerprint: Option<String>| TestParams { host: "example.org".into(), port: 22, user: "ada".into(), auth: Auth::Auto, accept_fingerprint, remember_host: true };
        frozen::received("sessions", "TestParams", &[test(some("SHA256:abc")), test(None)]);
    }

    #[test]
    fn the_json_of_a_session_is_frozen() {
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

    #[test]
    fn the_json_of_a_tunnel_is_frozen() {
        frozen::sent("sessions", "Phase", &[Phase::Starting, Phase::Listening, Phase::Waiting, Phase::Stopped, Phase::Failed]);
        let failure = || LastFailure { message: "The target refused the connection.".into(), at: 1_700_000_000 };
        frozen::sent("sessions", "LastFailure", &[failure()]);
        let state = TunnelState { group: "tab-1".into(), id: "t1".into(), state: Phase::Failed, connections: 2, error: Some("The port is taken.".into()), last_failure: Some(failure()) };
        frozen::sent("sessions", "TunnelState", &[state.clone(), TunnelState { error: None, last_failure: None, ..state }]);
    }

    #[test]
    fn the_json_of_a_local_terminal_is_frozen() {
        frozen::sent("sessions", "Opened", &[
            Opened { id: 1, shell: "bash".into(), cwd: "/home/ada".into(), journal_failed: Some("The log could not be opened.".into()) },
            Opened { id: 1, shell: "bash".into(), cwd: "/home/ada".into(), journal_failed: None },
        ]);
        frozen::sent("sessions", "Closed (local)", &[
            local_terminal::Closed { id: 1, exit_status: Some(130), signal: Some("SIGINT".into()) },
            local_terminal::Closed { id: 1, exit_status: None, signal: None },
        ]);
    }

    #[test]
    fn the_json_of_a_log_is_frozen() {
        frozen::received("sessions", "JournalOpen", &[
            JournalOpen { path: "/logs/web.log".into(), header: "web".into(), note: Some("Resumed.".into()), backlog: Some("$ ls\r\n".into()) },
            JournalOpen { path: "/logs/web.log".into(), header: "web".into(), note: None, backlog: None },
        ]);
    }
}
