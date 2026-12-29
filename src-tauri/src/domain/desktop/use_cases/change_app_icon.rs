use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::desktop::model::app_icon::{Applied, Drawn, InUse, MARK_SIZE, MAX_FILE, PREVIEW_SIZE, Pixels, WINDOW_SIZE, data_url, every_size};
use crate::desktop::ports::primary::ChangeAppIcon;
use crate::desktop::ports::secondary::{IconImages, Launcher, LocalFiles};

pub struct AppIcon {
    images: Arc<dyn IconImages>,
    launcher: Arc<dyn Launcher>,
    files: Arc<dyn LocalFiles>,
    /// Decoded once for the windows that open.
    windows: Mutex<Option<Arc<Pixels>>>,
}

impl AppIcon {
    pub fn new(images: Arc<dyn IconImages>, launcher: Arc<dyn Launcher>, files: Arc<dyn LocalFiles>) -> Self {
        AppIcon { images, launcher, files, windows: Mutex::default() }
    }

    /// The image in use, for the windows. The error is the reason.
    fn read(&self) -> Result<Pixels, String> {
        self.images.pixels(&self.images.image(WINDOW_SIZE)?, WINDOW_SIZE)
    }

    fn show(&self, icon: Option<Pixels>) {
        *self.windows.lock().unwrap() = icon.map(Arc::new);
    }

    /// The image that was just saved shows: a launcher that cannot take it does not undo that.
    fn apply(&self, icon: Pixels) -> Applied {
        self.show(Some(icon));
        Applied { launcher: self.launcher.follow().err() }
    }
}

impl ChangeAppIcon for AppIcon {
    fn read_image(&self, path: &str) -> Result<Vec<u8>, String> {
        let (file, unread) = (Path::new(path), |e| format!("The file could not be read. Choose another image. ({e})"));
        if self.files.look(file).map_err(unread)?.size > MAX_FILE {
            return Err("This image is larger than 20 MB. Choose a smaller one.".into());
        }
        self.files.read(file).map_err(unread)
    }

    fn in_use(&self) -> Option<InUse> {
        let name = self.images.name()?;
        let url = |size| self.images.image(size).ok().map(|png| data_url(&png));
        Some(InUse { name: name.trim().to_string(), preview: url(PREVIEW_SIZE)?, mark: url(MARK_SIZE)? })
    }

    fn of_the_windows(&self) -> Option<Arc<Pixels>> {
        self.windows.lock().unwrap().clone()
    }

    fn load(&self) -> Result<(), String> {
        self.images.drop_aside();
        // Without this size, the user chose no image.
        let Ok(png) = self.images.image(WINDOW_SIZE) else { return Ok(()) };
        self.show(Some(self.images.pixels(&png, WINDOW_SIZE)?));
        Ok(())
    }

    fn change(&self, name: &str, images: &[Drawn]) -> Result<Applied, String> {
        let images = every_size(images)?;
        let of_windows = images.iter().find(|png| png.size == WINDOW_SIZE).expect("a size of SIZES");
        let icon = self
            .images
            .pixels(&of_windows.bytes, WINDOW_SIZE)
            .map_err(|e| format!("The image could not be drawn. Choose another one. ({e})"))?;
        self.images.save(name.trim(), &images)?;
        self.images.drop_aside();
        Ok(self.apply(icon))
    }

    fn reset(&self, keep: bool) -> Result<(), String> {
        self.launcher.forget();
        self.images.drop_aside();
        if keep { self.images.set_aside() } else { self.images.delete() }?;
        self.show(None);
        Ok(())
    }

    fn restore(&self) -> Result<Applied, String> {
        if !self.images.is_set_aside()? {
            return Ok(Applied::default());
        }
        let icon = self.images.bring_back().and_then(|()| self.read());
        Ok(self.apply(icon.map_err(|e| format!("The icon could not be brought back. Choose the image again. ({e})"))?))
    }
}

