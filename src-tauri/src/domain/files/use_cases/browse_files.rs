use std::sync::Arc;

use async_trait::async_trait;

use super::Places;
use crate::files::model::entry::{Existing, Listing, Moved, Stamp};
use crate::files::model::error::FsError;
use crate::files::model::paths::Paths;
use crate::files::model::place::Place;
use crate::files::ports::primary::BrowseFiles;
use crate::files::ports::secondary::FileSystem;

pub struct Browse {
    pub places: Arc<Places>,
}

/// Checks that a name typed by the user names one file of the folder, not a path.
fn valid_name(paths: Paths, name: &str) -> Result<&str, FsError> {
    let name = name.trim();
    paths.check_name(name).map_err(FsError::other)?;
    Ok(name)
}

/// The path of the new item `name` of `dir`, which has none of that name.
async fn free_path(fs: &dyn FileSystem, dir: &str, name: &str) -> Result<String, FsError> {
    let name = valid_name(fs.paths(), name)?;
    let path = fs.paths().join(dir, name);
    if fs.lstat(&path).await?.is_some() {
        return Err(already_there(name, dir));
    }
    Ok(path)
}

fn already_there(name: &str, dir: &str) -> FsError {
    FsError::other(format!("“{name}” already exists in {dir}. Choose another name."))
}

/// Deletes `path`, and what a folder holds. A link is deleted, never what it leads to.
pub async fn remove_all(fs: &dyn FileSystem, path: &str) -> Result<(), FsError> {
    let Some(top) = fs.lstat(path).await? else { return Ok(()) };
    if !top.is_dir() {
        return fs.remove_file(path).await;
    }
    // Depth first, without recursion: the folders are emptied, then removed from the deepest.
    let mut pending = vec![path.to_string()];
    let mut folders = Vec::new();
    while let Some(dir) = pending.pop() {
        for (name, meta) in fs.children(&dir).await? {
            let child = fs.paths().join(&dir, &name);
            if meta.is_dir() {
                pending.push(child);
            } else {
                fs.remove_file(&child).await?;
            }
        }
        folders.push(dir);
    }
    for dir in folders.iter().rev() {
        fs.remove_dir(dir).await?;
    }
    Ok(())
}

#[async_trait]
impl BrowseFiles for Browse {
    async fn home(&self, place: Place) -> Result<String, FsError> {
        self.places.at(place)?.home().await
    }

    async fn list(&self, place: Place, path: &str) -> Result<Listing, FsError> {
        self.places.at(place)?.list(path).await
    }

    async fn create_folder(&self, place: Place, dir: &str, name: &str) -> Result<String, FsError> {
        let fs = self.places.at(place)?;
        let path = free_path(&*fs, dir, name).await?;
        fs.mkdir(&path).await?;
        Ok(path)
    }

    async fn create_file(&self, place: Place, dir: &str, name: &str) -> Result<String, FsError> {
        let fs = self.places.at(place)?;
        let path = free_path(&*fs, dir, name).await?;
        fs.create_file(&path).await?;
        Ok(path)
    }

    async fn rename(&self, place: Place, path: &str, name: &str) -> Result<String, FsError> {
        let fs = self.places.at(place)?;
        let name = valid_name(fs.paths(), name)?;
        let dir = fs.paths().parent_of(path).ok_or_else(|| FsError::other("The root of the disk cannot be renamed."))?;
        let to = fs.paths().join(&dir, name);
        if to == path {
            return Ok(to);
        }
        if !fs.paths().same_file(path, &to) && fs.lstat(&to).await?.is_some() {
            return Err(already_there(name, &dir));
        }
        fs.rename(path, &to).await?;
        Ok(to)
    }

    async fn remove(&self, place: Place, paths: &[String]) -> Result<(), FsError> {
        let fs = self.places.at(place)?;
        for path in paths {
            remove_all(&*fs, path).await?;
        }
        Ok(())
    }

    async fn stamp(&self, place: Place, path: &str) -> Result<Option<Stamp>, FsError> {
        self.places.at(place)?.stamp(path).await
    }

    async fn existing(&self, place: Place, dir: &str, names: Vec<String>) -> Result<Vec<Existing>, FsError> {
        let fs = self.places.at(place)?;
        let mut taken = Vec::new();
        for name in names {
            if let Some(meta) = fs.lstat(&fs.paths().join(dir, &name)).await? {
                taken.push(Existing { name, dir: meta.is_dir(), size: meta.size, modified: meta.modified });
            }
        }
        Ok(taken)
    }

