//! The desktop: the other programs that open the files and the folders, the clipboard, the icon of
//! the application and its updates.
//!
//! The windows are on this side: it gives them the icon that the user chose, and keeps their size
//! and their place before an update.

use std::sync::Arc;

use ramure_domain::desktop::model::app_icon::{Applied, Drawn, InUse, Pixels};
use ramure_domain::desktop::model::ide::Ide;
use ramure_domain::desktop::model::update::{Available, Failure, Progress, UpdateInfo};
use ramure_domain::desktop::ports::primary::{ChangeAppIcon, OpenInIde, OpenWithProgram, ReadClipboard, UpdateApp};
use tauri::image::Image;
use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, Manager, State, Window};
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

/// What the window keeps from one launch to the next: its size, its place and whether it is
/// maximized (guidelines, 4.2). Not whether it is shown: it always opens.
pub const WINDOW_STATE: StateFlags = StateFlags::SIZE.union(StateFlags::POSITION).union(StateFlags::MAXIMIZED);

// --- The other programs --------------------------------------------------------------------------

#[tauri::command]
pub fn open_folder(programs: State<'_, Arc<dyn OpenWithProgram>>, path: String) -> Result<(), String> {
    programs.show_folder(&path)
}

#[tauri::command]
pub fn open_file(programs: State<'_, Arc<dyn OpenWithProgram>>, path: String, program: Option<String>, editor: Option<String>) -> Result<(), String> {
    programs.open_file(&path, program.as_deref(), editor.as_deref())
}

#[tauri::command]
pub fn open_web(programs: State<'_, Arc<dyn OpenWithProgram>>, address: String) -> Result<(), String> {
    programs.open_web(&address)
}

#[tauri::command]
pub fn program_found(programs: State<'_, Arc<dyn OpenWithProgram>>, program: String) -> bool {
    programs.finds(&program)
}

#[tauri::command]
pub fn open_copy_dir(programs: State<'_, Arc<dyn OpenWithProgram>>) -> Result<String, String> {
    programs.folder_for_a_copy()
}

#[tauri::command]
pub fn open_copies_clean(programs: State<'_, Arc<dyn OpenWithProgram>>, dirs: Vec<String>) {
    programs.delete_copies(&dirs);
}

#[tauri::command]
pub fn file_stamp(programs: State<'_, Arc<dyn OpenWithProgram>>, path: String) -> Option<String> {
    programs.stamp(&path)
}

#[tauri::command]
pub async fn ide_list(ides: State<'_, Arc<dyn OpenInIde>>) -> Result<Vec<Ide>, String> {
    let ides = ides.inner().clone();
    tauri::async_runtime::spawn_blocking(move || ides.installed()).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub fn ide_program(ides: State<'_, Arc<dyn OpenInIde>>, path: String) -> Result<Ide, String> {
    ides.chosen(&path)
}

#[tauri::command]
pub fn ide_open(ides: State<'_, Arc<dyn OpenInIde>>, command: Vec<String>, folder: String) -> Result<(), String> {
    ides.open(&command, &folder)
}

#[tauri::command]
pub async fn clipboard_text(clipboard: State<'_, Arc<dyn ReadClipboard>>) -> Result<String, String> {
    let clipboard = clipboard.inner().clone();
    tauri::async_runtime::spawn_blocking(move || clipboard.text()).await.map_err(|e| e.to_string())?
}

// --- The icon ------------------------------------------------------------------------------------

fn image(icon: &Pixels) -> Image<'static> {
    Image::new_owned(icon.rgba.clone(), icon.side, icon.side)
}

/// Gives the icon in use to every window, or the Ramure icon when there is none.
fn give_windows(app: &AppHandle, icons: &dyn ChangeAppIcon) {
    let icon = icons.of_the_windows().map(|icon| image(&icon));
    let Some(icon) = icon.or_else(|| app.default_window_icon().map(|icon| icon.clone().to_owned())) else { return };
    for window in app.webview_windows().values() {
        if let Err(e) = window.set_icon(icon.clone()) {
            log::warn!("window icon not set: {e}");
        }
    }
}

/// As Ramure starts: the icon in use, if the user chose one, for the main window and the next ones.
pub fn load_icon(app: &AppHandle) {
    let icons = app.state::<Arc<dyn ChangeAppIcon>>();
    if let Err(e) = icons.load() {
        log::warn!("app icon not read: {e}");
    }
    if icons.of_the_windows().is_some() {
        give_windows(app, &**icons);
    }
}

/// A window that opens takes the icon in use: the conflict editor's, for instance.
pub fn give_icon(window: &Window) {
    // The first window may open before the icon is read: `load_icon` then gives it.
    let icons = window.try_state::<Arc<dyn ChangeAppIcon>>();
    if let Some(icon) = icons.and_then(|icons| icons.of_the_windows()) {
        let _ = window.set_icon(image(&icon));
    }
}

