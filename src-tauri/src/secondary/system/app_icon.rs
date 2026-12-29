//! The icon of the application that the user chose in the settings (guidelines, 13.7 and 9.18):
//! an image of theirs, which the interface fits in its square at every size. It is kept in the
//! config folder, given to every window as it opens, and on Linux copied where the launcher looks
//! for the icon of the package, so that the dock and the app grid show it too.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use base64::Engine;
use serde::{Deserialize, Serialize};
use tauri::image::Image;
use tauri::{AppHandle, Manager, Runtime, State};

/// The sizes that the interface draws, in pixels.
pub const SIZES: [u32; 7] = [16, 32, 48, 64, 128, 256, 512];
/// The size given to the windows: the system scales it down for the title bar and the taskbar.
const WINDOW_SIZE: u32 = 256;
/// The size of the preview of the settings, drawn twice as fine as it shows.
const PREVIEW_SIZE: u32 = 64;
/// The size of the icon of the start page, 62 px, drawn twice as fine as it shows.
const MARK_SIZE: u32 = 128;
/// An image file larger than this is refused (9.18).
const MAX_FILE: u64 = 20 * 1024 * 1024;
/// The folder of the icon in use, in the config folder, and the one that "Reset all" keeps for
/// its "Undo".
const FOLDER: &str = "app-icon";
const KEPT: &str = "app-icon.undo";
/// The name of the image chosen, and on Linux the copies made for the launcher, in the folder.
const NAME_FILE: &str = "name.txt";
#[cfg(target_os = "linux")]
const LAUNCHER_FILE: &str = "launcher.txt";

/// The icon in use, decoded once for the windows that open; `None` for the Ramure icon.
#[derive(Default)]
pub struct AppIcon(Mutex<Option<Image<'static>>>);

/// One size of the image, as the interface drew it: a PNG, in base64.
#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
pub struct Drawn {
    size: u32,
    png: String,
}

/// The icon in use, for the interface: the name of the image, its preview in the settings, and
/// the icon of the start page, as PNG data URLs.
#[derive(Serialize)]
pub struct InUse {
    name: String,
    preview: String,
    mark: String,
}

/// A PNG as a URL that an `<img>` reads.
fn data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
}

/// What an icon applied could not reach: on Linux, the launcher, and why.
#[derive(Serialize, Default)]
pub struct Applied {
    launcher: Option<String>,
}

fn folder<R: Runtime>(app: &AppHandle<R>, name: &str) -> Result<PathBuf, String> {
    let dir = crate::config_folder(app).map_err(|e| format!("The settings folder could not be opened. Check that it can be written, then try again. ({e})"))?;
    Ok(dir.join(name))
}

fn png_file(dir: &Path, size: u32) -> PathBuf {
    dir.join(format!("{size}.png"))
}

/// Decodes a PNG into the pixels a window takes. `expected`: the side it must have.
fn decode(bytes: &[u8], expected: u32) -> Result<Image<'static>, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buffer = vec![0; reader.output_buffer_size().ok_or("image too large")?];
    let info = reader.next_frame(&mut buffer).map_err(|e| e.to_string())?;
    if info.width != expected || info.height != expected {
        return Err(format!("{}×{} px instead of {expected}", info.width, info.height));
    }
    let data = &buffer[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => data.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("palette image".into()),
    };
    Ok(Image::new_owned(rgba, info.width, info.height))
}

/// Gives `icon` to every window, or the Ramure icon when there is none.
fn give_windows<R: Runtime>(app: &AppHandle<R>, icon: Option<&Image<'static>>) {
    let icon = icon.cloned().or_else(|| app.default_window_icon().map(|i| i.clone().to_owned()));
    let Some(icon) = icon else { return };
    for window in app.webview_windows().values() {
        if let Err(e) = window.set_icon(icon.clone()) {
            log::warn!("window icon not set: {e}");
        }
    }
}

/// At startup: the icon in use, if the user chose one, for the main window and the next ones.
/// What "Reset all" kept for its "Undo" goes: the notification went with the last run.
pub fn load<R: Runtime>(app: &AppHandle<R>) {
    if let Ok(kept) = folder(app, KEPT) {
        let _ = std::fs::remove_dir_all(kept);
    }
    let Ok(dir) = folder(app, FOLDER) else { return };
    let Ok(bytes) = std::fs::read(png_file(&dir, WINDOW_SIZE)) else { return };
    match decode(&bytes, WINDOW_SIZE) {
        Ok(icon) => {
            give_windows(app, Some(&icon));
            *app.state::<AppIcon>().0.lock().unwrap() = Some(icon);
        }
        Err(e) => log::warn!("app icon not read: {e}"),
    }
}

