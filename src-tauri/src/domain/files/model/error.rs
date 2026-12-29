use serde::Serialize;

/// Why a command failed. The interface says it as it is, after what it was doing.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FsError {
    /// The connection to the host is gone: the pane offers to connect again.
    Lost,
    /// The transfer was canceled by the user.
    Canceled,
    /// A full sentence: what happened, and what to do when there is something to do.
    Other { message: String },
}

impl FsError {
    pub fn other(message: impl Into<String>) -> Self {
        FsError::Other { message: message.into() }
    }

    /// The sentence, for a list of failures.
    pub fn message(&self) -> String {
        match self {
            FsError::Lost => "The connection to the host was lost.".into(),
            FsError::Canceled => "Canceled.".into(),
            FsError::Other { message } => message.clone(),
        }
    }
}
