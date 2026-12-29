//! What Ramure does with the hosts. Only `compose` names these: the others use the primary ports.

pub mod exchange_hosts;
pub mod manage_hosts;
pub mod manage_keys;
pub mod manage_secrets;

use std::sync::Arc;

use crate::hosts::model::host::Host;
use crate::hosts::ports::secondary::HostBook;
use crate::shared::ports::secondary::{Clock, Ids};

/// The host book, and what a host receives as it enters it.
#[derive(Clone)]
pub struct Book {
    pub hosts: Arc<dyn HostBook>,
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
}

impl Book {
    /// Creates the host if it has no identifier, updates it otherwise. Returns the saved host.
    pub fn save(&self, host: Host) -> Result<Host, String> {
        let mut host = host.checked()?;
        if host.id.is_empty() {
            host.id = self.ids.new_id();
        }
        host.updated_at = self.clock.now();
        self.hosts.write(&host)?;
        Ok(host)
    }
}
