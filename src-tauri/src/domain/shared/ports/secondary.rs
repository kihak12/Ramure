//! What every context may need from outside.

use std::path::Path;

pub trait Clock: Send + Sync {
    /// Now, in Unix milliseconds.
    fn now(&self) -> i64;

    /// The milliseconds since `started`; none if the clock was set back.
    fn since(&self, started: i64) -> f64 {
        (self.now() - started).max(0) as f64
    }
}

pub trait Ids: Send + Sync {
    /// An identifier that no other machine makes either: a future synchronization relies on it.
    fn new_id(&self) -> String;
}

/// The file manager of the system.
pub trait FileManager: Send + Sync {
    /// Shows a folder that exists. The error says what to do: open it by hand.
    fn show(&self, folder: &Path) -> Result<(), String>;
}
