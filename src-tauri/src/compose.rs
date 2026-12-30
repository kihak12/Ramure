//! Connects the three folders (docs/architecture.md): the only file that knows `primary`, `domain`
//! and `secondary`. It builds the adapters, gives them to the use cases, and gives those to the
//! commands as the ports they ask for.

use std::path::PathBuf;
use std::sync::Arc;

use ramure_domain::desktop::ports::primary::{ChangeAppIcon, OpenInIde, OpenWithProgram, ReadClipboard, UpdateApp};
use ramure_domain::desktop::use_cases::change_app_icon::AppIcon;
use ramure_domain::desktop::use_cases::open_in_ide::IdeOpening;
use ramure_domain::desktop::use_cases::open_with_program::Opening;
use ramure_domain::desktop::use_cases::read_clipboard::Pasting;
use ramure_domain::desktop::use_cases::update_app::Updating;
use ramure_domain::files::ports::primary::{BrowseFiles, ConnectToHost, TransferFiles};
use ramure_domain::files::use_cases::Places;
use ramure_domain::files::use_cases::browse_files::Browse;
use ramure_domain::files::use_cases::connect_to_host::Connect;
use ramure_domain::files::use_cases::transfer_files::Transfers;
use ramure_domain::forge::ports::primary::ConnectForge;
use ramure_domain::forge::use_cases::connect_forge::Connecting;
use ramure_domain::git::ports::primary::{ChangeRepository, CloneRepository, ReadRepository, RewriteHistory, UndoActions};
use ramure_domain::git::use_cases::change_repository::Changing;
use ramure_domain::git::use_cases::clone_repository::Creating;
use ramure_domain::git::use_cases::read_repository::Reading;
use ramure_domain::git::use_cases::rewrite_history::Rewriting;
use ramure_domain::git::use_cases::undo_actions::Undoing;
use ramure_domain::hosts::ports::primary::{ExchangeHosts, ManageHosts, ManageKeys, ManageSecrets};
use ramure_domain::hosts::use_cases::Book;
use ramure_domain::hosts::use_cases::exchange_hosts::Exchange;
use ramure_domain::hosts::use_cases::manage_hosts::Hosts;
use ramure_domain::hosts::use_cases::manage_keys::Keys;
use ramure_domain::hosts::use_cases::manage_secrets::Secrets;
use ramure_domain::sessions::ports::primary::{KeepSessionLog, RunLocalTerminal, RunSshSession, RunTunnels, SignIn};
use ramure_domain::sessions::ports::secondary::TunnelEngine;
use ramure_domain::sessions::use_cases::Logs;
use ramure_domain::sessions::use_cases::keep_session_log::KeepLogs;
use ramure_domain::sessions::use_cases::run_local_terminal::LocalTerminals;
use ramure_domain::sessions::use_cases::run_ssh_session::SshSessions;
use ramure_domain::sessions::use_cases::run_tunnels::SessionTunnels;
use ramure_domain::sessions::use_cases::sign_in::SshSignIn;
use ramure_domain::shared::model::user::User;
use tauri::{App, Builder, Manager, Wry};

use crate::primary::tauri::dropped;
use crate::primary::tauri::sessions::tunnel_changes;
use crate::secondary::ftp::FtpClient;
use crate::secondary::git_cli::cloning::Clones;
use crate::secondary::git_cli::{GitCli, shell};
use crate::secondary::gitlab::GitLab;
use crate::secondary::keyring::SystemKeyring;
use crate::secondary::local_fs::LocalFs;
use crate::secondary::log_files::LogFiles;
use crate::secondary::openssh::OpenSsh;
use crate::secondary::pty::Pty;
use crate::secondary::russh::dialer::{Connection, Dialer};
use crate::secondary::russh::sftp::Subsystem;
use crate::secondary::russh::tunnels::Tunnels;
use crate::secondary::sqlite::Store;
use crate::secondary::system::app_icon::IconFolder;
use crate::secondary::system::files::copies;
use crate::secondary::system::imports::SystemHostFiles;
use crate::secondary::system::{self, System};
use crate::secondary::tls;
use crate::secondary::updater::{GitHubReleases, this_copy};