#[cfg(test)]
mod tests {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;

    use super::*;
    use crate::desktop::model::app_icon::SIZES;
    use crate::memory::desktop::{MemoryIcon, MemoryMachine};

    /// The image `name` as the interface draws it: in memory, a PNG is a text that says its size.
    fn drawn(name: &str) -> Vec<Drawn> {
        SIZES.iter().map(|size| Drawn { size: *size, png: STANDARD.encode(format!("{name} {size}")) }).collect()
    }

    fn icon(images: MemoryIcon) -> (AppIcon, Arc<MemoryIcon>) {
        let images = Arc::new(images);
        (AppIcon::new(images.clone(), images.clone(), Arc::new(MemoryMachine::default())), images)
    }

    /// The image that the windows show; none for the Ramure icon.
    fn shown(icon: &AppIcon) -> Option<String> {
        icon.of_the_windows().map(|pixels| String::from_utf8(pixels.rgba.clone()).unwrap())
    }

    #[test]
    fn a_file_too_large_is_refused_before_it_is_read() {
        let machine = MemoryMachine::default().file("/a.png", b"png", 0).sparse("/limit.png", MAX_FILE).sparse("/large.png", MAX_FILE + 1);
        let machine = Arc::new(machine);
        let images = Arc::new(MemoryIcon::default());
        let icon = AppIcon::new(images.clone(), images, machine.clone());
        assert_eq!(icon.read_image("/a.png"), Ok(b"png".to_vec()));
        assert_eq!(icon.read_image("/large.png"), Err("This image is larger than 20 MB. Choose a smaller one.".into()));
        assert_eq!(machine.asked(), ["read /a.png"]);
        assert!(icon.read_image("/limit.png").is_ok());
        assert_eq!(icon.read_image("/gone.png"), Err("The file could not be read. Choose another image. (not found)".into()));
    }

    #[test]
    fn an_image_becomes_the_icon_of_the_windows_and_of_the_launcher() {
        let (icon, images) = icon(MemoryIcon::default());
        assert_eq!((icon.in_use(), shown(&icon)), (None, None));
        assert_eq!(icon.change(" logo.png ", &drawn("logo")), Ok(Applied::default()));
        assert_eq!(images.asked(), ["save logo.png", "drop aside", "launcher follows logo.png"]);
        let url = |size: u32| data_url(format!("logo {size}").as_bytes());
        assert_eq!(icon.in_use(), Some(InUse { name: "logo.png".into(), preview: url(64), mark: url(128) }));
        assert_eq!(shown(&icon).as_deref(), Some("logo 256"));
        assert_eq!(icon.of_the_windows().unwrap().side, 256);
    }

    #[test]
    fn an_image_that_cannot_be_used_changes_nothing() {
        let (icon, images) = icon(MemoryIcon::default().used("old").aside("older"));
        icon.load().unwrap();
        let unchanged = |error: &str, images: Result<Applied, String>| {
            assert_eq!(images, Err(error.to_string()));
            assert_eq!(shown(&icon).as_deref(), Some("old 256"));
        };
        let mut unreadable = drawn("logo");
        unreadable[5].png = STANDARD.encode("not a png");
        unchanged("The image could not be drawn. Choose another one. (not a png)", icon.change("logo.png", &unreadable));
        unchanged("The image could not be prepared at 16 px. Choose it again.", icon.change("logo.png", &unreadable[1..]));
        assert_eq!(images.asked(), ["drop aside"]);
        images.refuse("The icon could not be saved in /config.");
        unchanged("The icon could not be saved in /config.", icon.change("logo.png", &drawn("logo")));
    }

