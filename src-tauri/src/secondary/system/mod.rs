//! This machine: its user, its clock, its files and its programs.

pub mod app_icon;
mod clipboard;
pub mod files;
mod ides;
pub mod imports;
mod programs;

use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use ramure_domain::shared::model::user::User;
use ramure_domain::shared::ports::secondary::{Clock, FileManager, Ids};

/// The user who runs Ramure.
pub fn user() -> User {
    User {
        name: std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default(),
        home: std::env::home_dir(),
    }
}

pub struct System;

impl Clock for System {
    fn now(&self) -> i64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
    }
}

impl Ids for System {
    fn new_id(&self) -> String {
        uuid::Uuid::new_v4().to_string()
    }
}

/// File Explorer on Windows, `open` on macOS, the default file manager elsewhere (`xdg-open`).
impl FileManager for System {
    fn show(&self, folder: &Path) -> Result<(), String> {
        let (program, target) = if cfg!(windows) {
            // File Explorer reads a path with forward slashes as a name: it opens Documents instead.
            ("explorer", folder.display().to_string().replace('/', "\\"))
        } else if cfg!(target_os = "macos") {
            ("open", folder.display().to_string())
        } else {
            ("xdg-open", folder.display().to_string())
        };
        let started = Command::new(program).arg(&target).spawn();
        started
            .map(|_| ())
            .map_err(|e| format!("The file manager could not open the folder: open “{}” by hand. ({e})", folder.display()))
    }
}