/// What starts before the window and waits for nothing: the PATH of the login shell, for the hooks
/// that git runs.
pub fn start() {
    shell::start();
}

/// What the commands share, ready before the window opens.
pub fn states(builder: Builder<Wry>) -> Builder<Wry> {
    let user = system::user();
    let keys = Keys { files: Arc::new(OpenSsh(user.clone())) };
    let secrets = Secrets { store: Arc::new(SystemKeyring), user: user.clone() };
    let places = Arc::new(Places::of(Arc::new(LocalFs(user.clone()))));
    let browse = Browse { places: places.clone() };
    let transfers = Transfers::new(places.clone(), Arc::new(System));
    desktop(git(builder))
        .manage(Arc::new(keys) as Arc<dyn ManageKeys>)
        .manage(Arc::new(secrets) as Arc<dyn ManageSecrets>)
        .manage(Arc::new(browse) as Arc<dyn BrowseFiles>)
        .manage(Arc::new(transfers) as Arc<dyn TransferFiles>)
        .manage(places)
        .manage(dropped::Dragged::default())
        .manage(user)
}

/// The repositories.
fn git(builder: Builder<Wry>) -> Builder<Wry> {
    let (git, clock) = (Arc::new(GitCli::default()), Arc::new(System));
    let reading = Reading { git: git.clone(), clock: clock.clone() };
    let changing = Changing { git: git.clone(), clock: clock.clone() };
    let rewriting = Rewriting { git: git.clone(), clock: clock.clone() };
    let undoing = Undoing { git: git.clone() };
    let creating = Creating { cloning: Arc::new(Clones::default()), git, clock };
    builder
        .manage(Arc::new(reading) as Arc<dyn ReadRepository>)
        .manage(Arc::new(changing) as Arc<dyn ChangeRepository>)
        .manage(Arc::new(rewriting) as Arc<dyn RewriteHistory>)
        .manage(Arc::new(undoing) as Arc<dyn UndoActions>)
        .manage(Arc::new(creating) as Arc<dyn CloneRepository>)
}

/// The other programs, and the clipboard.
fn desktop(builder: Builder<Wry>) -> Builder<Wry> {
    let system = Arc::new(System);
    let opening =
        Opening { files: system.clone(), programs: system.clone(), file_manager: system.clone(), ids: system.clone(), copies: copies() };
    let ides = IdeOpening { ides: system.clone(), programs: system.clone(), files: system.clone() };
    builder
        .manage(Arc::new(opening) as Arc<dyn OpenWithProgram>)
        .manage(Arc::new(ides) as Arc<dyn OpenInIde>)
        .manage(Arc::new(Pasting { clipboard: system }) as Arc<dyn ReadClipboard>)
}

/// The config folder of Ramure: %APPDATA%\Ramure on Windows, ~/.config/ramure elsewhere. The host
/// book and the icon chosen in the settings live there.
fn config_folder(app: &App) -> Result<PathBuf, String> {
    let name = if cfg!(windows) { "Ramure" } else { "ramure" };
    Ok(app.path().config_dir().map_err(|e| e.to_string())?.join(name))
}

/// The icon of the application, which the window takes before it shows.
pub fn icon(app: &App) {
    // Only on Linux does the launcher look for an icon beside that of the package (guidelines, 13.7).
    let theme = cfg!(target_os = "linux").then(|| app.path().data_dir().map(|dir| dir.join("icons").join("hicolor")).map_err(|e| e.to_string()));
    let folder = Arc::new(IconFolder { config: config_folder(app), theme });
    app.manage(Arc::new(AppIcon::new(folder.clone(), folder, Arc::new(System))) as Arc<dyn ChangeAppIcon>);
}

