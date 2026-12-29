//! Core of Ramure: everything that touches the disk and the network goes through here.
//! The interface only calls the commands declared in `invoke_handler`.

mod appicon;
mod files;
#[cfg(test)]
mod frozen;
mod git;
mod ide;
mod journal;
mod local;
mod shell;
mod ssh;
mod system;
mod update;

use std::path::PathBuf;

use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_window_state::StateFlags;

/// What the window keeps from one launch to the next: its size, its place and whether it is
/// maximized (guidelines, 4.2). Not whether it is shown: it always opens.
pub const WINDOW_STATE: StateFlags = StateFlags::SIZE.union(StateFlags::POSITION).union(StateFlags::MAXIMIZED);

/// The config folder of Ramure, created if needed: %APPDATA%\Ramure on Windows, ~/.config/ramure
/// elsewhere. The host book and the icon chosen in the settings live there.
pub fn config_folder<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    let name = if cfg!(windows) { "Ramure" } else { "ramure" };
    let dir = app.path().config_dir().map_err(|e| e.to_string())?.join(name);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // On Linux, classic scrollbars, as on Windows: WebKitGTK paints its overlay scrollbars after
    // everything else, over an open menu (guidelines, 9.6 and 9.9). A value the user has already
    // set is respected.
    #[cfg(target_os = "linux")]
    if std::env::var_os("GTK_OVERLAY_SCROLLING").is_none() {
        // SAFETY: at startup, before Tauri starts GTK or any other thread.
        unsafe { std::env::set_var("GTK_OVERLAY_SCROLLING", "0") };
    }
    // The PATH of the login shell, for the hooks that git runs: read apart, nothing waits for it.
    shell::start();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // The window opens again as it was left. A place on a screen that is no longer there is
        // not used: the window then opens where the system puts it.
        .plugin(tauri_plugin_window_state::Builder::new().with_state_flags(WINDOW_STATE).build())
        // A file dropped where nothing takes it never replaces the page (guidelines, 9.24).
        .plugin(files::dropped::guard())
        .manage(ssh::SshState::default())
        .manage(ssh::hostfile::Pending::default())
        .manage(files::FilesState::default())
        .manage(files::dropped::Dragged::default())
        .manage(local::LocalState::default())
        .manage(git::clone::CloneState::default())
        .manage(update::Updates::default())
        .manage(appicon::AppIcon::default())
        // Every window takes the icon that the user chose, as it opens (guidelines, 13.7).
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Started {
                appicon::give(&webview.window());
            }
        })
        .setup(|app| {
            // The icon chosen in the settings, before the window shows (guidelines, 13.7).
            appicon::load(app.handle());
            // The window is created hidden, then given its size and its place: it shows once,
            // where it belongs, rather than jumping there.
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
                // The files dropped onto the window from the system (guidelines, 9.24).
                files::dropped::listen(&window);
            }
            // Host book: in the config folder.
            let store = config_folder(app.handle())
                .and_then(|dir| ssh::store::Store::open(&dir.join("ramure.db")))
                .or_else(|e| {
                    // Without a file, the host book lives in memory for the session.
                    log::warn!("host book not saved: {e}");
                    ssh::store::Store::in_memory()
                })?;
            app.manage(store);
            // Every change of a tunnel goes to the interface.
            let events = app.handle().clone();
            app.manage(ssh::tunnels::Tunnels::new(move |state| {
                let _ = events.emit("tunnel-state", state);
            }));
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            appicon::app_icon_read,
            appicon::app_icon_get,
            appicon::app_icon_set,
            appicon::app_icon_clear,
            appicon::app_icon_restore,
            update::update_info,
            update::update_check,
            update::update_download,
            update::update_cancel,
            update::update_install,
            git::git_log,
            git::work::git_status,
            git::work::git_diff_file,
            git::work::git_commit_detail,
            git::work::git_diff_commit,
            git::work::git_stage,
            git::work::git_unstage,
            git::work::git_discard,
            git::work::git_commit,
            git::work::git_sync,
            git::undo::git_undo_mark,
            git::undo::git_undo_files,
            git::undo::git_undo,
            git::work::git_last_fetch,
            git::work::git_apply_lines,
            git::work::git_head_message,
            git::ops::git_refs,
            git::ops::git_remote_relation,
            git::ops::git_switch_blockers,
            git::ops::git_ref_op,
            git::cleanup::git_branches_audit,
            git::cleanup::git_branches_delete,
            git::ops::git_stash_show,
            git::ops::git_history,
            git::ops::git_operate,
            git::ops::git_resolve,
            git::ops::git_reword,
            git::ops::git_rebase_plan,
            git::ops::git_rebase_interactive,
            git::clone::git_clone,
            git::clone::git_clone_cancel,
            git::clone::git_init,
            git::conflict::git_conflict_read,
            git::conflict::git_conflict_write,
            ssh::ssh_defaults,
            ssh::ssh_connect,
            ssh::ssh_test,
            ssh::secrets::secrets_available,
            ssh::secrets::secrets_held,
            ssh::secrets::secret_forget,
            ssh::ssh_write,
            ssh::ssh_resize,
            ssh::ssh_close,
            ssh::tunnels::tunnel_start,
            ssh::tunnels::tunnel_stop,
            ssh::tunnels::tunnels_close,
            local::local_open,
            journal::journal_start,
            journal::journal_stop,
            journal::journal_default_dir,
            journal::journal_open_dir,
            system::open_folder,
            system::clipboard_text,
            ide::ide_list,
            ide::ide_program,
            ide::ide_open,
            system::open_file,
            system::program_found,
            system::open_copy_dir,
            system::file_stamp,
            system::open_copies_clean,
            local::local_write,
            local::local_resize,
            local::local_close,
            local::local_busy,
            ssh::store::hosts_list,
            ssh::store::host_save,
            ssh::store::certificate_trusted,
            ssh::store::certificate_forget,
            ssh::store::host_delete,
            ssh::store::hosts_import,
            ssh::export::ssh_config_preview,
            ssh::export::ssh_config_export,
            ssh::export::ssh_config_undo,
            ssh::hostfile::hosts_file_export,
            ssh::hostfile::hosts_import_preview,
            ssh::hostfile::hosts_import_apply,
            ssh::keyfiles::ssh_keys_list,
            ssh::keyfiles::ssh_key_generate,
            ssh::keyfiles::ssh_key_import,
            files::dropped::files_dragged,
            files::sftp_connect,
            files::ftp_connect,
            files::ftp_test,
            files::sftp_close,
            files::files_home,
            files::files_list,
            files::files_mkdir,
            files::files_create,
            files::files_rename,
            files::files_remove,
            files::files_existing,
            files::files_stamp,
            files::files_move,
            files::transfer::transfer_start,
            files::transfer::transfer_cancel,
        ])
        .run(tauri::generate_context!())
        .expect("Ramure failed to start");
}
