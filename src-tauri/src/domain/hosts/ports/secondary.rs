//! What the host book needs from outside.

use crate::hosts::model::hostfile::Found;

/// The files that an import and an export of hosts read and write on this machine: the file or the
/// folder the user chose, and the keys that the hosts point to. An error is a sentence for the user.
pub trait HostFiles: Send + Sync {
    fn read_text(&self, path: &str) -> Result<String, String>;
    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String>;
    fn write_text(&self, path: &str, text: &str) -> Result<(), String>;
    fn is_folder(&self, path: &str) -> bool;
    /// The files of a folder that hold text, by name; the hidden ones and the folders are left out.
    fn texts_of(&self, folder: &str) -> Result<Vec<(String, String)>, String>;
    /// Says of each host whether its key is on this machine.
    fn find_keys(&self, found: &mut [Found]);
    /// Says of each host what the import does with its key, a PuTTY key above all.
    fn plan_keys(&self, found: &mut [Found]);
}