/// A window that opens takes the icon in use: the conflict editor's, for instance.
pub fn give<R: Runtime>(window: &tauri::Window<R>) {
    let icon = window.app_handle().state::<AppIcon>().0.lock().unwrap().clone();
    if let Some(icon) = icon {
        let _ = window.set_icon(icon);
    }
}

/// The bytes of an image file the user chose, for the interface to draw it. A file over 20 MB is
/// refused before it is read.
#[tauri::command]
pub fn app_icon_read(path: String) -> Result<tauri::ipc::Response, String> {
    let size = std::fs::metadata(&path).map_err(|e| format!("The file could not be read. Choose another image. ({e})"))?.len();
    if size > MAX_FILE {
        return Err("This image is larger than 20 MB. Choose a smaller one.".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("The file could not be read. Choose another image. ({e})"))?;
    Ok(tauri::ipc::Response::new(bytes))
}

/// The icon in use, or `None` for the Ramure icon.
#[tauri::command]
pub fn app_icon_get<R: Runtime>(app: AppHandle<R>) -> Option<InUse> {
    let dir = folder(&app, FOLDER).ok()?;
    let name = std::fs::read_to_string(dir.join(NAME_FILE)).ok()?;
    let preview = std::fs::read(png_file(&dir, PREVIEW_SIZE)).ok()?;
    let mark = std::fs::read(png_file(&dir, MARK_SIZE)).ok()?;
    Some(InUse { name: name.trim().to_string(), preview: data_url(&preview), mark: data_url(&mark) })
}

/// Makes the image `name`, drawn at every size, the icon of the application: kept, given to the
/// windows, and on Linux to the launcher. What "Reset all" kept for its "Undo" is dropped.
#[tauri::command]
pub fn app_icon_set<R: Runtime>(app: AppHandle<R>, state: State<'_, AppIcon>, name: String, images: Vec<Drawn>) -> Result<Applied, String> {
    let mut pngs = Vec::new();
    for size in SIZES {
        let drawn = images.iter().find(|d| d.size == size).ok_or_else(|| format!("The image could not be prepared at {size} px. Choose it again."))?;
        let bytes = base64::engine::general_purpose::STANDARD.decode(&drawn.png).map_err(|e| format!("The image could not be prepared. Choose it again. ({e})"))?;
        pngs.push((size, bytes));
    }
    let window_png = &pngs.iter().find(|(s, _)| *s == WINDOW_SIZE).expect("a size of SIZES").1;
    let icon = decode(window_png, WINDOW_SIZE).map_err(|e| format!("The image could not be drawn. Choose another one. ({e})"))?;
    let dir = folder(&app, FOLDER)?;
    let unsaved = |e: std::io::Error| format!("The icon could not be saved in {}. Check that this folder can be written, then choose the image again. ({e})", dir.display());
    std::fs::create_dir_all(&dir).map_err(unsaved)?;
    for (size, bytes) in &pngs {
        std::fs::write(png_file(&dir, *size), bytes).map_err(unsaved)?;
    }
    std::fs::write(dir.join(NAME_FILE), name.trim()).map_err(unsaved)?;
    if let Ok(kept) = folder(&app, KEPT) {
        let _ = std::fs::remove_dir_all(kept);
    }
    give_windows(&app, Some(&icon));
    *state.0.lock().unwrap() = Some(icon);
    Ok(Applied { launcher: launcher::write(&app, &dir).err() })
}

/// Brings back the Ramure icon. `keep`: the image is kept aside for the "Undo" of "Reset all".
#[tauri::command]
pub fn app_icon_clear<R: Runtime>(app: AppHandle<R>, state: State<'_, AppIcon>, keep: bool) -> Result<(), String> {
    let dir = folder(&app, FOLDER)?;
    launcher::remove(&app, &dir);
    let kept = folder(&app, KEPT)?;
    let _ = std::fs::remove_dir_all(&kept);
    if dir.exists() {
        let gone = if keep { std::fs::rename(&dir, &kept) } else { std::fs::remove_dir_all(&dir) };
        gone.map_err(|e| format!("The icon in {} could not be removed. Check that this folder can be written, then try again. ({e})", dir.display()))?;
    }
    *state.0.lock().unwrap() = None;
    give_windows(&app, None);
    Ok(())
}

/// The "Undo" of "Reset all": the image kept aside becomes the icon again.
#[tauri::command]
pub fn app_icon_restore<R: Runtime>(app: AppHandle<R>, state: State<'_, AppIcon>) -> Result<Applied, String> {
    let kept = folder(&app, KEPT)?;
    if !kept.exists() {
        return Ok(Applied::default());
    }
    let dir = folder(&app, FOLDER)?;
    let _ = std::fs::remove_dir_all(&dir);
    let lost = |e: String| format!("The icon could not be brought back. Choose the image again. ({e})");
    std::fs::rename(&kept, &dir).map_err(|e| lost(e.to_string()))?;
    let bytes = std::fs::read(png_file(&dir, WINDOW_SIZE)).map_err(|e| lost(e.to_string()))?;
    let icon = decode(&bytes, WINDOW_SIZE).map_err(lost)?;
    give_windows(&app, Some(&icon));
    *state.0.lock().unwrap() = Some(icon);
    Ok(Applied { launcher: launcher::write(&app, &dir).err() })
}

/// The copies of the icon for the launcher of the desktop, on Linux: the package installs its
/// icon as `ramure` in the theme `hicolor`; a file of the same name in the user's own icon folder
/// is found first, at every size it exists in.
#[cfg(target_os = "linux")]
mod launcher {
    use super::{png_file, LAUNCHER_FILE};
    use std::path::{Path, PathBuf};
    use tauri::{AppHandle, Manager, Runtime};

    /// The folders of the theme where a copy goes, with the size of the image it takes: every
    /// size drawn, and the one the package installs for a screen at twice the scale.
    pub fn targets(theme: &Path) -> Vec<(PathBuf, u32)> {
        let mut folders: Vec<(String, u32)> = super::SIZES.iter().map(|&s| (format!("{s}x{s}"), s)).collect();
        folders.push(("256x256@2".into(), 512));
        folders.into_iter().map(|(dir, size)| (theme.join(dir).join("apps").join("ramure.png"), size)).collect()
    }

    fn theme<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
        Ok(app.path().data_dir().map_err(|e| e.to_string())?.join("icons").join("hicolor"))
    }

    fn written(dir: &Path) -> Vec<PathBuf> {
        std::fs::read_to_string(dir.join(LAUNCHER_FILE)).unwrap_or_default().lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect()
    }

    /// The desktop reads its icons again when their folder changes.
    fn touch(theme: &Path) {
        if let Ok(folder) = std::fs::File::open(theme) {
            let _ = folder.set_modified(std::time::SystemTime::now());
        }
    }

    /// Copies the icon of `dir` for the launcher. A file of that name that Ramure did not write,
    /// one of the user's own, is left as it is.
    pub fn write<R: Runtime>(app: &AppHandle<R>, dir: &Path) -> Result<(), String> {
        let theme = theme(app).map_err(|e| format!("The windows use this icon, but the dock keeps the Ramure icon: the folder of the icons of the desktop could not be found. Choose the image again. ({e})"))?;
        let ours = written(dir);
        let mut copies = Vec::new();
        let result = targets(&theme).into_iter().try_for_each(|(target, size)| {
            if target.exists() && !ours.contains(&target) {
                return Ok(());
            }
            std::fs::create_dir_all(target.parent().expect("a file in a folder"))?;
            std::fs::copy(png_file(dir, size), &target)?;
            copies.push(target);
            Ok::<(), std::io::Error>(())
        });
        let list: Vec<String> = ours.iter().chain(copies.iter()).filter(|p| p.exists()).map(|p| p.display().to_string()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        let _ = std::fs::write(dir.join(LAUNCHER_FILE), list.join("\n"));
        touch(&theme);
        result.map_err(|e| format!("The windows use this icon, but the dock keeps the Ramure icon: {} could not be written. Check that this folder can be written, then choose the image again. ({e})", theme.display()))
    }

    /// Removes the copies that Ramure wrote, and nothing else.
    pub fn remove<R: Runtime>(app: &AppHandle<R>, dir: &Path) {
        let theme = theme(app).ok();
        for copy in written(dir) {
            let _ = std::fs::remove_file(&copy);
            if let Some(theme) = &theme {
                prune(&copy, theme);
            }
        }
        let _ = std::fs::remove_file(dir.join(LAUNCHER_FILE));
        if let Some(theme) = &theme {
            touch(theme);
        }
    }

    /// Removes the folders of a copy that are left empty, up to the theme, which stays: a folder
    /// that holds anything else is kept.
    fn prune(copy: &Path, theme: &Path) {
        let mut folder = copy.parent();
        while let Some(dir) = folder {
            if dir == theme || !dir.starts_with(theme) || std::fs::remove_dir(dir).is_err() {
                break;
            }
            folder = dir.parent();
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_copy_at_every_size_and_at_twice_the_scale() {
            let targets = targets(Path::new("/home/u/.local/share/icons/hicolor"));
            assert!(targets.contains(&(PathBuf::from("/home/u/.local/share/icons/hicolor/32x32/apps/ramure.png"), 32)));
            assert!(targets.contains(&(PathBuf::from("/home/u/.local/share/icons/hicolor/128x128/apps/ramure.png"), 128)));
            assert!(targets.contains(&(PathBuf::from("/home/u/.local/share/icons/hicolor/256x256@2/apps/ramure.png"), 512)));
            assert_eq!(targets.len(), super::super::SIZES.len() + 1);
        }

        #[test]
        fn the_folders_left_empty_go_and_the_others_stay() {
            let theme = std::env::temp_dir().join(format!("ramure-launcher-{}", std::process::id())).join("hicolor");
            let ours = theme.join("32x32/apps/ramure.png");
            let shared = theme.join("48x48/apps/ramure.png");
            let other = theme.join("48x48/apps/other.png");
            for file in [&ours, &shared, &other] {
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, b"png").unwrap();
            }
            for copy in [&ours, &shared] {
                std::fs::remove_file(copy).unwrap();
                prune(copy, &theme);
            }
            assert!(!theme.join("32x32").exists());
            assert!(other.exists());
            assert!(theme.exists());
            std::fs::remove_dir_all(theme.parent().unwrap()).unwrap();
        }
    }
}

/// Elsewhere, the launcher keeps the icon of the installer (13.7).
#[cfg(not(target_os = "linux"))]
mod launcher {
    use std::path::Path;
    use tauri::{AppHandle, Runtime};

    pub fn write<R: Runtime>(_: &AppHandle<R>, _: &Path) -> Result<(), String> {
        Ok(())
    }

    pub fn remove<R: Runtime>(_: &AppHandle<R>, _: &Path) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;

    fn png(side: u32, color: png::ColorType, pixel: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, side, side);
            encoder.set_color(color);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            let data: Vec<u8> = (0..side * side).flat_map(|_| pixel.iter().copied()).collect();
            writer.write_image_data(&data).unwrap();
        }
        out
    }

    #[test]
    fn the_interface_reads_sizes_that_are_kept() {
        for size in [WINDOW_SIZE, PREVIEW_SIZE, MARK_SIZE] {
            assert!(SIZES.contains(&size), "{size} px is not drawn");
        }
    }

    #[test]
    fn decodes_every_kind_of_png_to_rgba() {
        let rgba = decode(&png(4, png::ColorType::Rgba, &[1, 2, 3, 4]), 4).unwrap();
        assert_eq!(&rgba.rgba()[..4], &[1, 2, 3, 4]);
        let rgb = decode(&png(4, png::ColorType::Rgb, &[1, 2, 3]), 4).unwrap();
        assert_eq!(&rgb.rgba()[..4], &[1, 2, 3, 255]);
        let gray = decode(&png(4, png::ColorType::GrayscaleAlpha, &[9, 128]), 4).unwrap();
        assert_eq!(&gray.rgba()[..4], &[9, 9, 9, 128]);
        assert_eq!(rgba.rgba().len(), 4 * 4 * 4);
    }

    #[test]
    fn refuses_a_png_of_another_size_or_not_a_png() {
        assert!(decode(&png(8, png::ColorType::Rgba, &[0, 0, 0, 0]), 4).is_err());
        assert!(decode(b"not a png", 4).is_err());
    }

    #[test]
    fn the_json_is_frozen() {
        frozen::received("desktop", "Drawn", &[Drawn { size: 32, png: "iVBORw0KGgo=".into() }]);
        frozen::sent("desktop", "InUse", &[InUse { name: "logo.png".into(), preview: "data:image/png;base64,iVBORw0KGgo=".into(), mark: "data:image/png;base64,AAAA".into() }]);
        frozen::sent("desktop", "Applied", &[Applied { launcher: Some("The launcher could not be written.".into()) }, Applied::default()]);
    }
}
