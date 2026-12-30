//! A file in conflict: reading its versions for the three-way editor, then writing the result, or
//! keeping one side.

use crate::git::model::conflict::{ConflictFile, Side, Version, check_inside};
use crate::git::ports::secondary::Repository;

/// Beyond this size, the file is not opened in the editor: it is resolved by keeping one side.
const MAX_BYTES: usize = 2_000_000;

/// Only a file of the repository that git considers in conflict is read or written. Returns the
/// versions it is between.
fn check(repo: &dyn Repository, path: &str) -> Result<String, String> {
    check_inside(path)?;
    repo.versions(path)?.ok_or_else(|| format!("The file “{path}” is not in conflict."))
}

pub fn read(repo: &dyn Repository, path: &str) -> Result<ConflictFile, String> {
    let versions = check(repo, path)?;
    let mut binary = false;
    let mut decode = |bytes: Option<Vec<u8>>| {
        let text = bytes.map(|bytes| if bytes.len() > MAX_BYTES { None } else { String::from_utf8(bytes).ok() });
        binary |= text == Some(None);
        text.flatten()
    };
    let base = decode(repo.version(path, Version::Ancestor));
    let ours = decode(repo.version(path, Version::Ours));
    let theirs = decode(repo.version(path, Version::Theirs));
    let merged = decode(repo.content(path));
    Ok(ConflictFile { base, ours, theirs, merged, binary, versions })
}

/// Writes the result of the resolution, then marks the file as resolved. `versions`: those the
/// result was made from. A skip or a continue may have stopped on the same file since, from a
/// terminal for instance: the result of one commit is never written into another.
pub fn write(repo: &dyn Repository, path: &str, content: &str, versions: &str) -> Result<(), String> {
    if check(repo, path)? != versions {
        return Err(format!("The file “{path}” has another conflict now. Nothing was written: close the editor, then open the file again."));
    }
    // A symbolic link would make the write land outside the repository.
    if repo.is_link(path) {
        return Err(format!("The file “{path}” is a symbolic link. Resolve it by keeping one side."));
    }
    repo.write(path, content).map_err(|e| format!("Could not write the file “{path}”: {e}"))?;
    repo.mark_resolved(path)
}

