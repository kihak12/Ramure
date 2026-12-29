//! What Ramure does with the files. Only `compose` names these: the others use the primary ports.

pub mod browse_files;
pub mod connect_to_host;
pub mod transfer_files;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::files::model::error::FsError;
use crate::files::model::place::Place;
use crate::files::ports::secondary::FileSystem;

/// The places of the panes: this machine, and the connections opened for them.
pub struct Places {
    here: Arc<dyn FileSystem>,
    /// By the id the interface names them with.
    remotes: Mutex<HashMap<u32, Arc<dyn FileSystem>>>,
    next_id: AtomicU32,
}

impl Places {
    pub fn of(here: Arc<dyn FileSystem>) -> Self {
        Places { here, remotes: Mutex::default(), next_id: AtomicU32::default() }
    }

    pub fn at(&self, place: Place) -> Result<Arc<dyn FileSystem>, FsError> {
        match place {
            Place::Local => Ok(self.here.clone()),
            Place::Remote { id } => {
                let remotes = self.remotes.lock().map_err(|_| FsError::other("The state of the connections is unavailable. Restart Ramure."))?;
                remotes.get(&id).cloned().ok_or(FsError::Lost)
            }
        }
    }

    /// Keeps a connection that has just opened. Its id.
    pub fn add(&self, remote: Arc<dyn FileSystem>) -> Result<u32, String> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        self.remotes.lock().map_err(|_| "The state of the connections is unavailable. Restart Ramure.".to_string())?.insert(id, remote);
        Ok(id)
    }

    /// Forgets a connection, and gives it back to be closed; none if it was already forgotten.
    pub fn remove(&self, id: u32) -> Result<Option<Arc<dyn FileSystem>>, String> {
        Ok(self.remotes.lock().map_err(|_| "The state of the connections is unavailable.".to_string())?.remove(&id))
    }
}