    async fn move_into(&self, place: Place, sources: &[String], dest: &str) -> Result<Moved, FsError> {
        let fs = self.places.at(place)?;
        let mut moved = 0;
        let mut taken = Vec::new();
        for source in sources {
            let name = fs.paths().name_of(source);
            let to = fs.paths().join(dest, &name);
            if &to == source {
                continue;
            }
            if fs.paths().inside(source, dest) {
                return Err(FsError::other(format!("“{name}” cannot be moved into itself.")));
            }
            if fs.lstat(&to).await?.is_some() {
                taken.push(name);
                continue;
            }
            fs.rename(source, &to).await?;
            moved += 1;
        }
        Ok(Moved { moved, taken })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::files::MemoryFs;

    const SERVER: Place = Place::Remote { id: 1 };

    fn browse(machine: MemoryFs, server: MemoryFs) -> Browse {
        let places = Places::of(Arc::new(machine));
        assert_eq!(places.add(Arc::new(server)), Ok(1));
        Browse { places: Arc::new(places) }
    }

    fn on_server(server: &MemoryFs) -> Browse {
        browse(MemoryFs::machine(), server.clone())
    }

    fn paths_of(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|path| path.to_string()).collect()
    }

    #[tokio::test]
    async fn a_place_is_this_machine_or_a_connection_until_it_closes() {
        let files = browse(MemoryFs::machine().file("/home/ada/here", ""), MemoryFs::server().file("/home/ada/there", ""));
        for (place, name) in [(Place::Local, "here"), (SERVER, "there")] {
            let home = files.home(place).await.unwrap();
            let listing = files.list(place, &home).await.unwrap();
            assert_eq!(listing.entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), [name]);
        }
        assert_eq!(files.home(Place::Remote { id: 2 }).await.unwrap_err(), FsError::Lost);
        assert!(files.places.remove(1).unwrap().is_some());
        assert!(files.places.remove(1).unwrap().is_none());
        assert_eq!(files.home(SERVER).await.unwrap_err(), FsError::Lost);
        // An id is never given again: a pane that still names the old one reaches nothing.
        assert_eq!(files.places.add(Arc::new(MemoryFs::server())), Ok(2));
    }

    #[tokio::test]
    async fn a_new_item_has_one_name_that_is_free() {
        let server = MemoryFs::server().file("/srv/notes.txt", "kept");
        let files = on_server(&server);
        assert_eq!(files.create_folder(SERVER, "/srv", " logs ").await.unwrap(), "/srv/logs");
        assert_eq!(files.create_file(SERVER, "/srv", "a.txt").await.unwrap(), "/srv/a.txt");
        assert_eq!(server.text("/srv/a.txt").as_deref(), Some(""));
        let taken = "“notes.txt” already exists in /srv. Choose another name.";
        assert_eq!(files.create_file(SERVER, "/srv", " notes.txt ").await.unwrap_err().message(), taken);
        assert_eq!(files.create_folder(SERVER, "/srv", "notes.txt").await.unwrap_err().message(), taken);
        assert_eq!(files.create_folder(SERVER, "/srv", "a/b").await.unwrap_err().message(), "A name cannot contain “/”.");
        assert_eq!(files.create_file(SERVER, "/srv", " ").await.unwrap_err().message(), "Enter a name.");
        assert_eq!(server.text("/srv/notes.txt").as_deref(), Some("kept"));
    }

    #[tokio::test]
    async fn a_colon_in_a_name_is_refused_on_windows_only() {
        // There, "a:b" is a path on the disk "a:": the folder would be left out.
        let (machine, server) = (MemoryFs::machine().file("/srv/old", "x"), MemoryFs::server().file("/srv/old", "x"));
        let files = browse(machine.clone(), server.clone());
        for (place, fs, refused) in [(Place::Local, machine, cfg!(windows)), (SERVER, server, false)] {
            let old = fs.paths().join("/srv", "old");
            let said = [
                files.create_file(place, "/srv", "a:b").await,
                files.create_folder(place, "/srv", "c:").await,
                files.rename(place, &old, "C:new").await,
            ];
            if refused {
                assert!(said.iter().all(|said| said.as_ref().unwrap_err().message() == "A name cannot contain “:”."));
                assert_eq!(fs.tree("/srv"), ["old"]);
            } else {
                assert_eq!(said.map(Result::unwrap), ["/srv/a:b", "/srv/c:", "/srv/C:new"]);
                assert_eq!(fs.tree("/srv"), ["C:new", "a:b", "c:"]);
            }
        }
    }

    #[tokio::test]
    async fn a_rename_stays_in_the_folder_and_replaces_nothing() {
        let server = MemoryFs::server().file("/srv/a", "a").file("/srv/b", "b").file("/srv/dir/c", "c");
        let files = on_server(&server);
        assert_eq!(files.rename(SERVER, "/srv/dir", "folder").await.unwrap(), "/srv/folder");
        assert_eq!(files.rename(SERVER, "/srv/a", "a").await.unwrap(), "/srv/a");
        assert_eq!(files.rename(SERVER, "/srv/a", "b").await.unwrap_err().message(), "“b” already exists in /srv. Choose another name.");
        assert_eq!(files.rename(SERVER, "/", "x").await.unwrap_err().message(), "The root of the disk cannot be renamed.");
        assert_eq!(server.tree("/srv"), ["a", "b", "folder", "folder/c"]);
    }

    #[tokio::test]
    async fn the_case_of_a_name_can_change_on_windows_too() {
        // There, "Notes" is found under "notes": it is the same file, not one in the way.
        let files = browse(MemoryFs::machine().file("/srv/notes", "x").file("/srv/Notes", "x"), MemoryFs::server());
        let notes = files.places.at(Place::Local).unwrap().paths().join("/srv", "notes");
        assert_eq!(files.rename(Place::Local, &notes, "Notes").await.is_ok(), cfg!(windows));
        // On a server, they are always two files.
        let server = MemoryFs::server().file("/srv/notes", "x").file("/srv/Notes", "y");
        assert!(on_server(&server).rename(SERVER, "/srv/notes", "Notes").await.is_err());
    }

    #[tokio::test]
    async fn removing_a_folder_removes_what_it_holds_but_not_what_a_link_leads_to() {
        let server = MemoryFs::server().file("/srv/a/b/c.txt", "x").folder("/srv/a/empty").link("/srv/a/link", "/keep").file("/keep/kept.txt", "x").file("/srv/d", "x");
        let files = on_server(&server);
        // What is already gone is not an error.
        files.remove(SERVER, &paths_of(&["/srv/a", "/srv/gone", "/srv/d"])).await.unwrap();
        assert!(server.tree("/srv").is_empty());
        assert_eq!(server.text("/keep/kept.txt").as_deref(), Some("x"));
        // It stops at the first failure.
        let server = MemoryFs::server().file("/srv/a", "").file("/srv/b", "").file("/srv/c", "").deny("/srv/b");
        assert!(on_server(&server).remove(SERVER, &paths_of(&["/srv/a", "/srv/b", "/srv/c"])).await.is_err());
        assert_eq!(server.tree("/srv"), ["b", "c"]);
    }

    #[tokio::test]
    async fn a_move_leaves_the_names_already_there_and_never_goes_into_itself() {
        let server = MemoryFs::server().file("/srv/a", "a").file("/srv/b", "b").file("/dest/b", "kept").folder("/srv/app/build");
        let files = on_server(&server);
        let moved = files.move_into(SERVER, &paths_of(&["/srv/a", "/srv/b", "/dest/b"]), "/dest").await.unwrap();
        assert_eq!(moved, Moved { moved: 1, taken: vec!["b".into()] });
        assert_eq!((server.tree("/dest").join(" "), server.text("/dest/b").unwrap()), ("a b".to_string(), "kept".to_string()));
        let refused = files.move_into(SERVER, &paths_of(&["/srv/app"]), "/srv/app/build").await.unwrap_err();
        assert_eq!(refused.message(), "“app” cannot be moved into itself.");
    }

    #[tokio::test]
    async fn the_names_already_there_say_their_kind_size_and_time() {
        let server = MemoryFs::server().file("/srv/report.pdf", "12345").folder("/srv/assets");
        let taken = on_server(&server).existing(SERVER, "/srv", paths_of(&["report.pdf", "assets", "new.txt"])).await.unwrap();
        let said: Vec<_> = taken.iter().map(|t| (t.name.as_str(), t.dir, t.size, t.modified)).collect();
        assert_eq!(said, [("report.pdf", false, 5, Some(1_700_000_000)), ("assets", true, 0, Some(1_700_000_000))]);
    }

    #[tokio::test]
    async fn a_stamp_tells_a_file_that_changed_through_a_link_too() {
        let server = MemoryFs::server().file("/srv/a", "12345").link("/srv/link", "/srv/a");
        let files = on_server(&server);
        assert_eq!(files.stamp(SERVER, "/srv/a").await.unwrap().unwrap().to_string(), "5:1700000000");
        assert_eq!(files.stamp(SERVER, "/srv/link").await.unwrap(), files.stamp(SERVER, "/srv/a").await.unwrap());
        assert_eq!(files.stamp(SERVER, "/srv/gone").await.unwrap(), None);
    }
}
