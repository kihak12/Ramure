//! The files of this machine.

use std::io::ErrorKind;

use async_trait::async_trait;
use ramure_domain::files::model::entry::{Entry, Kind, Listing, Meta, Stamp, seconds};
use ramure_domain::files::model::error::FsError;
use ramure_domain::files::model::paths::{self, Paths};
use ramure_domain::files::ports::secondary::{FileSystem, Reader, Writer};
use ramure_domain::shared::model::user::User;

/// The disks of this machine, as this user names its files.
pub struct LocalFs(pub User);

/// An error of this machine, said with the path it is about.
fn error(e: &std::io::Error, path: &str) -> FsError {
    FsError::other(match e.kind() {
        ErrorKind::NotFound => format!("{path} does not exist, or no longer does."),
        ErrorKind::PermissionDenied => format!("Access denied to {path}. Check its permissions."),
        ErrorKind::AlreadyExists => format!("{path} already exists."),
        ErrorKind::DirectoryNotEmpty => format!("{path} is not empty."),
        ErrorKind::NotADirectory => format!("{path} is not a folder."),
        ErrorKind::IsADirectory => format!("{path} is a folder."),
        ErrorKind::StorageFull => format!("No space left for {path}: free some room on the disk."),
        ErrorKind::ReadOnlyFilesystem => format!("{path} is on a read-only disk."),
        _ => format!("{path}: {e}"),
    })
}

/// What the system says of a file of this machine, without following a link.
fn entry(name: String, meta: &std::fs::Metadata, target: Option<&std::fs::Metadata>) -> Entry {
    let kind = if meta.is_symlink() {
        Kind::Link
    } else if meta.is_dir() {
        Kind::Dir
    } else if meta.is_file() {
        Kind::File
    } else {
        Kind::Other
    };
    #[cfg(unix)]
    let mode = {
        use std::os::unix::fs::PermissionsExt;
        Some(meta.permissions().mode() & 0o7777)
    };
    #[cfg(not(unix))]
    let mode = None;
    #[cfg(windows)]
    let hidden_by_system = {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_HIDDEN
        meta.file_attributes() & 0x2 != 0
    };
    #[cfg(not(windows))]
    let hidden_by_system = false;
    let shown = target.unwrap_or(meta);
    Entry {
        hidden: name.starts_with('.') || hidden_by_system,
        name,
        kind,
        dir: shown.is_dir(),
        size: if shown.is_file() { shown.len() } else { 0 },
        modified: shown.modified().ok().and_then(seconds),
        mode,
    }
}

fn meta(meta: &std::fs::Metadata) -> Meta {
    let kind = if meta.is_symlink() {
        Kind::Link
    } else if meta.is_dir() {
        Kind::Dir
    } else if meta.is_file() {
        Kind::File
    } else {
        Kind::Other
    };
    #[cfg(unix)]
    let mode = {
        use std::os::unix::fs::PermissionsExt;
        Some(meta.permissions().mode() & 0o7777)
    };
    #[cfg(not(unix))]
    let mode = None;
    Meta { kind, size: meta.len(), mode, modified: meta.modified().ok().and_then(seconds) }
}

impl LocalFs {
    /// The folder `path`, resolved.
    async fn resolve(&self, path: &str) -> Result<String, FsError> {
        let path = path.trim();
        // `~` alone, or nothing, is the home folder; `expand` only knows `~/`.
        let expanded = match (path, &self.0.home) {
            ("" | "~", Some(home)) => home.clone(),
            _ => self.0.expand(path),
        };
        let shown = expanded.to_string_lossy().to_string();
        let resolved = tokio::fs::canonicalize(&expanded).await.map_err(|e| error(&e, &shown))?;
        Ok(paths::local_display(&resolved))
    }
}

#[async_trait]
impl FileSystem for LocalFs {
    fn paths(&self) -> Paths {
        Paths::Local
    }

    fn trusts_names(&self) -> bool {
        true
    }

    /// On Windows as on Linux.
    fn replaces_in_one_step(&self) -> bool {
        true
    }

    fn is_lost(&self) -> bool {
        false
    }

    async fn home(&self) -> Result<String, FsError> {
        let home = self.0.home.as_ref().map(|home| home.to_string_lossy().to_string());
        home.ok_or_else(|| FsError::other("Your home folder could not be found."))
    }

    async fn list(&self, path: &str) -> Result<Listing, FsError> {
        let path = self.resolve(path).await?;
        let mut dir = tokio::fs::read_dir(&path).await.map_err(|e| error(&e, &path))?;
        let mut entries = Vec::new();
        while let Some(item) = dir.next_entry().await.map_err(|e| error(&e, &path))? {
            let name = item.file_name().to_string_lossy().to_string();
            // A file that vanishes between the list and its metadata is left out.
            let Ok(meta) = tokio::fs::symlink_metadata(item.path()).await else { continue };
            let target = if meta.is_symlink() { tokio::fs::metadata(item.path()).await.ok() } else { None };
            entries.push(entry(name, &meta, target.as_ref()));
        }
        let parent = self.paths().parent_of(&path);
        Ok(Listing { path, parent, entries })
    }

