//! The files of this machine, as far as another program needs them (guidelines, 9.24): those that it
//! opens, and the folders of the copies made for it.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use ramure_domain::desktop::ports::secondary::{LocalFiles, Looked};

use super::System;

/// Where the copies of the remote files opened in another program go.
pub fn copies() -> PathBuf {
    std::env::temp_dir().join("ramure-open")
}

impl LocalFiles for System {
    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn is_folder(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn look(&self, path: &Path) -> Result<Looked, String> {
        let meta = fs::metadata(path).map_err(|e| e.to_string())?;
        let modified = meta.modified().ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok());
        Ok(Looked { size: meta.len(), modified: modified.map(|since| since.as_millis()) })
    }

    fn read(&self, file: &Path) -> Result<Vec<u8>, String> {
        fs::read(file).map_err(|e| e.to_string())
    }

    fn start_of(&self, file: &Path, length: u64) -> Result<Vec<u8>, String> {
        let mut start = Vec::with_capacity(length as usize);
        let file = fs::File::open(file).map_err(|e| e.to_string())?;
        file.take(length).read_to_end(&mut start).map_err(|e| e.to_string())?;
        Ok(start)
    }

    fn create_folder(&self, folder: &Path) -> Result<(), String> {
        fs::create_dir_all(folder).map_err(|e| e.to_string())
    }

    fn delete_folder(&self, folder: &Path) {
        let _ = fs::remove_dir_all(folder);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ramure_domain::desktop::ports::primary::OpenWithProgram;
    use ramure_domain::desktop::use_cases::open_with_program::Opening;

    use super::*;

    fn opening() -> Opening {
        let system = Arc::new(System);
        Opening { files: system.clone(), programs: system.clone(), file_manager: system.clone(), ids: system, copies: copies() }
    }

    #[test]
    fn a_file_is_looked_at_and_read() {
        let folder = opening().folder_for_a_copy().unwrap();
        let (folder, file) = (Path::new(&folder), Path::new(&folder).join("nginx.conf"));
        assert!(System.is_folder(folder) && !System.is_file(folder) && !System.is_file(&file));
        assert!(System.look(&file).is_err() && System.start_of(&file, 4).is_err());
        fs::write(&file, "listen 80;").unwrap();
        assert!(System.is_file(&file) && !System.is_folder(&file));
        let looked = System.look(&file).unwrap();
        assert_eq!(looked.size, 10);
        assert!(looked.modified.unwrap() > 1_700_000_000_000);
        assert_eq!((System.start_of(&file, 6), System.start_of(&file, 8192)), (Ok(b"listen".to_vec()), System.read(&file)));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn only_folders_of_copies_are_cleaned() {
        let copy = opening().folder_for_a_copy().unwrap();
        fs::write(Path::new(&copy).join("nginx.conf"), "a").unwrap();
        let other = std::env::temp_dir().join(format!("ramure-not-a-copy-{}", std::process::id()));
        fs::create_dir_all(&other).unwrap();
        opening().delete_copies(&[copy.clone(), other.display().to_string()]);
        assert!(!Path::new(&copy).exists());
        assert!(other.exists());
        fs::remove_dir_all(&other).unwrap();
    }

    #[test]
    fn a_missing_file_is_said() {
        let error = opening().open_file("/nowhere/ramure-8f3a.txt", None, None).unwrap_err();
        assert!(error.contains("no longer there"), "{error}");
    }
}
