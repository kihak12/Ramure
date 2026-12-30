//! What the icon, the updates and the other programs need from this machine and from the releases.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;

use crate::desktop::model::app_icon::{Pixels, Png};
use crate::desktop::model::ide::Ide;
use crate::desktop::model::update::{Available, CheckFailed, DownloadFailed, InstallFailed};

/// The programs of this machine. An error is the reason of the system.
pub trait Programs: Send + Sync {
    /// Where `program` is: a path or a bare name, read as a terminal reads it, so that its
    /// extension may be left out on Windows.
    fn find(&self, program: &str) -> Option<PathBuf>;

    /// Opens `file` in `program`, its only argument, or in the program that the system gives it.
    fn open(&self, file: &Path, program: Option<&Path>) -> Result<(), String>;

    /// Opens the web page at `address` in the browser of the system.
    fn browse(&self, address: &str) -> Result<(), String>;

    /// Starts a program that runs on its own, apart from Ramure.
    fn start(&self, program: &str, arguments: &[&str]) -> Result<(), String>;
}

/// The IDEs of this machine.
pub trait Ides: Send + Sync {
    /// Those of a known list that are found, each once, in the order of the list.
    fn installed(&self) -> Vec<Ide>;

    /// The icon that comes with a program, as a `data:` URL.
    fn icon(&self, program: &Path, name: &str) -> Option<String>;
}

/// What a file of this machine is, without reading it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Looked {
    pub size: u64,
    /// In Unix milliseconds; none when the system does not say.
    pub modified: Option<u128>,
}

/// The files of this machine, as far as another program needs them. An error is the reason of the
/// system.
pub trait LocalFiles: Send + Sync {
    fn is_file(&self, path: &Path) -> bool;
    fn is_folder(&self, path: &Path) -> bool;
    fn look(&self, path: &Path) -> Result<Looked, String>;
    fn read(&self, file: &Path) -> Result<Vec<u8>, String>;
    /// The first `length` bytes of a file, or all of it when it is shorter.
    fn start_of(&self, file: &Path, length: u64) -> Result<Vec<u8>, String>;
    /// With the folders that lead to it.
    fn create_folder(&self, folder: &Path) -> Result<(), String>;
    /// With what it holds. What cannot be deleted stays.
    fn delete_folder(&self, folder: &Path);
}

/// The clipboard of the system.
pub trait Clipboard: Send + Sync {
    /// Its text; none when it holds something else, or nothing.
    fn text(&self) -> Result<Option<String>, String>;
}

/// The images of the icon that the user chose: those in use, and those set aside for an "Undo".
pub trait IconImages: Send + Sync {
    /// Makes this image, at every size, the one in use. The error says what to do.
    fn save(&self, name: &str, images: &[Png]) -> Result<(), String>;

    /// The name of the image in use; none when there is none.
    fn name(&self) -> Option<String>;

    /// One size of the image in use. The error is the reason of the system.
    fn image(&self, size: u32) -> Result<Vec<u8>, String>;

    /// Deletes the image in use, if there is one. The error says what to do.
    fn delete(&self) -> Result<(), String>;

    /// Sets the image in use aside, if there is one. The error says what to do.
    fn set_aside(&self) -> Result<(), String>;

    fn is_set_aside(&self) -> Result<bool, String>;

    /// The image set aside is the one in use again, in place of any other. The error is the reason
    /// of the system.
    fn bring_back(&self) -> Result<(), String>;

    /// Deletes the image set aside, if there is one.
    fn drop_aside(&self);

    /// The pixels of a PNG, which has to be a square of this side. The error is the reason.
    fn pixels(&self, png: &[u8], side: u32) -> Result<Pixels, String>;
}

/// The launcher of the desktop: its dock and its list of applications.
pub trait Launcher: Send + Sync {
    /// Gives it the image in use, where it takes one. The error says what it keeps showing, and what
    /// to do.
    fn follow(&self) -> Result<(), String>;

    /// Brings back the icon of the package. To be done while the image is still in use.
    fn forget(&self);
}

/// The releases of Ramure.
#[async_trait]
pub trait Releases: Send + Sync {
    /// The last one, when it is newer than this copy.
    async fn newer(&self) -> Result<Option<Arc<dyn Release>>, CheckFailed>;
}

/// A release that is newer than this copy.
#[async_trait]
pub trait Release: Send + Sync {
    fn announced(&self) -> Available;

    /// Its installer, once its signature is verified. `received` is told the size of each part, and
    /// that of the whole when it is known. Dropping the answer stops the download.
    async fn download(&self, received: &mut (dyn FnMut(u64, Option<u64>) + Send)) -> Result<Vec<u8>, DownloadFailed>;

    /// Runs its installer, which may wait for the user.
    async fn install(&self, installer: Arc<Vec<u8>>) -> Result<(), InstallFailed>;
}
