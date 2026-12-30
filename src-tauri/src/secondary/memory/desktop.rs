use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use ramure_domain::desktop::model::app_icon::{Pixels, Png};
use ramure_domain::desktop::model::ide::Ide;
use ramure_domain::desktop::model::update::{Available, CheckFailed, DownloadFailed, InstallFailed};
use ramure_domain::desktop::ports::secondary::{IconImages, Ides, Launcher, LocalFiles, Looked, Programs, Release, Releases};

/// A file, by its bytes, or one of which only the size matters.
struct Kept {
    bytes: Vec<u8>,
    size: u64,
    modified: u128,
}

/// A machine in memory: its files, its folders and its programs. It remembers what it read, opened,
/// started and deleted.
#[derive(Default)]
pub struct MemoryMachine {
    files: Mutex<BTreeMap<PathBuf, Kept>>,
    folders: Mutex<Vec<PathBuf>>,
    /// Where each program is, by its name.
    programs: Vec<(&'static str, &'static str)>,
    /// Why the system starts nothing and creates nothing.
    refuses: Option<&'static str>,
    asked: Mutex<Vec<String>>,
}

impl MemoryMachine {
    pub fn file(self, path: &str, bytes: &[u8], modified: u128) -> Self {
        self.write(path, bytes, modified);
        self
    }

    /// A file of this size, whose bytes do not matter.
    pub fn sparse(self, path: &str, size: u64) -> Self {
        self.files.lock().unwrap().insert(path.into(), Kept { bytes: Vec::new(), size, modified: 0 });
        self
    }

    pub fn folder(self, path: &str) -> Self {
        self.folders.lock().unwrap().push(path.into());
        self
    }

    pub fn program(mut self, name: &'static str, path: &'static str) -> Self {
        self.programs.push((name, path));
        self
    }

    pub fn refusing(mut self, why: &'static str) -> Self {
        self.refuses = Some(why);
        self
    }

    pub fn write(&self, path: &str, bytes: &[u8], modified: u128) {
        let kept = Kept { bytes: bytes.to_vec(), size: bytes.len() as u64, modified };
        self.files.lock().unwrap().insert(path.into(), kept);
    }

    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    fn ask(&self, what: String) {
        self.asked.lock().unwrap().push(what);
    }

    fn answer(&self) -> Result<(), String> {
        self.refuses.map_or(Ok(()), |why| Err(why.into()))
    }

    fn at<T>(&self, path: &Path, read: impl Fn(&Kept) -> T) -> Result<T, String> {
        self.files.lock().unwrap().get(path).map(read).ok_or_else(|| "not found".into())
    }
}

impl Programs for MemoryMachine {
    fn find(&self, program: &str) -> Option<PathBuf> {
        self.programs.iter().find(|(name, _)| *name == program.trim()).map(|(_, path)| path.into())
    }

    fn open(&self, file: &Path, program: Option<&Path>) -> Result<(), String> {
        let with = program.map(|program| format!(" in {}", program.display())).unwrap_or_default();
        self.ask(format!("open {}{with}", file.display()));
        self.answer()
    }

    fn browse(&self, address: &str) -> Result<(), String> {
        self.ask(format!("browse {address}"));
        self.answer()
    }

    fn start(&self, program: &str, arguments: &[&str]) -> Result<(), String> {
        self.ask(format!("start {program} {}", arguments.join(" ")));
        self.answer()
    }
}

impl Ides for MemoryMachine {
    fn installed(&self) -> Vec<Ide> {
        self.programs.iter().map(|(_, path)| Ide::by_hand(Path::new(path), None)).collect()
    }

    fn icon(&self, _: &Path, name: &str) -> Option<String> {
        Some(format!("icon of {name}"))
    }
}

impl LocalFiles for MemoryMachine {
    fn is_file(&self, path: &Path) -> bool {
        self.files.lock().unwrap().contains_key(path)
    }

