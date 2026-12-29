use serde::{Deserialize, Serialize};

/// A place files live in: this machine, or a connection opened for a pane.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Place {
    Local,
    Remote { id: u32 },
}