    async fn children(&self, path: &str) -> Result<Vec<(String, Meta)>, FsError> {
        let mut dir = tokio::fs::read_dir(path).await.map_err(|e| error(&e, path))?;
        let mut out = Vec::new();
        while let Some(item) = dir.next_entry().await.map_err(|e| error(&e, path))? {
            let Ok(found) = tokio::fs::symlink_metadata(item.path()).await else { continue };
            out.push((item.file_name().to_string_lossy().to_string(), meta(&found)));
        }
        Ok(out)
    }

    async fn lstat(&self, path: &str) -> Result<Option<Meta>, FsError> {
        match tokio::fs::symlink_metadata(path).await {
            Ok(found) => Ok(Some(meta(&found))),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(error(&e, path)),
        }
    }

    async fn stat(&self, path: &str) -> Result<Meta, FsError> {
        tokio::fs::metadata(path).await.map(|found| meta(&found)).map_err(|e| error(&e, path))
    }

    async fn stamp(&self, path: &str) -> Result<Option<Stamp>, FsError> {
        match tokio::fs::metadata(path).await {
            Ok(found) => Ok(Some(Stamp { size: found.len(), modified: found.modified().ok().and_then(seconds).unwrap_or(0) })),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(error(&e, path)),
        }
    }

    async fn mkdir(&self, path: &str) -> Result<(), FsError> {
        tokio::fs::create_dir(path).await.map_err(|e| error(&e, path))
    }

    async fn create_file(&self, path: &str) -> Result<(), FsError> {
        let created = tokio::fs::OpenOptions::new().write(true).create_new(true).open(path).await;
        created.map(drop).map_err(|e| error(&e, path))
    }

    async fn rename(&self, from: &str, to: &str) -> Result<(), FsError> {
        tokio::fs::rename(from, to).await.map_err(|e| match e.kind() {
            // The system cannot move a file from one disk to another.
            ErrorKind::CrossesDevices => {
                FsError::other(format!("{to} is on another disk than {from}: copy it there, then delete the original."))
            }
            _ => error(&e, from),
        })
    }

    async fn remove_file(&self, path: &str) -> Result<(), FsError> {
        tokio::fs::remove_file(path).await.map_err(|e| error(&e, path))
    }

    async fn remove_dir(&self, path: &str) -> Result<(), FsError> {
        tokio::fs::remove_dir(path).await.map_err(|e| error(&e, path))
    }

    async fn reader(&self, path: &str) -> Result<Reader, FsError> {
        Ok(Box::new(tokio::fs::File::open(path).await.map_err(|e| error(&e, path))?))
    }

    async fn writer(&self, path: &str) -> Result<Writer, FsError> {
        Ok(Box::new(tokio::fs::File::create(path).await.map_err(|e| error(&e, path))?))
    }