    fn is_folder(&self, path: &Path) -> bool {
        self.folders.lock().unwrap().iter().any(|folder| folder == path)
    }

    fn look(&self, path: &Path) -> Result<Looked, String> {
        self.at(path, |kept| Looked { size: kept.size, modified: Some(kept.modified) })
    }

    fn read(&self, file: &Path) -> Result<Vec<u8>, String> {
        self.ask(format!("read {}", file.display()));
        self.at(file, |kept| kept.bytes.clone())
    }

    fn start_of(&self, file: &Path, length: u64) -> Result<Vec<u8>, String> {
        self.at(file, |kept| kept.bytes.iter().copied().take(length as usize).collect())
    }

    fn create_folder(&self, folder: &Path) -> Result<(), String> {
        self.answer()?;
        self.folders.lock().unwrap().push(folder.into());
        Ok(())
    }

    fn delete_folder(&self, folder: &Path) {
        self.ask(format!("delete {}", folder.display()));
        self.folders.lock().unwrap().retain(|kept| kept != folder);
    }
}

/// The icon of the user in memory, by the name of its image, and the launcher that follows it. A PNG
/// is a text, `logo 256`: its pixels are that text.
#[derive(Default)]
pub struct MemoryIcon {
    used: Mutex<Option<(String, Vec<Png>)>>,
    aside: Mutex<Option<(String, Vec<Png>)>>,
    /// Why the launcher keeps the icon of the package.
    launcher: Option<&'static str>,
    refuses: Mutex<Option<&'static str>>,
    asked: Mutex<Vec<String>>,
}

impl MemoryIcon {
    fn image_of(name: &str) -> (String, Vec<Png>) {
        let sizes = ramure_domain::desktop::model::app_icon::SIZES;
        (name.into(), sizes.map(|size| Png { size, bytes: format!("{name} {size}").into() }).to_vec())
    }

    pub fn used(self, name: &str) -> Self {
        *self.used.lock().unwrap() = Some(Self::image_of(name));
        self
    }

    pub fn aside(self, name: &str) -> Self {
        *self.aside.lock().unwrap() = Some(Self::image_of(name));
        self
    }

    pub fn launcher_keeps(mut self, why: &'static str) -> Self {
        self.launcher = Some(why);
        self
    }

    /// From now on, nothing can be written, for this reason.
    pub fn refuse(&self, why: &'static str) {
        *self.refuses.lock().unwrap() = Some(why);
    }

    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    fn write(&self, what: &str, name: &str) -> Result<(), String> {
        if let Some(why) = *self.refuses.lock().unwrap() {
            return Err(why.into());
        }
        self.asked.lock().unwrap().push(format!("{what} {name}").trim_end().into());
        Ok(())
    }
}

impl IconImages for MemoryIcon {
    fn save(&self, name: &str, images: &[Png]) -> Result<(), String> {
        self.write("save", name)?;
        *self.used.lock().unwrap() = Some((name.into(), images.to_vec()));
        Ok(())
    }

    fn name(&self) -> Option<String> {
        self.used.lock().unwrap().as_ref().map(|(name, _)| name.clone())
    }

    fn image(&self, size: u32) -> Result<Vec<u8>, String> {
        let used = self.used.lock().unwrap();
        let images = used.iter().flat_map(|(_, images)| images);
        images.clone().find(|png| png.size == size).map(|png| png.bytes.clone()).ok_or_else(|| "not found".into())
    }

    fn delete(&self) -> Result<(), String> {
        let Some(name) = self.name() else { return Ok(()) };
        self.write("delete", &name)?;
        *self.used.lock().unwrap() = None;
        Ok(())
    }

    fn set_aside(&self) -> Result<(), String> {
        let Some(name) = self.name() else { return Ok(()) };
        self.write("set aside", &name)?;
        *self.aside.lock().unwrap() = self.used.lock().unwrap().take();
        Ok(())
    }

