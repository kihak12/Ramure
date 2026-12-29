//! A copy between two places: what is asked, how far it is, and what became of it.

use serde::{Deserialize, Serialize};

use super::place::Place;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferParams {
    /// Chosen by the interface: `transfer_cancel` names it.
    pub id: u32,
    pub from: Place,
    pub to: Place,
    /// Files and folders of `from`.
    pub sources: Vec<String>,
    /// The folder of `to` they are copied into.
    pub dest: String,
    /// What to do with an item whose name `dest` already has.
    #[serde(default)]
    pub taken: Taken,
}

/// What a copy does with an item whose name the folder it goes into already has.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Taken {
    /// It is left out.
    #[default]
    Skip,
    /// It replaces what is there; a folder is merged into the one there.
    Replace,
    /// It is copied under a free name, "report (1).pdf", and both are kept.
    KeepBoth,
}

/// `name` with the number `n`: "report (1).pdf", the number before the extension of a file, after
/// the whole name of a folder or of a file whose only dot leads (".bashrc (1)").
pub fn numbered(name: &str, is_dir: bool, n: u32) -> String {
    let (stem, ext) = match name.rfind('.') {
        Some(dot) if !is_dir && dot > 0 => name.split_at(dot),
        _ => (name, ""),
    };
    format!("{stem} ({n}){ext}")
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// Still counting what there is to copy.
    pub counting: bool,
    pub files_total: u64,
    pub files_done: u64,
    pub bytes_total: u64,
    pub bytes_done: u64,
    /// The file being copied, from the folder it is copied into.
    pub current: String,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub files: u64,
    pub folders: u64,
    pub bytes: u64,
    /// Names left out because the folder already had them.
    pub skipped: Vec<String>,
    /// Names copied under another one because the folder already had them: [name, new name].
    pub renamed: Vec<(String, String)>,
    /// Links to folders, which are not followed: what they lead to is not copied.
    pub links: Vec<String>,
    /// What could not be copied, and why. The rest was.
    pub failed: Vec<Failure>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_goes_before_the_extension_of_a_file() {
        assert_eq!(numbered("report.pdf", false, 1), "report (1).pdf");
        assert_eq!(numbered("archive.tar.gz", false, 2), "archive.tar (2).gz");
        assert_eq!(numbered(".bashrc", false, 1), ".bashrc (1)");
        assert_eq!(numbered("notes", false, 1), "notes (1)");
        assert_eq!(numbered("site.v2", true, 1), "site.v2 (1)");
    }
}