    #[cfg_attr(not(unix), allow(unused_variables))]
    async fn set_mode(&self, path: &str, mode: u32) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = tokio::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).await;
        }
    }

    /// There is no connection to close.
    async fn close(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use ramure_domain::files::model::place::Place;
    use ramure_domain::files::model::transfer::{Summary, Taken};
    use ramure_domain::files::ports::primary::BrowseFiles;
    use ramure_domain::files::use_cases::Places;
    use ramure_domain::files::use_cases::browse_files::{Browse, remove_all};
    use ramure_domain::files::use_cases::transfer_files::{Job, run};
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    fn here() -> LocalFs {
        LocalFs(crate::secondary::system::user())
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ramure-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn s(path: &std::path::Path) -> String {
        path.to_string_lossy().to_string()
    }

    async fn copy(sources: &[PathBuf], dest: &std::path::Path, taken: Taken) -> Result<Summary, FsError> {
        let sources: Vec<String> = sources.iter().map(|p| s(p)).collect();
        let (dest, cancel) = (s(dest), AtomicBool::new(false));
        let job = Job { from: &here(), to: &here(), same: true, sources: &sources, dest: &dest, taken };
        run(&job, &cancel, |_, _| {}).await
    }

    #[tokio::test]
    async fn the_home_folder_is_where_a_pane_of_this_machine_opens() {
        let Some(home) = crate::secondary::system::user().home else { return };
        let Ok(home) = std::fs::canonicalize(home) else { return };
        let expected = paths::local_display(&home);
        assert_eq!(here().resolve("").await.unwrap(), expected);
        assert_eq!(here().resolve("~").await.unwrap(), expected);
        assert_eq!(here().list("").await.unwrap().path, expected);
    }

    #[tokio::test]
    async fn a_local_folder_is_listed_with_its_links() {
        let dir = std::env::temp_dir().join(format!("ramure-list-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.txt"), b"hello").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("sub"), dir.join("link")).unwrap();
        let listing = here().list(&dir.to_string_lossy()).await.unwrap();
        let find = |name: &str| listing.entries.iter().find(|e| e.name == name).cloned();
        assert_eq!(find("a.txt").map(|e| (e.kind, e.size)), Some((Kind::File, 5)));
        assert_eq!(find("sub").map(|e| (e.kind, e.dir)), Some((Kind::Dir, true)));
        #[cfg(unix)]
        assert_eq!(find("link").map(|e| (e.kind, e.dir)), Some((Kind::Link, true)));
        assert!(listing.parent.is_some());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn the_names_already_there_say_their_kind_size_and_time() {
        let dir = std::env::temp_dir().join(format!("ramure-existing-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        std::fs::write(dir.join("report.pdf"), b"12345").unwrap();
        let names = ["report.pdf", "assets", "new.txt"].map(String::from).to_vec();
        let browse = Browse { places: Arc::new(Places::of(Arc::new(here()))) };
        let taken = browse.existing(Place::Local, &dir.to_string_lossy(), names).await.unwrap();
        assert_eq!(taken.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["report.pdf", "assets"]);
        assert!(!taken[0].dir && taken[0].size == 5 && taken[0].modified.is_some());
        assert!(taken[1].dir);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn a_new_file_is_empty_and_never_replaces_one_that_is_there() {
        let dir = std::env::temp_dir().join(format!("ramure-create-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("notes.txt").to_string_lossy().to_string();
        here().create_file(&path).await.unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"");
        std::fs::write(&path, b"kept").unwrap();
        assert!(here().create_file(&path).await.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"kept");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn removing_a_folder_removes_what_it_holds_but_not_what_a_link_leads_to() {
        let dir = std::env::temp_dir().join(format!("ramure-remove-{}", uuid::Uuid::new_v4()));
        let keep = std::env::temp_dir().join(format!("ramure-keep-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("a/b")).unwrap();
        std::fs::create_dir_all(&keep).unwrap();
        std::fs::write(dir.join("a/b/c.txt"), b"x").unwrap();
        std::fs::write(keep.join("kept.txt"), b"x").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&keep, dir.join("a/link")).unwrap();
        remove_all(&here(), &dir.to_string_lossy()).await.unwrap();
        assert!(!dir.exists());
        assert!(keep.join("kept.txt").exists());
        std::fs::remove_dir_all(&keep).unwrap();
    }

    #[tokio::test]
    async fn a_folder_is_copied_with_what_it_holds() {
        let src = scratch("src");
        let dest = scratch("dest");
        std::fs::create_dir_all(src.join("site/css")).unwrap();
        std::fs::write(src.join("site/index.html"), b"<h1>hi</h1>").unwrap();
        std::fs::write(src.join("site/css/main.css"), vec![7u8; 600_000]).unwrap();
        std::fs::create_dir_all(src.join("site/empty")).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::write(src.join("site/run.sh"), b"#!/bin/sh\n").unwrap();
            std::fs::set_permissions(src.join("site/run.sh"), std::fs::Permissions::from_mode(0o755)).unwrap();
            std::os::unix::fs::symlink(&dest, src.join("site/elsewhere")).unwrap();
        }

        let summary = copy(&[src.join("site")], &dest, Taken::Skip).await.unwrap();
        assert_eq!(std::fs::read(dest.join("site/index.html")).unwrap(), b"<h1>hi</h1>");
        assert_eq!(std::fs::read(dest.join("site/css/main.css")).unwrap().len(), 600_000);
        assert!(dest.join("site/empty").is_dir());
        assert_eq!(summary.folders, 3);
        assert!(summary.failed.is_empty(), "{:?}", summary.failed);
        // Nothing is left under the name of a file being written.
        let names: Vec<String> = std::fs::read_dir(dest.join("site")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        assert!(names.iter().all(|n| !n.ends_with(".ramure-part")), "{names:?}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(dest.join("site/run.sh")).unwrap().permissions().mode() & 0o777, 0o755);
            // A link to a folder is not followed.
            assert_eq!(summary.links, vec!["site/elsewhere".to_string()]);
            assert!(!dest.join("site/elsewhere").exists());
        }
        std::fs::remove_dir_all(&src).unwrap();
        std::fs::remove_dir_all(&dest).unwrap();
    }

    #[tokio::test]
    async fn a_name_already_there_is_skipped_or_replaced() {
        let src = scratch("src");
        let dest = scratch("dest");
        std::fs::write(src.join("a.txt"), b"new").unwrap();
        std::fs::write(dest.join("a.txt"), b"old").unwrap();

        let summary = copy(&[src.join("a.txt")], &dest, Taken::Skip).await.unwrap();
        assert_eq!(summary.skipped, vec!["a.txt".to_string()]);
        assert_eq!(std::fs::read(dest.join("a.txt")).unwrap(), b"old");

        let summary = copy(&[src.join("a.txt")], &dest, Taken::Replace).await.unwrap();
        assert_eq!(summary.files, 1);
        assert_eq!(std::fs::read(dest.join("a.txt")).unwrap(), b"new");
        std::fs::remove_dir_all(&src).unwrap();
        std::fs::remove_dir_all(&dest).unwrap();
    }
}
