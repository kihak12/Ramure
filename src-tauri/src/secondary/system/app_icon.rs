//! The images of the icon that the user chose (guidelines, 13.7), in the config folder, and their
//! copies for the launcher of the desktop on Linux, so that the dock and the app grid show it too:
//! the package installs its icon as `ramure` in the theme `hicolor`; a file of the same name in the
//! user's own icon folder is found first, at every size it exists in.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ramure_domain::desktop::model::app_icon::{Pixels, Png, SIZES};
use ramure_domain::desktop::ports::secondary::{IconImages, Launcher};

/// The folder of the icon in use, in the config folder, and the one that "Reset all" keeps for
/// its "Undo".
const FOLDER: &str = "app-icon";
const KEPT: &str = "app-icon.undo";
/// The name of the image chosen, and on Linux the copies made for the launcher, in the folder.
const NAME_FILE: &str = "name.txt";
const LAUNCHER_FILE: &str = "launcher.txt";

/// Where the icon is kept. A folder that the system does not name comes with its reason.
pub struct IconFolder {
    /// The config folder of Ramure, created if needed.
    pub config: Result<PathBuf, String>,
    /// The theme `hicolor` of the user's own icons; none where the launcher keeps the icon of the
    /// installer (13.7).
    pub theme: Option<Result<PathBuf, String>>,
}

impl IconFolder {
    fn folder(&self, name: &str) -> Result<PathBuf, String> {
        let config = self.config.clone().and_then(|dir| fs::create_dir_all(&dir).map(|()| dir).map_err(|e| e.to_string()));
        let config = config.map_err(|e| format!("The settings folder could not be opened. Check that it can be written, then try again. ({e})"))?;
        Ok(config.join(name))
    }

    /// Takes the image in use away, in the way given.
    fn take_away(&self, away: impl FnOnce(&Path) -> io::Result<()>) -> Result<(), String> {
        let dir = self.folder(FOLDER)?;
        if !dir.exists() {
            return Ok(());
        }
        away(&dir).map_err(|e| format!("The icon in {} could not be removed. Check that this folder can be written, then try again. ({e})", dir.display()))
    }
}

fn png_file(dir: &Path, size: u32) -> PathBuf {
    dir.join(format!("{size}.png"))
}

impl IconImages for IconFolder {
    fn save(&self, name: &str, images: &[Png]) -> Result<(), String> {
        let dir = self.folder(FOLDER)?;
        let write = || {
            fs::create_dir_all(&dir)?;
            for png in images {
                fs::write(png_file(&dir, png.size), &png.bytes)?;
            }
            fs::write(dir.join(NAME_FILE), name)
        };
        write().map_err(|e: io::Error| format!("The icon could not be saved in {}. Check that this folder can be written, then choose the image again. ({e})", dir.display()))
    }

    fn name(&self) -> Option<String> {
        fs::read_to_string(self.folder(FOLDER).ok()?.join(NAME_FILE)).ok()
    }

    fn image(&self, size: u32) -> Result<Vec<u8>, String> {
        fs::read(png_file(&self.folder(FOLDER)?, size)).map_err(|e| e.to_string())
    }

    fn delete(&self) -> Result<(), String> {
        self.take_away(|dir| fs::remove_dir_all(dir))
    }

    fn set_aside(&self) -> Result<(), String> {
        let kept = self.folder(KEPT)?;
        self.take_away(|dir| fs::rename(dir, kept))
    }

    fn is_set_aside(&self) -> Result<bool, String> {
        Ok(self.folder(KEPT)?.exists())
    }

    fn bring_back(&self) -> Result<(), String> {
        let (kept, dir) = (self.folder(KEPT)?, self.folder(FOLDER)?);
        let _ = fs::remove_dir_all(&dir);
        fs::rename(&kept, &dir).map_err(|e| e.to_string())
    }

    fn drop_aside(&self) {
        if let Ok(kept) = self.folder(KEPT) {
            let _ = fs::remove_dir_all(kept);
        }
    }

    fn pixels(&self, png: &[u8], side: u32) -> Result<Pixels, String> {
        decode(png, side)
    }
}

