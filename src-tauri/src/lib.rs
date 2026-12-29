//! Core of Ramure: everything that touches the disk and the network goes through here.
//! The interface only calls the commands declared in `invoke_handler`.

#[path = "secondary/system/app_icon.rs"]
mod appicon;
mod compose;
#[cfg(test)]
mod frozen;
#[path = "secondary/system/ides.rs"]
mod ide;
mod primary;
mod secondary;
#[path = "secondary/system/programs.rs"]
mod system;
#[path = "secondary/updater.rs"]
mod update;

use std::path::PathBuf;

use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_window_state::StateFlags;

pub use primary::sequence_editor::run as sequence_editor;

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
    compose::start();
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // The window opens again as it was left. A place on a screen that is no longer there is
        // not used: the window then opens where the system puts it.
        .plugin(tauri_plugin_window_state::Builder::new().with_state_flags(WINDOW_STATE).build())
        // A file dropped where nothing takes it never replaces the page (guidelines, 9.24).
        .plugin(primary::tauri::dropped::guard());
    compose::states(builder)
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
                primary::tauri::dropped::listen(&window);
            }
            compose::setup(app)?;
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
            primary::tauri::git::git_log,
            primary::tauri::git::git_status,
            primary::tauri::git::git_diff_file,
            primary::tauri::git::git_commit_detail,
            primary::tauri::git::git_diff_commit,
            primary::tauri::git::git_stage,
            primary::tauri::git::git_unstage,
            primary::tauri::git::git_discard,
            primary::tauri::git::git_commit,
            primary::tauri::git::git_sync,
            primary::tauri::git::git_undo_mark,
            primary::tauri::git::git_undo_files,
            primary::tauri::git::git_undo,
            primary::tauri::git::git_last_fetch,
            primary::tauri::git::git_apply_lines,
            primary::tauri::git::git_head_message,
            primary::tauri::git::git_refs,
            primary::tauri::git::git_remote_relation,
            primary::tauri::git::git_switch_blockers,
            primary::tauri::git::git_ref_op,
            primary::tauri::git::git_branches_audit,
            primary::tauri::git::git_branches_delete,
            primary::tauri::git::git_stash_show,
            primary::tauri::git::git_history,
            primary::tauri::git::git_operate,
            primary::tauri::git::git_resolve,
            primary::tauri::git::git_reword,
            primary::tauri::git::git_rebase_plan,
            primary::tauri::git::git_rebase_interactive,
            primary::tauri::git::git_clone,
            primary::tauri::git::git_clone_cancel,
            primary::tauri::git::git_init,
            primary::tauri::git::git_conflict_read,
            primary::tauri::git::git_conflict_write,
            primary::tauri::hosts::ssh_defaults,
            primary::tauri::sessions::ssh_connect,
            primary::tauri::sessions::ssh_test,
            primary::tauri::hosts::secrets_available,
            primary::tauri::hosts::secrets_held,
            primary::tauri::hosts::secret_forget,
            primary::tauri::sessions::ssh_write,
            primary::tauri::sessions::ssh_resize,
            primary::tauri::sessions::ssh_close,
            primary::tauri::sessions::tunnel_start,
            primary::tauri::sessions::tunnel_stop,
            primary::tauri::sessions::tunnels_close,
            primary::tauri::sessions::local_open,
            primary::tauri::sessions::journal_start,
            primary::tauri::sessions::journal_stop,
            primary::tauri::sessions::journal_default_dir,
            primary::tauri::sessions::journal_open_dir,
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
            primary::tauri::sessions::local_write,
            primary::tauri::sessions::local_resize,
            primary::tauri::sessions::local_close,
            primary::tauri::sessions::local_busy,
            primary::tauri::hosts::hosts_list,
            primary::tauri::hosts::host_save,
            primary::tauri::hosts::certificate_trusted,
            primary::tauri::hosts::certificate_forget,
            primary::tauri::hosts::host_delete,
            primary::tauri::hosts::hosts_import,
            primary::tauri::hosts::ssh_config_preview,
            primary::tauri::hosts::ssh_config_export,
            primary::tauri::hosts::ssh_config_undo,
            primary::tauri::hosts::hosts_file_export,
            primary::tauri::hosts::hosts_import_preview,
            primary::tauri::hosts::hosts_import_apply,
            primary::tauri::hosts::ssh_keys_list,
            primary::tauri::hosts::ssh_key_generate,
            primary::tauri::hosts::ssh_key_import,
            primary::tauri::dropped::files_dragged,
            primary::tauri::files::sftp_connect,
            primary::tauri::files::ftp_connect,
            primary::tauri::files::ftp_test,
            primary::tauri::files::sftp_close,
            primary::tauri::files::files_home,
            primary::tauri::files::files_list,
            primary::tauri::files::files_mkdir,
            primary::tauri::files::files_create,
            primary::tauri::files::files_rename,
            primary::tauri::files::files_remove,
            primary::tauri::files::files_existing,
            primary::tauri::files::files_stamp,
            primary::tauri::files::files_move,
            primary::tauri::files::transfer_start,
            primary::tauri::files::transfer_cancel,
        ])
        .run(tauri::generate_context!())
        .expect("Ramure failed to start");
}
