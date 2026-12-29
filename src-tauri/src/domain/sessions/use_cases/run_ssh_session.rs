use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::mpsc;

use super::Logs;
use crate::sessions::model::sign_in::{Login, SignedIn, SshError, Trust};
use crate::sessions::model::ssh_session::{Closed, ConnectParams, Connected, Ending, TestParams, Tested};
use crate::sessions::model::terminal::Size;
use crate::sessions::ports::primary::{RunSshSession, Show, SignIn};
use crate::sessions::ports::secondary::{Said, SshConnection, SshTerminal, TunnelEngine};
use crate::shared::ports::secondary::Clock;

/// How long the shell stays quiet once it is ready for the startup command.
const QUIET: Duration = Duration::from_millis(250);
/// How long it has to show something: the command is then sent all the same.
const MUTE: Duration = Duration::from_secs(3);

/// What the user asks of an open terminal.
enum Order {
    Write(Vec<u8>),
    Resize(Size),
    Close,
}

/// `C`: what an SSH connection is.
pub struct SshSessions<C> {
    ssh: Arc<dyn SignIn<C>>,
    tunnels: Arc<dyn TunnelEngine<C>>,
    logs: Arc<Logs>,
    clock: Arc<dyn Clock>,
    sessions: Mutex<HashMap<u32, Session<C>>>,
    next_id: AtomicU32,
}

struct Session<C> {
    orders: mpsc::UnboundedSender<Order>,
    /// What `until_closed` runs; none once it does.
    ready: Option<Ready<C>>,
}

/// A terminal that nobody has read yet.
struct Ready<C> {
    connection: Arc<C>,
    terminal: Box<dyn SshTerminal>,
    orders: mpsc::UnboundedReceiver<Order>,
    startup: Option<String>,
    /// The group of its tunnels; empty for none.
    group: String,
}

const UNAVAILABLE: &str = "The session state is unavailable. Restart Ramure.";
const CLOSED: &str = "This session is closed.";

/// Under which name the log of a session is known.
fn log_key(id: u32) -> String {
    format!("ssh:{id}")
}

/// Loop of a session: relays what is typed to the server, and gives `show` what the terminal shows.
async fn pump(
    mut terminal: Box<dyn SshTerminal>,
    mut orders: mpsc::UnboundedReceiver<Order>,
    mut startup: Option<String>,
    show: impl Fn(Vec<u8>),
) -> (Option<u32>, Option<String>, Ending) {
    let mut exit_status = None;
    // The server said the session was ending (exit code, end of stream): it is not lost.
    let mut ended_by_server = false;
    let quiet = tokio::time::sleep(MUTE);
    tokio::pin!(quiet);

    let (reason, ending) = loop {
        tokio::select! {
            _ = &mut quiet, if startup.is_some() => {
                if let Some(command) = startup.take()
                    && let Err(e) = terminal.write(format!("{command}\n").as_bytes()).await
                {
                    break (Some(e), Ending::Lost);
                }
            }
            order = orders.recv() => match order {
                Some(Order::Write(data)) => {
                    if let Err(e) = terminal.write(&data).await {
                        break (Some(e), Ending::Lost);
                    }
                }
                Some(Order::Resize(size)) => terminal.resize(size).await,
                Some(Order::Close) | None => {
                    terminal.close().await;
                    break (None, Ending::User);
                }
            },
            said = terminal.next() => match said {
                Some(Said::Output(data)) => {
                    if startup.is_some() {
                        quiet.as_mut().reset(tokio::time::Instant::now() + QUIET);
                    }
                    show(data);
                }
                Some(Said::Errors(data)) => show(data),
                Some(Said::Exited(code)) => {
                    exit_status = Some(code);
                    ended_by_server = true;
                }
                Some(Said::Ending) => ended_by_server = true,
                Some(Said::Closed) => break (None, Ending::Exit),
                // The terminal fell silent without a close message: the session was ending if the
                // server had said so, otherwise the connection is lost.
                None => break (None, if ended_by_server { Ending::Exit } else { Ending::Lost }),
            },
        }
    };
    (exit_status, reason, ending)
}

