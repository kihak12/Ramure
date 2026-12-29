//! The files of OpenSSH, in `~/.ssh`: the keys, the hosts of `config`, and the servers of
//! `known_hosts`.

mod key_files;
mod known_hosts;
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
