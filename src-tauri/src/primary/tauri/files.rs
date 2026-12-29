//! The file explorer and its transfers. The connections of the panes are opened in `files`.

use std::sync::Arc;

use ramure_domain::files::model::entry::{Existing, Listing, Moved};
use ramure_domain::files::model::error::FsError;
use ramure_domain::files::model::place::Place;
use ramure_domain::files::model::transfer::{Progress, Summary, TransferParams};
use ramure_domain::files::ports::primary::{BrowseFiles, TransferFiles};
use tauri::State;
use tauri::ipc::Channel;

// --- Browsing ------------------------------------------------------------------------------------

#[tauri::command]
pub async fn files_home(files: State<'_, Arc<dyn BrowseFiles>>, place: Place) -> Result<String, FsError> {
    files.home(place).await
}

#[tauri::command]
pub async fn files_list(files: State<'_, Arc<dyn BrowseFiles>>, place: Place, path: String) -> Result<Listing, FsError> {
    files.list(place, &path).await
}

#[tauri::command]
pub async fn files_mkdir(files: State<'_, Arc<dyn BrowseFiles>>, place: Place, dir: String, name: String) -> Result<String, FsError> {
    files.create_folder(place, &dir, &name).await
}

#[tauri::command]
pub async fn files_create(files: State<'_, Arc<dyn BrowseFiles>>, place: Place, dir: String, name: String) -> Result<String, FsError> {
    files.create_file(place, &dir, &name).await
}

#[tauri::command]
pub async fn files_rename(files: State<'_, Arc<dyn BrowseFiles>>, place: Place, path: String, name: String) -> Result<String, FsError> {
    files.rename(place, &path, &name).await
}

#[tauri::command]
pub async fn files_remove(files: State<'_, Arc<dyn BrowseFiles>>, place: Place, paths: Vec<String>) -> Result<(), FsError> {
    files.remove(place, &paths).await
}

#[tauri::command]
pub async fn files_stamp(files: State<'_, Arc<dyn BrowseFiles>>, place: Place, path: String) -> Result<Option<String>, FsError> {
    Ok(files.stamp(place, &path).await?.map(|stamp| stamp.to_string()))
}

#[tauri::command]
pub async fn files_existing(files: State<'_, Arc<dyn BrowseFiles>>, place: Place, dir: String, names: Vec<String>) -> Result<Vec<Existing>, FsError> {
    files.existing(place, &dir, names).await
}

#[tauri::command]
pub async fn files_move(files: State<'_, Arc<dyn BrowseFiles>>, place: Place, sources: Vec<String>, dest: String) -> Result<Moved, FsError> {
    files.move_into(place, &sources, &dest).await
}

// --- Transfers -----------------------------------------------------------------------------------

#[tauri::command]
pub async fn transfer_start(
    transfers: State<'_, Arc<dyn TransferFiles>>,
    params: TransferParams,
    on_progress: Channel<Progress>,
) -> Result<Summary, FsError> {
    let mut report = |progress: &Progress| {
        let _ = on_progress.send(progress.clone());
    };
    transfers.start(params, &mut report).await
}

#[tauri::command]
pub fn transfer_cancel(transfers: State<'_, Arc<dyn TransferFiles>>, id: u32) {
    transfers.cancel(id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;
    use ramure_domain::files::model::entry::{Entry, Kind};
    use ramure_domain::files::model::transfer::{Failure, Taken};

    #[test]
    fn the_json_of_the_places_is_frozen() {
        frozen::received("files", "Place", &[Place::Local, Place::Remote { id: 3 }]);
        frozen::sent("files", "FsError", &[FsError::Lost, FsError::Canceled, FsError::Other { message: "Permission denied.".into() }]);
        frozen::sent("files", "Kind", &[Kind::Dir, Kind::File, Kind::Link, Kind::Other]);
        let file = Entry { name: "a.txt".into(), kind: Kind::File, dir: false, size: 12, modified: Some(1_700_000_000), mode: Some(0o644), hidden: false };
        let link = Entry { name: ".cache".into(), kind: Kind::Link, dir: true, size: 0, modified: None, mode: None, hidden: true };
        frozen::sent("files", "Entry", &[file.clone(), link]);
        frozen::sent("files", "Listing", &[
            Listing { path: "/srv/www".into(), parent: Some("/srv".into()), entries: vec![file] },
            Listing { path: "/".into(), parent: None, entries: vec![] },
        ]);
        frozen::sent("files", "Existing", &[
            Existing { name: "a.txt".into(), dir: false, size: 12, modified: Some(1_700_000_000) },
            Existing { name: "assets".into(), dir: true, size: 0, modified: None },
        ]);
        frozen::sent("files", "Moved", &[Moved { moved: 2, taken: vec!["a.txt".into()] }]);
    }

    #[test]
    fn the_json_of_a_transfer_is_frozen() {
        frozen::received("files", "Taken", &[Taken::Skip, Taken::Replace, Taken::KeepBoth]);
        frozen::received("files", "TransferParams", &[TransferParams {
            id: 7,
            from: Place::Local,
            to: Place::Remote { id: 3 },
            sources: vec!["/home/ada/a.txt".into()],
            dest: "/srv/www".into(),
            taken: Taken::KeepBoth,
        }]);
        frozen::sent("files", "Progress (transfer)", &[Progress {
            counting: true,
            files_total: 4,
            files_done: 1,
            bytes_total: 4096,
            bytes_done: 1024,
            current: "a.txt".into(),
        }]);
        let failure = || Failure { path: "/home/ada/b.txt".into(), reason: "Permission denied.".into() };
        frozen::sent("files", "Failure (transfer)", &[failure()]);
        frozen::sent("files", "Summary", &[Summary {
            files: 3,
            folders: 1,
            bytes: 4096,
            skipped: vec!["c.txt".into()],
            renamed: vec![("a.txt".into(), "a (2).txt".into())],
            links: vec!["latest".into()],
            failed: vec![failure()],
        }]);
    }
}