#[tauri::command]
pub fn app_icon_read(icons: State<'_, Arc<dyn ChangeAppIcon>>, path: String) -> Result<Response, String> {
    icons.read_image(&path).map(Response::new)
}

#[tauri::command]
pub fn app_icon_get(icons: State<'_, Arc<dyn ChangeAppIcon>>) -> Option<InUse> {
    icons.in_use()
}

#[tauri::command]
pub fn app_icon_set(app: AppHandle, icons: State<'_, Arc<dyn ChangeAppIcon>>, name: String, images: Vec<Drawn>) -> Result<Applied, String> {
    let applied = icons.change(&name, &images)?;
    give_windows(&app, &**icons);
    Ok(applied)
}

#[tauri::command]
pub fn app_icon_clear(app: AppHandle, icons: State<'_, Arc<dyn ChangeAppIcon>>, keep: bool) -> Result<(), String> {
    icons.reset(keep)?;
    give_windows(&app, &**icons);
    Ok(())
}

#[tauri::command]
pub fn app_icon_restore(app: AppHandle, icons: State<'_, Arc<dyn ChangeAppIcon>>) -> Result<Applied, String> {
    let applied = icons.restore()?;
    give_windows(&app, &**icons);
    Ok(applied)
}

// --- The updates ---------------------------------------------------------------------------------

#[tauri::command]
pub fn update_info(updates: State<'_, Arc<dyn UpdateApp>>) -> UpdateInfo {
    updates.info()
}

#[tauri::command]
pub async fn update_check(updates: State<'_, Arc<dyn UpdateApp>>) -> Result<Option<Available>, Failure> {
    updates.check().await
}

#[tauri::command]
pub async fn update_download(updates: State<'_, Arc<dyn UpdateApp>>, on_progress: Channel<Progress>) -> Result<bool, Failure> {
    let mut report = |progress| {
        let _ = on_progress.send(progress);
    };
    updates.download(&mut report).await
}

#[tauri::command]
pub fn update_cancel(updates: State<'_, Arc<dyn UpdateApp>>) {
    updates.cancel();
}

/// Installs the downloaded version, then restarts. On Windows the installer takes over and Ramure
/// exits; elsewhere Ramure restarts itself once the files are in place. Returns only on a failure.
#[tauri::command]
pub async fn update_install(app: AppHandle, updates: State<'_, Arc<dyn UpdateApp>>) -> Result<(), Failure> {
    // A restart, or the installer of Windows, ends Ramure without the usual way out: the size and
    // the place of the window are kept now, so that the new version opens as this one was.
    let _ = app.save_window_state(WINDOW_STATE);
    updates.install().await?;
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;

    #[test]
    fn the_json_of_the_icon_is_frozen() {
        frozen::received("desktop", "Drawn", &[Drawn { size: 32, png: "iVBORw0KGgo=".into() }]);
        frozen::sent("desktop", "InUse", &[InUse { name: "logo.png".into(), preview: "data:image/png;base64,iVBORw0KGgo=".into(), mark: "data:image/png;base64,AAAA".into() }]);
        frozen::sent("desktop", "Applied", &[Applied { launcher: Some("The launcher could not be written.".into()) }, Applied::default()]);
    }

    #[test]
    fn the_json_of_an_ide_is_frozen() {
        let ide = Ide {
            id: "vscode".into(),
            name: "Visual Studio Code".into(),
            short: "VS Code".into(),
            command: vec!["/usr/bin/code".into(), "--new-window".into()],
            path: "/usr/bin/code".into(),
            icon: Some("data:image/png;base64,iVBORw0KGgo=".into()),
        };
        frozen::received("desktop", "Ide", &[ide.clone(), Ide { icon: None, ..ide }]);
    }

    #[test]
    fn the_json_of_the_updates_is_frozen() {
        frozen::sent("desktop", "UpdateInfo", &[
            UpdateInfo { version: "0.7.0".into(), can_update: true, installer: Some("nsis") },
            UpdateInfo { version: "0.7.0".into(), can_update: false, installer: None },
        ]);
        frozen::sent("desktop", "Available", &[
            Available { version: "0.8.0".into(), published: Some(1_700_000_000) },
            Available { version: "0.8.0".into(), published: None },
        ]);
        frozen::sent("desktop", "Progress (update)", &[
            Progress { done: 1024, total: Some(4096), verifying: false },
            Progress { done: 4096, total: None, verifying: true },
        ]);
        frozen::sent("desktop", "Failure (update)", &[
            Failure { message: "The download stopped.".into(), reason: Some("connection reset".into()), discarded: true },
            Failure { message: "The download stopped.".into(), reason: None, discarded: false },
        ]);
    }
}
