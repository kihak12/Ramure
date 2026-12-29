//! Connects the three folders (docs/architecture.md): the only file that knows `primary`, `domain`
//! and `secondary`. It builds the adapters, gives them to the use cases, and gives those to the
//! commands as the ports they ask for.

use std::sync::Arc;

use ramure_domain::files::ports::primary::{BrowseFiles, ConnectToHost, TransferFiles};
use ramure_domain::files::use_cases::Places;
use ramure_domain::files::use_cases::browse_files::Browse;
use ramure_domain::files::use_cases::connect_to_host::Connect;
use ramure_domain::files::use_cases::transfer_files::Transfers;
use ramure_domain::hosts::ports::primary::{ExchangeHosts, ManageHosts, ManageKeys, ManageSecrets};
use ramure_domain::hosts::use_cases::Book;
use ramure_domain::hosts::use_cases::exchange_hosts::Exchange;
use ramure_domain::hosts::use_cases::manage_hosts::Hosts;
use ramure_domain::hosts::use_cases::manage_keys::Keys;
use ramure_domain::hosts::use_cases::manage_secrets::Secrets;
use ramure_domain::sessions::ports::primary::SignIn;
use ramure_domain::sessions::use_cases::sign_in::SshSignIn;
use ramure_domain::shared::model::user::User;
use tauri::{App, Builder, Emitter, Manager, Wry};

use crate::primary::tauri::dropped;
use crate::secondary::ftp::FtpClient;
use crate::secondary::keyring::SystemKeyring;
use crate::secondary::local_fs::LocalFs;
use crate::secondary::openssh::OpenSsh;
use crate::secondary::russh::dialer::{Connection, Dialer};
use crate::secondary::russh::sftp::Subsystem;
use crate::secondary::russh::tunnels::Tunnels;
use crate::secondary::sqlite::Store;
use crate::secondary::system::imports::SystemHostFiles;
use crate::secondary::system::{self, System};
use crate::{appicon, config_folder, git, local, shell, ssh, update};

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
    builder
        .manage(Arc::new(keys) as Arc<dyn ManageKeys>)
        .manage(Arc::new(secrets) as Arc<dyn ManageSecrets>)
        .manage(ssh::SshState::default())
        .manage(Arc::new(browse) as Arc<dyn BrowseFiles>)
        .manage(Arc::new(transfers) as Arc<dyn TransferFiles>)
        .manage(places)
        .manage(dropped::Dragged::default())
        .manage(local::LocalState::default())
        .manage(git::clone::CloneState::default())
        .manage(update::Updates::default())
        .manage(appicon::AppIcon::default())
        .manage(user)
}

/// What needs the application to be there: its config folder, and its events.
pub fn setup(app: &App) -> Result<(), String> {
    // Host book: in the config folder.
    let store = config_folder(app.handle())
        .and_then(|dir| Store::open(&dir.join("ramure.db")))
        .or_else(|e| {
            // Without a file, the host book lives in memory for the session.
            log::warn!("host book not saved: {e}");
            Store::in_memory()
        })?;
    // Every change of a tunnel goes to the interface.
    let events = app.handle().clone();
    let tunnels = Tunnels::new(move |state| {
        let _ = events.emit("tunnel-state", state);
    });
    app.manage(tunnels.clone());
    hosts(app, Arc::new(store), tunnels);
    Ok(())
}

/// The host book, and the connections to its hosts.
fn hosts(app: &App, store: Arc<Store>, tunnels: Tunnels) {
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
    let ssh: Arc<dyn SignIn<Connection>> = Arc::new(SshSignIn {
        dialer: Arc::new(Dialer { tunnels }),
        known_hosts: openssh.clone(),
        keys: openssh,
        secrets: keyring.clone(),
        user,
    });
    app.manage(ssh.clone());
    app.manage(Arc::new(Connect {
        places: app.state::<Arc<Places>>().inner().clone(),
        ssh,
        sftp: Arc::new(Subsystem),
        ftp: Arc::new(FtpClient),
        secrets: keyring,
        certificates: store,
        clock: system,
    }) as Arc<dyn ConnectToHost>);
}
