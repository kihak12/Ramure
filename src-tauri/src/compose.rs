//! Connects the three folders (docs/architecture.md): the only file that knows `primary`, `domain`
//! and `secondary`, and gives the commands what they work with.

use ramure_domain::hosts::ports::secondary::HostFiles;
use tauri::{App, Builder, Emitter, Manager, Wry};

use crate::secondary::system::imports::SystemHostFiles;
use crate::ssh::store::Store;
use crate::ssh::tunnels::Tunnels;
use crate::{appicon, config_folder, files, git, local, shell, ssh, update};

/// What starts before the window and waits for nothing: the PATH of the login shell, for the hooks
/// that git runs.
pub fn start() {
    shell::start();
}

/// What the commands share, ready before the window opens.
pub fn states(builder: Builder<Wry>) -> Builder<Wry> {
    builder
        .manage(Box::new(SystemHostFiles) as Box<dyn HostFiles>)
        .manage(ssh::SshState::default())
        .manage(ssh::hostfile::Pending::default())
        .manage(files::FilesState::default())
        .manage(files::dropped::Dragged::default())
        .manage(local::LocalState::default())
        .manage(git::clone::CloneState::default())
        .manage(update::Updates::default())
        .manage(appicon::AppIcon::default())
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
    app.manage(store);
    // Every change of a tunnel goes to the interface.
    let events = app.handle().clone();
    app.manage(Tunnels::new(move |state| {
        let _ = events.emit("tunnel-state", state);
    }));
    Ok(())
}
