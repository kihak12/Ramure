use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use ramure_domain::shared::ports::secondary::{Clock, FileManager, Ids};

/// A clock and identifiers that count: 1, 2, 3…
#[derive(Default)]
pub struct Counter(AtomicI64);

impl Clock for Counter {
    fn now(&self) -> i64 {
        self.0.fetch_add(1, Ordering::Relaxed) + 1
    }
}

impl Ids for Counter {
    fn new_id(&self) -> String {
        format!("id-{}", self.now())
    }
}

/// A file manager that remembers the folders it showed.
#[derive(Clone, Default)]
pub struct MemoryFileManager(Arc<Mutex<Vec<PathBuf>>>);

impl MemoryFileManager {
    pub fn shown(&self) -> Vec<PathBuf> {
        self.0.lock().unwrap().clone()
    }
}

impl FileManager for MemoryFileManager {
    fn show(&self, folder: &Path) -> Result<(), String> {
        self.0.lock().unwrap().push(folder.to_path_buf());
        Ok(())
    }
}