impl<C> SshSessions<C> {
    pub fn new(ssh: Arc<dyn SignIn<C>>, tunnels: Arc<dyn TunnelEngine<C>>, logs: Arc<Logs>, clock: Arc<dyn Clock>) -> Self {
        SshSessions { ssh, tunnels, logs, clock, sessions: Mutex::default(), next_id: AtomicU32::default() }
    }

    fn send(&self, id: u32, order: Order) -> Result<(), String> {
        let sessions = self.sessions.lock().map_err(|_| UNAVAILABLE.to_string())?;
        let session = sessions.get(&id).ok_or_else(|| CLOSED.to_string())?;
        session.orders.send(order).map_err(|_| CLOSED.to_string())
    }
}

#[async_trait]
impl<C: SshConnection + 'static> RunSshSession for SshSessions<C> {
    async fn test(&self, params: TestParams) -> Result<Tested, SshError> {
        let started = self.clock.now();
        let login = Login {
            host: params.host,
            port: params.port,
            user: params.user,
            auth: params.auth,
            trust: Trust { accept: params.accept_fingerprint, remember: params.remember_host },
            remember_secret: false,
            tunnels: None,
        };
        let SignedIn { connection, known_host, learn_failed, auth_method, .. } = self.ssh.sign_in(login).await?;
        connection.close().await;
        Ok(Tested { known_host, learn_failed, auth_method, connect_ms: self.clock.since(started) })
    }

    async fn open(&self, params: ConnectParams) -> Result<Connected, SshError> {
        let started = self.clock.now();
        let group = params.group;
        let login = Login {
            host: params.host,
            port: params.port,
            user: params.user,
            auth: params.auth,
            trust: Trust { accept: params.accept_fingerprint, remember: params.remember_host },
            remember_secret: params.remember_secret,
            tunnels: (!group.is_empty()).then(|| group.clone()),
        };
        let SignedIn { connection, fingerprint, known_host, learn_failed, auth_method, keep_failed } = self.ssh.sign_in(login).await?;
        let terminal = connection.open_terminal(Size::new(params.cols, params.rows)).await.map_err(SshError::other)?;

        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let connection = Arc::new(connection);
        let startup = params.startup_command.filter(|command| !command.trim().is_empty());
        let (sender, orders) = mpsc::unbounded_channel();
        let ready = Ready { connection: connection.clone(), terminal, orders, startup, group: group.clone() };
        self.sessions.lock().map_err(|_| SshError::other(UNAVAILABLE))?.insert(id, Session { orders: sender, ready: Some(ready) });

        // The log opens before the output is read: nothing escapes it.
        let journal_failed = params.journal.as_ref().and_then(|open| self.logs.start(&log_key(id), open).err());
        // The session is ready: its tunnels go through this connection until it ends.
        if !group.is_empty() {
            self.tunnels.attach(&group, &connection);
        }
        let connect_ms = self.clock.since(started);
        Ok(Connected { id, fingerprint, known_host, learn_failed, auth_method, connect_ms, keep_failed, journal_failed })
    }

    async fn until_closed(&self, id: u32, show: Show) -> Option<Closed> {
        let Ready { connection, terminal, orders, startup, group } = self.sessions.lock().ok()?.get_mut(&id)?.ready.take()?;
        let key = log_key(id);
        let show = |data: Vec<u8>| {
            self.logs.feed(&key, &data);
            show(data);
        };
        let (exit_status, reason, ending) = pump(terminal, orders, startup, show).await;
        self.logs.stop(&key);
        // Before the interface hears of the end: its tunnels wait for the next connection.
        if !group.is_empty() {
            self.tunnels.detach(&group, &connection);
        }
        connection.close().await;
        if let Ok(mut sessions) = self.sessions.lock() {
            sessions.remove(&id);
        }
        Some(Closed { id, exit_status, reason, ending })
    }

    fn write(&self, id: u32, data: String) -> Result<(), String> {
        self.send(id, Order::Write(data.into_bytes()))
    }

    fn resize(&self, id: u32, cols: u32, rows: u32) -> Result<(), String> {
        self.send(id, Order::Resize(Size::new(cols, rows)))
    }

    fn close(&self, id: u32) -> Result<(), String> {
        self.send(id, Order::Close)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::hosts::{MemoryKeys, MemoryKnownHosts, MemorySecrets};
    use crate::memory::sessions::{MemoryLogs, MemoryServer, MemoryTunnels};
    use crate::memory::shared::Counter;
    use crate::sessions::model::log::JournalOpen;
    use crate::sessions::model::sign_in::Auth;
    use crate::sessions::use_cases::sign_in::SshSignIn;
    use crate::shared::model::user::User;

    /// Ada, and the server `web` that she knows.
    struct World {
        server: MemoryServer,
        tunnels: MemoryTunnels,
        logs: MemoryLogs,
        sessions: Arc<SshSessions<MemoryServer>>,
    }

    fn world() -> World {
        let server = MemoryServer::new("SHA256:web").password("right");
        let ssh = SshSignIn {
            dialer: Arc::new(server.clone()),
            known_hosts: Arc::new(MemoryKnownHosts::of("web", 22, server.key.clone())),
            keys: Arc::new(MemoryKeys::named(&[])),
            secrets: Arc::new(MemorySecrets::default()),
            user: User { name: "ada".into(), home: Some("/home/ada".into()) },
        };
        let (tunnels, logs) = (MemoryTunnels::default(), MemoryLogs::default());
        let kept = Arc::new(Logs::new(Arc::new(logs.clone())));
        let sessions = SshSessions::new(Arc::new(ssh), Arc::new(tunnels.clone()), kept, Arc::new(Counter::default()));
        World { server, tunnels, logs, sessions: Arc::new(sessions) }
    }

    fn params() -> ConnectParams {
        ConnectParams {
            host: "web".into(),
            port: 22,
            user: "ada".into(),
            auth: Auth::Password { password: Some("right".into()) },
            cols: 80,
            rows: 24,
            accept_fingerprint: None,
            remember_host: false,
            startup_command: None,
            remember_secret: false,
            journal: None,
            group: String::new(),
        }
    }

    fn log(path: &str) -> Option<JournalOpen> {
        Some(JournalOpen { path: path.into(), header: "Log of web".into(), note: None, backlog: None })
    }

    /// A session that runs, and what its terminal has shown.
    struct Running {
        ends: tokio::task::JoinHandle<Option<Closed>>,
        shown: Arc<Mutex<String>>,
    }

    impl Running {
        async fn closed(self) -> Closed {
            self.ends.await.unwrap().unwrap()
        }
    }

    impl World {
        /// Opens a session and runs it, as the command does. What the server was asked before is
        /// forgotten.
        async fn runs(&self, params: ConnectParams) -> Running {
            let id = self.sessions.open(params).await.unwrap().id;
            self.server.asked();
            let (sessions, shown): (_, Arc<Mutex<String>>) = (self.sessions.clone(), Arc::default());
            let seen = shown.clone();
            let show: Show = Box::new(move |data| {
                seen.lock().unwrap().push_str(&String::from_utf8(data).unwrap());
                true
            });
            Running { ends: tokio::spawn(async move { sessions.until_closed(id, show).await }), shown }
        }
    }

    /// Lets the session go on for this long, in the time of the test.
    async fn after(milliseconds: u64) {
        tokio::time::sleep(Duration::from_millis(milliseconds)).await;
    }

    #[tokio::test]
    async fn a_session_opens_a_terminal_once_the_user_is_signed_in() {
        let web = world();
        let connected = web.sessions.open(ConnectParams { rows: 0, ..params() }).await.unwrap();
        let expected = Connected {
            id: 1,
            fingerprint: "SHA256:web".into(),
            known_host: true,
            learn_failed: None,
            auth_method: "password".into(),
            connect_ms: 1.0,
            keep_failed: None,
            journal_failed: None,
        };
        assert_eq!(connected, expected);
        assert_eq!(web.server.asked(), ["dial web:22", "password right of ada", "terminal 80x2"]);
        // Without a group, it has no tunnels.
        assert!(web.tunnels.asked().is_empty());
        assert_eq!(web.sessions.open(params()).await.unwrap().id, 2);
    }

    #[tokio::test]
    async fn a_session_that_does_not_open_leaves_nothing_behind() {
        let web = world();
        let wrong = ConnectParams { auth: Auth::Password { password: Some("wrong".into()) }, ..params() };
        assert!(matches!(web.sessions.open(wrong).await, Err(SshError::Auth { .. })));
        web.server.refuse_terminal("The server allows no terminal.");
        let refused = web.sessions.open(ConnectParams { group: "tab-1".into(), journal: log("web.log"), ..params() }).await;
        assert_eq!(refused, Err(SshError::other("The server allows no terminal.")));
        assert!(web.tunnels.asked().is_empty());
        assert_eq!(web.logs.read("web.log"), "");
        assert_eq!(web.sessions.close(1), Err("This session is closed.".into()));
    }

    #[tokio::test]
    async fn testing_a_host_opens_no_terminal() {
        let web = world();
        let ConnectParams { host, port, user, auth, .. } = params();
        let tested = web.sessions.test(TestParams { host, port, user, auth, accept_fingerprint: None, remember_host: false }).await;
        assert_eq!(tested, Ok(Tested { known_host: true, learn_failed: None, auth_method: "password".into(), connect_ms: 1.0 }));
        assert_eq!(web.server.asked(), ["dial web:22", "password right of ada", "close"]);
    }

    #[tokio::test(start_paused = true)]
    async fn what_the_terminal_shows_goes_to_the_screen_and_to_the_log() {
        let web = world();
        let running = web.runs(ConnectParams { journal: log("web.log"), ..params() }).await;
        web.server.says(Said::Output(b"$ ls\r\n".to_vec()));
        web.server.says(Said::Errors(b"ls: no such folder\r\n".to_vec()));
        web.server.says(Said::Output(b"$ ".to_vec()));
        after(1).await;
        assert_eq!(*running.shown.lock().unwrap(), "$ ls\r\nls: no such folder\r\n$ ");
        assert_eq!(web.logs.read("web.log"), "Log of web\n\n$ ls\nls: no such folder\n");
        web.sessions.close(1).unwrap();
        running.closed().await;
        // The log is closed with the session.
        assert_eq!(web.logs.read("web.log"), "Log of web\n\n$ ls\nls: no such folder\n$\n");
    }

    #[tokio::test(start_paused = true)]
    async fn what_is_typed_reaches_the_server_until_the_user_closes() {
        let web = world();
        let running = web.runs(params()).await;
        web.sessions.write(1, "ls\r".into()).unwrap();
        web.sessions.resize(1, 1, 40).unwrap();
        web.sessions.close(1).unwrap();
        assert_eq!(running.closed().await, Closed { id: 1, exit_status: None, reason: None, ending: Ending::User });
        assert_eq!(web.server.asked(), ["write ls\r", "resize 2x40", "close terminal", "close"]);
        for refused in [web.sessions.write(1, "ls\r".into()), web.sessions.resize(1, 80, 24), web.sessions.close(1)] {
            assert_eq!(refused, Err("This session is closed.".into()));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn the_startup_command_waits_for_the_shell_to_fall_silent() {
        let web = world();
        let startup = |command: &str| ConnectParams { startup_command: Some(command.into()), ..params() };
        let _shown = web.runs(startup("htop")).await;
        // The banner, then the prompt a little later: it is not sent in between.
        web.server.says(Said::Output(b"Welcome\r\n".to_vec()));
        after(200).await;
        web.server.says(Said::Output(b"$ ".to_vec()));
        after(200).await;
        assert!(web.server.asked().is_empty());
        after(100).await;
        assert_eq!(web.server.asked(), ["write htop\n"]);
        // Only once, whatever comes next.
        web.server.says(Said::Output(b"$ ".to_vec()));
        after(5000).await;
        assert!(web.server.asked().is_empty());

        // A shell that shows nothing gets it after three seconds.
        let web = world();
        let _mute = web.runs(startup("htop")).await;
        after(2900).await;
        assert!(web.server.asked().is_empty());
        after(200).await;
        assert_eq!(web.server.asked(), ["write htop\n"]);

        let web = world();
        let _blank = web.runs(startup("  ")).await;
        after(5000).await;
        assert!(web.server.asked().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn a_channel_that_falls_silent_is_lost_unless_the_server_ended_it() {
        for (last, exit_status, ending) in [
            (vec![], None, Ending::Lost),
            (vec![Said::Output(b"$ ".to_vec())], None, Ending::Lost),
            (vec![Said::Exited(130)], Some(130), Ending::Exit),
            (vec![Said::Ending], None, Ending::Exit),
            (vec![Said::Exited(0), Said::Ending, Said::Closed], Some(0), Ending::Exit),
            (vec![Said::Closed], None, Ending::Exit),
        ] {
            let web = world();
            let running = web.runs(params()).await;
            for said in last.clone() {
                web.server.says(said);
            }
            web.server.falls_silent();
            assert_eq!(running.closed().await, Closed { id: 1, exit_status, reason: None, ending }, "{last:?}");
            // The connection is closed on this side too, whoever ended it.
            assert_eq!(web.server.asked(), ["close"]);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_connection_that_drops_as_the_user_types_is_lost() {
        let lost = |reason: &str| Closed { id: 1, exit_status: None, reason: Some(reason.into()), ending: Ending::Lost };
        let web = world();
        let running = web.runs(params()).await;
        web.server.breaks("Connection reset");
        web.sessions.write(1, "ls\r".into()).unwrap();
        assert_eq!(running.closed().await, lost("Connection reset"));

        // As the startup command is sent, too.
        let web = world();
        let running = web.runs(ConnectParams { startup_command: Some("htop".into()), ..params() }).await;
        web.server.breaks("Connection reset");
        assert_eq!(running.closed().await, lost("Connection reset"));
    }

    #[tokio::test(start_paused = true)]
    async fn the_tunnels_of_the_tab_follow_its_connection() {
        let web = world();
        let running = web.runs(ConnectParams { group: "tab-1".into(), ..params() }).await;
        assert_eq!(web.tunnels.asked(), ["attach tab-1"]);
        web.server.falls_silent();
        running.closed().await;
        assert_eq!(web.tunnels.asked(), ["detach tab-1"]);
        // The server may open connections for the tunnels of that tab, and of no other.
        web.sessions.open(ConnectParams { group: "tab-2".into(), ..params() }).await.unwrap();
        assert!(web.server.asked().contains(&"dial web:22 for tab-2".to_string()));
    }

    #[tokio::test(start_paused = true)]
    async fn a_log_that_does_not_open_does_not_stop_the_session() {
        let web = world();
        web.logs.refuse("web.log: The disk is full.");
        let connected = web.sessions.open(ConnectParams { journal: log("web.log"), ..params() }).await.unwrap();
        assert_eq!(connected.journal_failed.as_deref(), Some("web.log: The disk is full."));
        web.sessions.write(connected.id, "ls\r".into()).unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn a_session_is_shown_only_once() {
        let web = world();
        let running = web.runs(params()).await;
        after(1).await;
        assert_eq!(web.sessions.until_closed(1, Box::new(|_| true)).await, None);
        assert_eq!(web.sessions.until_closed(7, Box::new(|_| true)).await, None);
        web.sessions.close(1).unwrap();
        running.closed().await;
    }
}