/// What needs the application to be there: its config folder, its version, and its events.
pub fn setup(app: &App) -> Result<(), String> {
    let releases = Arc::new(GitHubReleases(app.handle().clone()));
    app.manage(Arc::new(Updating::new(releases, this_copy(app.handle()))) as Arc<dyn UpdateApp>);
    // Host book: in the config folder.
    let store = config_folder(app)
        .and_then(|dir| std::fs::create_dir_all(&dir).map(|()| dir).map_err(|e| e.to_string()))
        .and_then(|dir| Store::open(&dir.join("ramure.db")))
        .or_else(|e| {
            // Without a file, the host book lives in memory for the session.
            log::warn!("host book not saved: {e}");
            Store::in_memory()
        })?;
    let store = Arc::new(store);
    forge(app, store.clone());
    hosts(app, store);
    Ok(())
}

/// The instances of GitLab: in the host book, their tokens in the keyring.
fn forge(app: &App, store: Arc<Store>) {
    let gitlab = Arc::new(GitLab { tls: tls::trusting });
    app.manage(Arc::new(Connecting::new(gitlab, store.clone(), Arc::new(SystemKeyring), store)) as Arc<dyn ConnectForge>);
}

/// The host book, and the connections to its hosts.
fn hosts(app: &App, store: Arc<Store>) {
    let user = app.state::<User>().inner().clone();
    let (openssh, keyring, system) = (Arc::new(OpenSsh(user.clone())), Arc::new(SystemKeyring), Arc::new(System));
    let book = Book { hosts: store.clone(), clock: system.clone(), ids: system.clone() };
    app.manage(Arc::new(Hosts {
        book: book.clone(),
        certificates: store.clone(),
        secrets: keyring.clone(),
        keys: openssh.clone(),
        ssh_config: openssh.clone(),
        user: user.clone(),
    }) as Arc<dyn ManageHosts>);
    let files = Arc::new(SystemHostFiles(user.clone()));
    app.manage(Arc::new(Exchange::new(book, openssh.clone(), openssh.clone(), files, keyring.clone(), user.clone())) as Arc<dyn ExchangeHosts>);
    // Every change of a tunnel goes to the interface.
    let tunnels = Tunnels::new(tunnel_changes(app.handle().clone()));
    let ssh: Arc<dyn SignIn<Connection>> = Arc::new(SshSignIn {
        dialer: Arc::new(Dialer { tunnels: tunnels.clone() }),
        known_hosts: openssh.clone(),
        keys: openssh,
        secrets: keyring.clone(),
        user,
    });
    sessions(app, ssh.clone(), Arc::new(tunnels));
    app.manage(Arc::new(Connect {
        places: app.state::<Arc<Places>>().inner().clone(),
        ssh,
        sftp: Arc::new(Subsystem),
        ftp: Arc::new(FtpClient { tls: tls::trusting }),
        secrets: keyring,
        certificates: store,
        clock: system,
    }) as Arc<dyn ConnectToHost>);
}

/// The terminals, of the servers and of this machine, their logs and the tunnels.
fn sessions(app: &App, ssh: Arc<dyn SignIn<Connection>>, tunnels: Arc<dyn TunnelEngine<Connection>>) {
    let user = app.state::<User>().inner().clone();
    let (files, system) = (Arc::new(LogFiles), Arc::new(System));
    let logs = Arc::new(Logs::new(files.clone()));
    app.manage(Arc::new(SshSessions::new(ssh, tunnels.clone(), logs.clone(), system.clone())) as Arc<dyn RunSshSession>);
    app.manage(Arc::new(SessionTunnels { engine: tunnels }) as Arc<dyn RunTunnels>);
    app.manage(Arc::new(LocalTerminals::new(Arc::new(Pty(user.clone())), logs.clone(), user.clone())) as Arc<dyn RunLocalTerminal>);
    let documents = app.path().document_dir().ok();
    app.manage(Arc::new(KeepLogs { logs, files, file_manager: system, documents, user }) as Arc<dyn KeepSessionLog>);
}