impl Launcher for IconFolder {
    /// A file of that name that Ramure did not write, one of the user's own, is left as it is.
    fn follow(&self) -> Result<(), String> {
        let Some(theme) = &self.theme else { return Ok(()) };
        let dir = self.folder(FOLDER)?;
        let theme = theme.as_ref().map_err(|e| format!("The windows use this icon, but the dock keeps the Ramure icon: the folder of the icons of the desktop could not be found. Choose the image again. ({e})"))?;
        let ours = written(&dir);
        let mut copies = Vec::new();
        let result = targets(theme).into_iter().try_for_each(|(target, size)| {
            if target.exists() && !ours.contains(&target) {
                return Ok(());
            }
            fs::create_dir_all(target.parent().expect("a file in a folder"))?;
            fs::copy(png_file(&dir, size), &target)?;
            copies.push(target);
            Ok::<(), io::Error>(())
        });
        let list: Vec<String> = ours.iter().chain(copies.iter()).filter(|p| p.exists()).map(|p| p.display().to_string()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        let _ = fs::write(dir.join(LAUNCHER_FILE), list.join("\n"));
        touch(theme);
        result.map_err(|e| format!("The windows use this icon, but the dock keeps the Ramure icon: {} could not be written. Check that this folder can be written, then choose the image again. ({e})", theme.display()))
    }

    /// Removes the copies that Ramure wrote, and nothing else.
    fn forget(&self) {
        let (Some(theme), Ok(dir)) = (&self.theme, self.folder(FOLDER)) else { return };
        for copy in written(&dir) {
            let _ = fs::remove_file(&copy);
            if let Ok(theme) = theme {
                prune(&copy, theme);
            }
        }
        let _ = fs::remove_file(dir.join(LAUNCHER_FILE));
        if let Ok(theme) = theme {
            touch(theme);
        }
    }
}

/// The folders of the theme where a copy goes, with the size of the image it takes: every
/// size drawn, and the one the package installs for a screen at twice the scale.
fn targets(theme: &Path) -> Vec<(PathBuf, u32)> {
    let mut folders: Vec<(String, u32)> = SIZES.iter().map(|&s| (format!("{s}x{s}"), s)).collect();
    folders.push(("256x256@2".into(), 512));
    folders.into_iter().map(|(dir, size)| (theme.join(dir).join("apps").join("ramure.png"), size)).collect()
}

/// The copies that Ramure wrote.
fn written(dir: &Path) -> Vec<PathBuf> {
    fs::read_to_string(dir.join(LAUNCHER_FILE)).unwrap_or_default().lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect()
}

/// The desktop reads its icons again when their folder changes.
fn touch(theme: &Path) {
    if let Ok(folder) = fs::File::open(theme) {
        let _ = folder.set_modified(std::time::SystemTime::now());
    }
}

/// Removes the folders of a copy that are left empty, up to the theme, which stays: a folder
/// that holds anything else is kept.
fn prune(copy: &Path, theme: &Path) {
    let mut folder = copy.parent();
    while let Some(dir) = folder {
        if dir == theme || !dir.starts_with(theme) || fs::remove_dir(dir).is_err() {
            break;
        }
        folder = dir.parent();
    }
}

/// Decodes a PNG into the pixels a window takes. `expected`: the side it must have.
fn decode(bytes: &[u8], expected: u32) -> Result<Pixels, String> {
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
    Ok(Pixels { side: expected, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn decodes_every_kind_of_png_to_rgba() {
        let rgba = decode(&png(4, png::ColorType::Rgba, &[1, 2, 3, 4]), 4).unwrap();
        assert_eq!(&rgba.rgba[..4], &[1, 2, 3, 4]);
        let rgb = decode(&png(4, png::ColorType::Rgb, &[1, 2, 3]), 4).unwrap();
        assert_eq!(&rgb.rgba[..4], &[1, 2, 3, 255]);
        let gray = decode(&png(4, png::ColorType::GrayscaleAlpha, &[9, 128]), 4).unwrap();
        assert_eq!(&gray.rgba[..4], &[9, 9, 9, 128]);
        assert_eq!(rgba.rgba.len(), 4 * 4 * 4);
    }

    #[test]
    fn refuses_a_png_of_another_size_or_not_a_png() {
        assert!(decode(&png(8, png::ColorType::Rgba, &[0, 0, 0, 0]), 4).is_err());
        assert!(decode(b"not a png", 4).is_err());
    }

    #[test]
    fn a_copy_at_every_size_and_at_twice_the_scale() {
        let targets = targets(Path::new("/home/u/.local/share/icons/hicolor"));
        assert!(targets.contains(&(PathBuf::from("/home/u/.local/share/icons/hicolor/32x32/apps/ramure.png"), 32)));
        assert!(targets.contains(&(PathBuf::from("/home/u/.local/share/icons/hicolor/128x128/apps/ramure.png"), 128)));
        assert!(targets.contains(&(PathBuf::from("/home/u/.local/share/icons/hicolor/256x256@2/apps/ramure.png"), 512)));
        assert_eq!(targets.len(), SIZES.len() + 1);
    }

    #[test]
    fn the_folders_left_empty_go_and_the_others_stay() {
        let theme = std::env::temp_dir().join(format!("ramure-launcher-{}", std::process::id())).join("hicolor");
        let ours = theme.join("32x32/apps/ramure.png");
        let shared = theme.join("48x48/apps/ramure.png");
        let other = theme.join("48x48/apps/other.png");
        for file in [&ours, &shared, &other] {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, b"png").unwrap();
        }
        for copy in [&ours, &shared] {
            fs::remove_file(copy).unwrap();
            prune(copy, &theme);
        }
        assert!(!theme.join("32x32").exists());
        assert!(other.exists());
        assert!(theme.exists());
        fs::remove_dir_all(theme.parent().unwrap()).unwrap();
    }

    /// A config folder and a theme of their own.
    fn scratch(label: &str) -> (PathBuf, IconFolder) {
        let root = std::env::temp_dir().join(format!("ramure-icon-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let folder = IconFolder { config: Ok(root.join("config/ramure")), theme: Some(Ok(root.join("icons/hicolor"))) };
        (root, folder)
    }

    fn images(pixel: u8) -> Vec<Png> {
        SIZES.map(|size| Png { size, bytes: png(size, png::ColorType::Grayscale, &[pixel]) }).to_vec()
    }

    #[test]
    fn the_image_is_kept_set_aside_and_brought_back() {
        let (root, icon) = scratch("kept");
        assert_eq!((icon.name(), icon.is_set_aside()), (None, Ok(false)));
        // Nothing to take away.
        assert_eq!((icon.delete(), icon.set_aside()), (Ok(()), Ok(())));
        icon.save("logo.png", &images(7)).unwrap();
        assert_eq!(icon.name().as_deref(), Some("logo.png"));
        let pixels = icon.pixels(&icon.image(256).unwrap(), 256).unwrap();
        assert_eq!((pixels.side, &pixels.rgba[..4]), (256, &[7, 7, 7, 255][..]));
        icon.set_aside().unwrap();
        assert_eq!((icon.name(), icon.is_set_aside()), (None, Ok(true)));
        icon.bring_back().unwrap();
        assert_eq!((icon.name().as_deref(), icon.is_set_aside()), (Some("logo.png"), Ok(false)));
        icon.delete().unwrap();
        assert!(icon.image(256).is_err() && icon.bring_back().is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_said() {
        let (root, icon) = scratch("refused");
        // A file where the folder goes.
        fs::create_dir_all(root.join("config/ramure")).unwrap();
        fs::write(root.join("config/ramure/app-icon"), "").unwrap();
        let error = icon.save("logo.png", &images(7)).unwrap_err();
        assert!(error.starts_with("The icon could not be saved in ") && error.contains("then choose the image again. ("), "{error}");
        fs::remove_dir_all(root).unwrap();
        let nowhere = IconFolder { config: Err("unknown path".into()), theme: None };
        assert_eq!(nowhere.delete(), Err("The settings folder could not be opened. Check that it can be written, then try again. (unknown path)".into()));
    }

    #[test]
    fn the_launcher_follows_the_image_and_leaves_the_files_of_the_user() {
        let (root, icon) = scratch("launcher");
        let theme = root.join("icons/hicolor");
        let own = theme.join("48x48/apps/ramure.png");
        fs::create_dir_all(own.parent().unwrap()).unwrap();
        fs::write(&own, "their own").unwrap();
        for pixel in [7, 9] {
            icon.save("logo.png", &images(pixel)).unwrap();
            assert_eq!(icon.follow(), Ok(()));
            // The second time, the copies are those of Ramure: they are replaced.
            assert_eq!(fs::read(theme.join("32x32/apps/ramure.png")).unwrap(), icon.image(32).unwrap());
            assert_eq!(fs::read(theme.join("256x256@2/apps/ramure.png")).unwrap(), icon.image(512).unwrap());
        }
        icon.forget();
        assert!(!theme.join("32x32").exists() && !theme.join("256x256@2").exists());
        assert_eq!(fs::read_to_string(&own).unwrap(), "their own");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_launcher_that_cannot_follow_says_so() {
        let (root, mut icon) = scratch("unfollowed");
        icon.save("logo.png", &images(7)).unwrap();
        fs::create_dir_all(root.join("icons")).unwrap();
        fs::write(root.join("icons/hicolor"), "").unwrap();
        let error = icon.follow().unwrap_err();
        assert!(error.starts_with("The windows use this icon, but the dock keeps the Ramure icon: ") && error.contains(" could not be written. "), "{error}");
        icon.theme = Some(Err("unknown path".into()));
        assert!(icon.follow().unwrap_err().ends_with("could not be found. Choose the image again. (unknown path)"));
        // Elsewhere than on Linux, the launcher keeps the icon of the installer.
        icon.theme = None;
        assert_eq!(icon.follow(), Ok(()));
        fs::remove_dir_all(root).unwrap();
    }
}
