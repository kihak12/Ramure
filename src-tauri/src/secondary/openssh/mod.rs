//! The files of OpenSSH, in `~/.ssh`: the keys, and the hosts of `config`.

mod key_files;
mod ssh_config;

use std::path::PathBuf;

use ramure_domain::shared::model::user::User;

/// The files of this user.
pub struct OpenSsh(pub User);

impl OpenSsh {
    fn folder(&self) -> Result<PathBuf, String> {
        self.0.ssh_folder()
    }
}
