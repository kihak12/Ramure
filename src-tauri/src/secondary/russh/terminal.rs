//! The terminals of the servers: a session channel, with a shell in a pseudo-terminal.

use async_trait::async_trait;
use ramure_domain::sessions::model::terminal::Size;
use ramure_domain::sessions::ports::secondary::{Said, SshTerminal};
use russh::client::{self, Handle};
use russh::{Channel, ChannelMsg};

use super::dialer::ClientHandler;

pub struct Terminal(Channel<client::Msg>);

impl Terminal {
    pub async fn open(handle: &Handle<ClientHandler>, size: Size) -> Result<Self, russh::Error> {
        let channel = handle.channel_open_session().await?;
        channel.request_pty(false, "xterm-256color", size.cols, size.rows, 0, 0, &[]).await?;
        channel.request_shell(false).await?;
        Ok(Terminal(channel))
    }
}

#[async_trait]
impl SshTerminal for Terminal {
    async fn next(&mut self) -> Option<Said> {
        loop {
            return Some(match self.0.wait().await? {
                ChannelMsg::Data { data } => Said::Output(data.to_vec()),
                ChannelMsg::ExtendedData { data, .. } => Said::Errors(data.to_vec()),
                ChannelMsg::ExitStatus { exit_status } => Said::Exited(exit_status),
                ChannelMsg::ExitSignal { .. } | ChannelMsg::Eof => Said::Ending,
                ChannelMsg::Close => Said::Closed,
                _ => continue,
            });
        }
    }

    async fn write(&mut self, data: &[u8]) -> Result<(), String> {
        self.0.data(data).await.map_err(|e| e.to_string())
    }

    async fn resize(&mut self, size: Size) {
        let _ = self.0.window_change(size.cols, size.rows, 0, 0).await;
    }

    async fn close(&mut self) {
        let _ = self.0.eof().await;
        let _ = self.0.close().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use russh::keys::{Algorithm, PrivateKey};
    use russh::{ChannelId, Pty, server};
    use std::sync::Arc;
    use std::time::Duration;
    use tokio::net::TcpListener;
    use tokio::sync::mpsc;

    const WAIT: Duration = Duration::from_secs(5);

    /// An SSH server in the test: its shell greets, sends back what is typed, and ends on `exit`. It
    /// tells the test what it was asked.
    struct TestServer(mpsc::UnboundedSender<String>);

    impl TestServer {
        fn hears(&self, asked: String) {
            let _ = self.0.send(asked);
        }
    }

    impl server::Handler for TestServer {
        type Error = russh::Error;

        async fn auth_none(&mut self, _user: &str) -> Result<server::Auth, Self::Error> {
            Ok(server::Auth::Accept)
        }

        async fn channel_open_session(
            &mut self,
            _channel: Channel<server::Msg>,
            reply: server::ChannelOpenHandle,
            _session: &mut server::Session,
        ) -> Result<(), Self::Error> {
            reply.accept().await;
            Ok(())
        }

        async fn pty_request(
            &mut self,
            _channel: ChannelId,
            term: &str,
            cols: u32,
            rows: u32,
            _pix_width: u32,
            _pix_height: u32,
            _modes: &[(Pty, u32)],
            _session: &mut server::Session,
        ) -> Result<(), Self::Error> {
            self.hears(format!("{term} {cols}x{rows}"));
            Ok(())
        }

        async fn shell_request(&mut self, channel: ChannelId, session: &mut server::Session) -> Result<(), Self::Error> {
            session.data(channel, &b"$ "[..])?;
            session.extended_data(channel, 1, &b"warning"[..])
        }

        async fn window_change_request(
            &mut self,
            _channel: ChannelId,
            cols: u32,
            rows: u32,
            _pix_width: u32,
            _pix_height: u32,
            _session: &mut server::Session,
        ) -> Result<(), Self::Error> {
            self.hears(format!("resized {cols}x{rows}"));
            Ok(())
        }

        async fn data(&mut self, channel: ChannelId, data: &[u8], session: &mut server::Session) -> Result<(), Self::Error> {
            if data != b"exit" {
                return session.data(channel, data.to_vec());
            }
            session.exit_status_request(channel, 3)?;
            session.eof(channel)?;
            session.close(channel)
        }

        async fn channel_eof(&mut self, _channel: ChannelId, _session: &mut server::Session) -> Result<(), Self::Error> {
            self.hears("end".into());
            Ok(())
        }
    }

    /// A terminal on a new server, and what this server hears.
    async fn open() -> (Terminal, Handle<ClientHandler>, mpsc::UnboundedReceiver<String>) {
        let key = PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519).unwrap();
        let config = Arc::new(server::Config { keys: vec![key], ..Default::default() });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (tx, heard) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let _ = server::run_stream(config, socket, TestServer(tx)).await.unwrap().await;
        });
        let handler = ClientHandler { trusts: Box::new(|_| true), forwards: None };
        let mut handle = client::connect(Arc::new(client::Config::default()), address, handler).await.unwrap();
        assert!(handle.authenticate_none("ada").await.unwrap().success());
        (Terminal::open(&handle, Size::new(80, 24)).await.unwrap(), handle, heard)
    }

    async fn next(terminal: &mut Terminal) -> Option<Said> {
        tokio::time::timeout(WAIT, terminal.next()).await.expect("nothing came")
    }

    async fn hears(heard: &mut mpsc::UnboundedReceiver<String>) -> String {
        tokio::time::timeout(WAIT, heard.recv()).await.expect("nothing was heard").unwrap()
    }

    #[tokio::test]
    async fn a_shell_of_the_server_shows_answers_and_ends() {
        let (mut terminal, _handle, mut heard) = open().await;
        assert_eq!(hears(&mut heard).await, "xterm-256color 80x24");
        assert_eq!(next(&mut terminal).await, Some(Said::Output(b"$ ".to_vec())));
        assert_eq!(next(&mut terminal).await, Some(Said::Errors(b"warning".to_vec())));
        terminal.resize(Size::new(120, 40)).await;
        assert_eq!(hears(&mut heard).await, "resized 120x40");
        terminal.write(b"ls").await.unwrap();
        assert_eq!(next(&mut terminal).await, Some(Said::Output(b"ls".to_vec())));
        // The end of the shell: its code, then the end of the terminal.
        terminal.write(b"exit").await.unwrap();
        for said in [Said::Exited(3), Said::Ending, Said::Closed] {
            assert_eq!(next(&mut terminal).await, Some(said));
        }
    }

    #[tokio::test]
    async fn the_server_hears_that_a_terminal_closes() {
        let (mut terminal, _handle, mut heard) = open().await;
        hears(&mut heard).await;
        terminal.close().await;
        assert_eq!(hears(&mut heard).await, "end");
    }

    #[tokio::test]
    async fn a_connection_that_ends_leaves_the_terminal_silent() {
        let (mut terminal, handle, _heard) = open().await;
        next(&mut terminal).await;
        next(&mut terminal).await;
        let _ = handle.disconnect(russh::Disconnect::ByApplication, "", "en").await;
        // Neither an exit code nor a closed terminal: the domain knows that it is lost.
        assert_eq!(next(&mut terminal).await, None);
    }
}
