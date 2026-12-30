//! What can be asked of Ramure about the other programs, its icon and its updates.

use std::sync::Arc;

use async_trait::async_trait;

use crate::desktop::model::app_icon::{Applied, Drawn, InUse, Pixels};
use crate::desktop::model::ide::Ide;
use crate::desktop::model::update::{Available, Failure, Progress, UpdateInfo};

/// Opens files and folders of this machine in other programs. An error says what to do.
pub trait OpenWithProgram: Send + Sync {
    /// Shows a folder that exists, such as that of a repository, in the file manager (guidelines,
    /// 9.2).
    fn show_folder(&self, path: &str) -> Result<(), String>;

    /// Opens a file (guidelines, 9.24): in `program` when one is given, else in the `editor` when
    /// the file is text, else in the program of the system.
    fn open_file(&self, path: &str, program: Option<&str>, editor: Option<&str>) -> Result<(), String>;

    /// Opens a web page in the browser of the system. Anything else than `http://` and `https://` is
    /// refused: the system would give it to another program.
    fn open_web(&self, address: &str) -> Result<(), String>;

    /// Whether a program can be found, for the settings and "Open with…" (guidelines, 9.18).
    fn finds(&self, program: &str) -> bool;

    /// A new folder for the copy of a remote file opened in another program (guidelines, 9.24): one
    /// per opening, so that two files of the same name, from two folders or two hosts, never meet.
    fn folder_for_a_copy(&self) -> Result<String, String>;

    /// What tells a save of a file apart. `None` while it is missing, as between the two steps of a
    /// save that writes a new file and renames it.
    fn stamp(&self, path: &str) -> Option<String>;

    /// Deletes the folders of copies given, on quitting (guidelines, 9.24): only those that
    /// `folder_for_a_copy` makes are touched.
    fn delete_copies(&self, folders: &[String]);
}

/// Opens the folder of a repository in an IDE (guidelines, 9.2 and 9.18, "IDE").
pub trait OpenInIde: Send + Sync {
    /// The IDEs found on this machine, each once. Slow: it reads many folders.
    fn installed(&self) -> Vec<Ide>;

    /// A program chosen by hand ("Add another…"), by its path or its name.
    fn chosen(&self, program: &str) -> Result<Ide, String>;

    /// Opens `folder` in the IDE whose command is `command`.
    fn open(&self, command: &[String], folder: &str) -> Result<(), String>;
}

/// Reads the clipboard of the system.
pub trait ReadClipboard: Send + Sync {
    /// Its text, for "Paste" in the text comparator (guidelines, 9.29). It may wait for the program
    /// that holds it.
    fn text(&self) -> Result<String, String>;
}

/// Replaces the icon of the application with an image of the user (guidelines, 13.7 and 9.18).
///
/// The windows are not here: whoever changes the icon gives them what `of_the_windows` then answers.
pub trait ChangeAppIcon: Send + Sync {
    /// The bytes of an image file the user chose, for the interface to draw it. A file over 20 MB is
    /// refused before it is read.
    fn read_image(&self, path: &str) -> Result<Vec<u8>, String>;

    /// The icon in use, or `None` for the Ramure icon.
    fn in_use(&self) -> Option<InUse>;

    /// The icon that the windows take, read once; `None` for the Ramure icon.
    fn of_the_windows(&self) -> Option<Arc<Pixels>>;

    /// As Ramure starts: reads the icon in use, if the user chose one. What `reset` kept goes: the
    /// notification that offers "Undo" went with the last run. The error is for the log.
    fn load(&self) -> Result<(), String>;

    /// Makes the image `name`, drawn at every size, the icon of the application, that of the launcher
    /// included. What `reset` kept is dropped.
    fn change(&self, name: &str, images: &[Drawn]) -> Result<Applied, String>;

    /// Brings back the Ramure icon. `keep`: the image is kept aside for `restore`.
    fn reset(&self, keep: bool) -> Result<(), String>;

    /// The "Undo" of "Reset all": the image kept aside becomes the icon again.
    fn restore(&self) -> Result<Applied, String>;
}

/// Replaces Ramure with a newer version (guidelines, 9.23).
///
/// Nothing here runs on its own: the interface decides when to check, and every other step follows a
/// click.
#[async_trait]
pub trait UpdateApp: Send + Sync {
    fn info(&self) -> UpdateInfo;

    /// Asks whether a newer version exists. The answer is kept for the download.
    async fn check(&self) -> Result<Option<Available>, Failure>;

    /// Downloads the version found and checks its signature. `Ok(false)`: the download was canceled.
    async fn download(&self, report: &mut (dyn FnMut(Progress) + Send)) -> Result<bool, Failure>;

    /// Stops the download in progress: what was received is dropped.
    fn cancel(&self);

    /// Installs the version downloaded. Once it returns, Ramure has to restart; on Windows it does
    /// not return, for the installer takes over and ends Ramure. After a failure the download is
    /// kept, so that the install can be tried again.
    async fn install(&self) -> Result<(), Failure>;
}