    #[test]
    fn a_launcher_that_keeps_its_icon_is_said() {
        let (icon, _) = icon(MemoryIcon::default().launcher_keeps("The dock keeps the Ramure icon."));
        let applied = Ok(Applied { launcher: Some("The dock keeps the Ramure icon.".into()) });
        assert_eq!(icon.change("logo.png", &drawn("logo")), applied);
        // The windows have the new one all the same.
        assert_eq!(shown(&icon).as_deref(), Some("logo 256"));
        icon.reset(true).unwrap();
        assert_eq!(icon.restore(), applied);
    }

    #[test]
    fn a_reset_brings_back_the_ramure_icon() {
        let (icon, images) = icon(MemoryIcon::default().used("logo").aside("older"));
        icon.load().unwrap();
        assert_eq!(icon.reset(false), Ok(()));
        // The launcher first: what it was given is noted with the image.
        assert_eq!(images.asked(), ["drop aside", "launcher forgets logo", "drop aside", "delete logo"]);
        assert_eq!((icon.in_use(), shown(&icon)), (None, None));
        // Nothing was kept for an "Undo".
        assert_eq!(icon.restore(), Ok(Applied::default()));
        assert_eq!(shown(&icon), None);
        // Without an image, there is nothing to do.
        assert_eq!((icon.reset(false), icon.reset(true)), (Ok(()), Ok(())));
    }

    #[test]
    fn the_undo_of_a_reset_brings_back_the_image() {
        let (icon, images) = icon(MemoryIcon::default().used("logo"));
        icon.load().unwrap();
        assert_eq!(icon.reset(true), Ok(()));
        assert_eq!((icon.in_use(), shown(&icon)), (None, None));
        assert_eq!(icon.restore(), Ok(Applied::default()));
        assert_eq!(images.asked()[3..], ["set aside logo", "bring back logo", "launcher follows logo"]);
        assert_eq!((icon.in_use().unwrap().name.as_str(), shown(&icon).as_deref()), ("logo", Some("logo 256")));
    }

    #[test]
    fn what_a_reset_kept_goes_with_the_next_image() {
        let (icon, _) = icon(MemoryIcon::default().used("logo"));
        icon.reset(true).unwrap();
        icon.change("other.png", &drawn("other")).unwrap();
        assert_eq!(icon.restore(), Ok(Applied::default()));
        assert_eq!(shown(&icon).as_deref(), Some("other 256"));
    }

    #[test]
    fn a_reset_or_its_undo_that_fails_is_said() {
        let (icon, images) = icon(MemoryIcon::default().used("logo"));
        icon.load().unwrap();
        images.refuse("The icon in /config could not be removed.");
        for keep in [false, true] {
            assert_eq!(icon.reset(keep), Err("The icon in /config could not be removed.".into()));
            assert_eq!(shown(&icon).as_deref(), Some("logo 256"));
        }
        let (icon, images) = self::icon(MemoryIcon::default().aside("logo"));
        images.refuse("access denied");
        assert_eq!(icon.restore(), Err("The icon could not be brought back. Choose the image again. (access denied)".into()));
        let (icon, _) = self::icon(MemoryIcon::default().aside("not a png"));
        assert_eq!(icon.restore(), Err("The icon could not be brought back. Choose the image again. (not a png)".into()));
        assert_eq!(shown(&icon), None);
    }

    #[test]
    fn the_icon_is_there_as_ramure_starts() {
        let (icon, images) = icon(MemoryIcon::default().used("logo").aside("older"));
        assert_eq!(icon.load(), Ok(()));
        assert_eq!(shown(&icon).as_deref(), Some("logo 256"));
        // The notification that offered "Undo" went with the last run.
        assert_eq!((images.asked(), images.is_set_aside()), (vec!["drop aside".to_string()], Ok(false)));
        let (icon, _) = self::icon(MemoryIcon::default());
        assert_eq!((icon.load(), shown(&icon)), (Ok(()), None));
        let (icon, _) = self::icon(MemoryIcon::default().used("not a png"));
        assert_eq!((icon.load(), shown(&icon)), (Err("not a png".into()), None));
    }
}