    fn is_set_aside(&self) -> Result<bool, String> {
        Ok(self.aside.lock().unwrap().is_some())
    }

    fn bring_back(&self) -> Result<(), String> {
        let name = self.aside.lock().unwrap().as_ref().map(|(name, _)| name.clone()).unwrap_or_default();
        self.write("bring back", &name)?;
        *self.used.lock().unwrap() = self.aside.lock().unwrap().take();
        Ok(())
    }

    fn drop_aside(&self) {
        let _ = self.write("drop aside", "");
        *self.aside.lock().unwrap() = None;
    }

    fn pixels(&self, png: &[u8], side: u32) -> Result<Pixels, String> {
        if png.starts_with(b"not a png") { Err("not a png".into()) } else { Ok(Pixels { side, rgba: png.to_vec() }) }
    }
}

impl Launcher for MemoryIcon {
    fn follow(&self) -> Result<(), String> {
        let _ = self.write("launcher follows", &self.name().unwrap_or_default());
        self.launcher.map_or(Ok(()), |why| Err(why.into()))
    }

    fn forget(&self) {
        let _ = self.write("launcher forgets", &self.name().unwrap_or_default());
    }
}

/// The releases in memory. They remember what was downloaded and installed.
#[derive(Default)]
pub struct MemoryReleases {
    last: Mutex<Option<MemoryRelease>>,
    fails: Mutex<Option<CheckFailed>>,
    asked: Arc<Mutex<Vec<String>>>,
}

impl MemoryReleases {
    pub fn publish(&self, last: Option<MemoryRelease>) {
        *self.last.lock().unwrap() = last.map(|release| MemoryRelease { asked: self.asked.clone(), ..release });
    }

    pub fn fail(&self, why: CheckFailed) {
        *self.fails.lock().unwrap() = Some(why);
    }

    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

#[async_trait]
impl Releases for MemoryReleases {
    async fn newer(&self) -> Result<Option<Arc<dyn Release>>, CheckFailed> {
        if let Some(why) = self.fails.lock().unwrap().clone() {
            return Err(why);
        }
        Ok(self.last.lock().unwrap().clone().map(|release| Arc::new(release) as Arc<dyn Release>))
    }
}

/// A release whose installer comes in parts of three bytes.
#[derive(Clone)]
pub struct MemoryRelease {
    pub version: &'static str,
    pub downloaded: Result<&'static str, DownloadFailed>,
    pub installed: Result<(), InstallFailed>,
    /// It lets others work between two parts.
    pub slow: bool,
    /// The parts after the first never come.
    pub endless: bool,
    pub asked: Arc<Mutex<Vec<String>>>,
}

impl MemoryRelease {
    pub fn of(version: &'static str) -> Self {
        MemoryRelease { version, downloaded: Ok("setup!"), installed: Ok(()), slow: false, endless: false, asked: Arc::default() }
    }
}

#[async_trait]
impl Release for MemoryRelease {
    fn announced(&self) -> Available {
        Available { version: self.version.into(), published: Some(1000) }
    }

    async fn download(&self, received: &mut (dyn FnMut(u64, Option<u64>) + Send)) -> Result<Vec<u8>, DownloadFailed> {
        self.asked.lock().unwrap().push(format!("download {}", self.version));
        let installer = self.downloaded.clone()?.as_bytes();
        for part in installer.chunks(3) {
            received(part.len() as u64, Some(installer.len() as u64));
            if self.endless {
                std::future::pending::<()>().await;
            }
            if self.slow {
                tokio::task::yield_now().await;
            }
        }
        Ok(installer.to_vec())
    }

    async fn install(&self, installer: Arc<Vec<u8>>) -> Result<(), InstallFailed> {
        self.asked.lock().unwrap().push(format!("install {}: {}", self.version, String::from_utf8_lossy(&installer)));
        self.installed.clone()
    }
}