pub fn keep_side(repo: &dyn Repository, path: &str, side: &str) -> Result<(), String> {
    let side = match side {
        "ours" => Side::Ours,
        "theirs" => Side::Theirs,
        other => return Err(format!("Unknown side: “{other}”. Use ours or theirs.")),
    };
    // This side deleted the file: keeping it means deleting the file.
    if repo.take(path, side)? { repo.mark_resolved(path) } else { repo.delete(path) }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::change_repository::tests::{SHOP, changing};
    use super::super::read_repository::Reading;
    use super::*;
    use crate::git::model::command_log::Reply;
    use crate::git::ports::primary::{ChangeRepository, ReadRepository};
    use crate::memory::git::{InConflict, MemoryGit, MemoryRepo, asked};
    use crate::memory::shared::Counter;

    fn conflict(file: InConflict) -> MemoryRepo {
        MemoryRepo { conflicts: vec![file], ..MemoryRepo::default() }
    }

    fn page() -> InConflict {
        let bytes = |text: &str| Some(text.as_bytes().to_vec());
        InConflict { path: "page.html", base: bytes("1"), ours: bytes("2"), theirs: bytes("3"), merged: bytes("<<<<<<<"), link: false }
    }

    fn read(repo: MemoryRepo, path: &str) -> Reply<ConflictFile> {
        Reading { git: MemoryGit::of(repo), clock: Arc::new(Counter::default()) }.conflict(SHOP, path)
    }

    #[test]
    fn a_file_is_read_with_the_versions_it_has() {
        let some = |text: &str| Some(text.to_string());
        let read = |file| read(conflict(file), "page.html").unwrap().data;
        let whole = ConflictFile { base: some("1"), ours: some("2"), theirs: some("3"), merged: some("<<<<<<<"), binary: false, versions: "1 2 3".into() };
        assert_eq!(read(page()), whole);
        // Created on both sides, then deleted from the folder: what is missing is not binary.
        let created = read(InConflict { base: None, merged: None, ..page() });
        assert_eq!(created, ConflictFile { base: None, merged: None, versions: "- 2 3".into(), ..whole });
        // Not text, or too large for the editor.
        let image = read(InConflict { ours: Some(vec![0xff, 0xfe]), ..page() });
        assert!(image.binary && image.ours.is_none() && image.theirs.is_some());
        let sized = |size: usize| read(InConflict { theirs: Some(vec![b'a'; size]), ..page() });
        assert!(!sized(MAX_BYTES).binary);
        assert!(sized(MAX_BYTES + 1).binary && sized(MAX_BYTES + 1).theirs.is_none());
    }

    #[test]
    fn a_resolution_is_written_then_marked() {
        let git = changing(conflict(page()));
        let written = git.write_resolution(SHOP, "page.html", "2 and 3", "1 2 3");
        assert_eq!(asked(&written), ["versions page.html", "write page.html 2 and 3", "mark_resolved page.html", "status"]);
        // A disk that refuses leaves the conflict as it is.
        let full = changing(MemoryRepo { refuses: vec![("write", "disk full")], ..conflict(page()) }).write_resolution(SHOP, "page.html", "", "1 2 3");
        assert_eq!(asked(&full).len(), 2);
        assert_eq!(full.unwrap_err().message, "Could not write the file “page.html”: disk full");
    }

    #[test]
    fn the_result_of_one_commit_is_not_written_into_another() {
        let next = changing(conflict(InConflict { theirs: Some(b"4".to_vec()), ..page() }));
        let refused = next.write_resolution(SHOP, "page.html", "2 and 3", "1 2 3");
        assert_eq!(asked(&refused), ["versions page.html"]);
        assert_eq!(refused.unwrap_err().message, "The file “page.html” has another conflict now. Nothing was written: close the editor, then open the file again.");
        assert!(next.write_resolution(SHOP, "page.html", "2 and 4", "1 2 4").is_ok());
    }

    #[test]
    fn only_a_file_in_conflict_and_inside_the_repository_is_touched() {
        let git = changing(conflict(page()));
        let outside = git.write_resolution(SHOP, "../page.html", "x", "1 2 3");
        assert!(asked(&outside).is_empty() && outside.unwrap_err().message.starts_with("Invalid path"));
        assert!(asked(&read(conflict(page()), "/etc/passwd")).is_empty());
        for refused in [git.write_resolution(SHOP, "other.html", "x", "1 2 3").unwrap_err(), read(conflict(page()), "other.html").unwrap_err()] {
            assert_eq!(refused.message, "The file “other.html” is not in conflict.");
            assert_eq!(refused.commands.len(), 1);
        }
        let link = changing(conflict(InConflict { link: true, ..page() })).write_resolution(SHOP, "page.html", "x", "1 2 3");
        assert_eq!(asked(&link), ["versions page.html"]);
        assert!(link.unwrap_err().message.contains("is a symbolic link"));
    }

    #[test]
    fn keeping_the_side_that_deleted_a_file_deletes_it() {
        let deleted = || changing(conflict(InConflict { theirs: None, ..page() }));
        assert_eq!(asked(&deleted().keep_side(SHOP, "page.html", "ours")), ["take page.html Ours", "mark_resolved page.html", "status"]);
        assert_eq!(asked(&deleted().keep_side(SHOP, "page.html", "theirs")), ["take page.html Theirs", "delete page.html", "status"]);
        let unknown = deleted().keep_side(SHOP, "page.html", "both");
        assert!(asked(&unknown).is_empty());
        assert_eq!(unknown.unwrap_err().message, "Unknown side: “both”. Use ours or theirs.");
    }
}
