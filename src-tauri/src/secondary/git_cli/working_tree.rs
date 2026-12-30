//! The working tree and the index: their status, and the diffs of their files.

use ramure_domain::git::model::changes::{Diff, FileChange, Status};
use ramure_domain::git::model::refs::BranchRef;
use ramure_domain::git::ports::secondary::WorkingTree;

use super::run::{Opts, utf8};
use super::{Repo, operation};

pub fn kind_of(code: u8) -> &'static str {
    match code {
        b'A' => "added",
        b'D' => "deleted",
        b'R' => "renamed",
        b'C' => "copied",
        b'T' => "typechange",
        _ => "modified",
    }
}

/// Splits `field field … path`: `fields` fields separated by spaces, then the path, which may
/// itself contain spaces.
fn split_entry(entry: &[u8], fields: usize) -> Option<(Vec<&[u8]>, &[u8])> {
    let mut parts = entry.splitn(fields + 1, |b| *b == b' ');
    let head: Vec<&[u8]> = parts.by_ref().take(fields).collect();
    let path = parts.next()?;
    (head.len() == fields).then_some((head, path))
}

/// Parses the output of `git status --porcelain=v2 --branch -z`.
fn parse_status(raw: &[u8]) -> Status {
    let mut status = Status::default();
    let mut entries = raw.split(|b| *b == 0);
    while let Some(entry) = entries.next() {
        match entry.first() {
            Some(b'#') => {
                let line = utf8(entry);
                if let Some(oid) = line.strip_prefix("# branch.oid ") {
                    status.head = (oid != "(initial)").then(|| oid.to_string());
                } else if let Some(head) = line.strip_prefix("# branch.head ") {
                    status.branch = (head != "(detached)").then(|| head.to_string());
                } else if let Some(upstream) = line.strip_prefix("# branch.upstream ") {
                    status.upstream = Some(upstream.to_string());
                } else if let Some(ab) = line.strip_prefix("# branch.ab ") {
                    let mut counts = ab.split(' ').map(|n| n[1..].parse().unwrap_or(0));
                    status.ahead = counts.next().unwrap_or(0);
                    status.behind = counts.next().unwrap_or(0);
                }
            }
            Some(b'1') | Some(b'2') => {
                let renamed = entry[0] == b'2';
                let Some((head, path)) = split_entry(entry, if renamed { 9 } else { 8 }) else { continue };
                // For a rename, the old path takes the next entry.
                let old_path = if renamed { entries.next().map(utf8) } else { None };
                let xy = head[1];
                if xy.len() != 2 {
                    continue;
                }
                let path = utf8(path);
                if xy[0] != b'.' {
                    let moved = matches!(xy[0], b'R' | b'C');
                    status.staged.push(FileChange {
                        path: path.clone(),
                        old_path: if moved { old_path.clone() } else { None },
                        kind: kind_of(xy[0]),
                        lines: None,
                        versions: None,
                    });
                }
                if xy[1] != b'.' {
                    let moved = matches!(xy[1], b'R' | b'C');
                    status.unstaged.push(FileChange {
                        path,
                        old_path: if moved { old_path } else { None },
                        kind: kind_of(xy[1]),
                        lines: None,
                        versions: None,
                    });
                }
            }
            Some(b'u') => {
                if let Some((head, path)) = split_entry(entry, 10) {
                    // The three versions come last before the path: the ancestor, then the two sides.
                    let versions = Some(utf8(&head[7..].join(&b' ')));
                    status.unstaged.push(FileChange { path: utf8(path), old_path: None, kind: "conflict", lines: None, versions });
                }
            }
            Some(b'?') => {
                if let Some(path) = entry.get(2..) {
                    status.unstaged.push(FileChange { path: utf8(path), old_path: None, kind: "untracked", lines: None, versions: None });
                }
            }
            _ => {}
        }
    }
    status
}

/// Counts the changed files in the output of `git status --porcelain -z`.
fn count_changes(status: &[u8]) -> usize {
    let mut count = 0;
    let mut skip_next = false;
    for entry in status.split(|b| *b == 0) {
        if entry.is_empty() {
            continue;
        }
        if skip_next {
            // Old path of a rename: it belongs to the previous entry.
            skip_next = false;
            continue;
        }
        count += 1;
        if entry.len() > 2 && matches!(entry[0], b'R' | b'C') {
            skip_next = true;
        }
    }
    count
}

/// The paths that `git diff --name-only -z` lists.
fn parse_paths(raw: &[u8]) -> Vec<String> {
    raw.split(|b| *b == 0).filter(|path| !path.is_empty()).map(utf8).collect()
}

impl WorkingTree for Repo {
    fn status(&self) -> Result<Status, String> {
        let raw = self.step(&["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all"])?;
        let mut status = parse_status(&raw);
        status.operation = operation(&self.dir);
        Ok(status)
    }

    fn count_changes(&self) -> Result<usize, String> {
        self.step(&["status", "--porcelain", "-z", "--untracked-files=all"]).map(|out| count_changes(&out))
    }

    fn file_diff(&self, path: &str, old_path: Option<&str>, staged: bool) -> Result<Diff, String> {
        let mut args = vec!["diff", "--no-color", "--no-ext-diff", "-M"];
        if staged {
            args.push("--cached");
        }
        args.push("--");
        // Both paths are needed for git to recognize the rename.
        args.extend(old_path);
        args.push(path);
        self.diff(&args, Opts::default())
    }

    fn new_file_diff(&self, path: &str) -> Result<Diff, String> {
        // File unknown to git: it is compared with nothing. Code 1 means “differences”.
        let args = ["diff", "--no-color", "--no-ext-diff", "--no-index", "--", "/dev/null", path];
        self.diff(&args, Opts { accepted: &[1], ..Opts::default() })
    }

    fn touched(&self) -> Result<Vec<String>, String> {
        self.step(&["diff", "--name-only", "-z", "HEAD"]).map(|out| parse_paths(&out))
    }

    fn differing(&self, branch: &BranchRef) -> Result<Vec<String>, String> {
        self.step(&["diff", "--name-only", "-z", "HEAD", &branch.full()]).map(|out| parse_paths(&out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_v2_is_parsed() {
        let raw = b"# branch.oid abc\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +2 -1\0\
1 .M N... 100644 100644 100644 aaa bbb src/a b.rs\0\
1 MM N... 100644 100644 100644 aaa bbb both.rs\0\
2 R. N... 100644 100644 100644 aaa bbb R100 new name.rs\0old name.rs\0\
u UU N... 100644 100644 100644 100644 aaa bbb ccc clash.rs\0\
? notes/todo.md\0";
        let s = parse_status(raw);
        assert_eq!(s.head.as_deref(), Some("abc"));
        assert_eq!(s.branch.as_deref(), Some("main"));
        assert_eq!(s.upstream.as_deref(), Some("origin/main"));
        assert_eq!((s.ahead, s.behind), (2, 1));

        let staged: Vec<_> = s.staged.iter().map(|f| (f.path.as_str(), f.kind)).collect();
        assert_eq!(staged, vec![("both.rs", "modified"), ("new name.rs", "renamed")]);
        assert_eq!(s.staged[1].old_path.as_deref(), Some("old name.rs"));

        let unstaged: Vec<_> = s.unstaged.iter().map(|f| (f.path.as_str(), f.kind)).collect();
        assert_eq!(
            unstaged,
            vec![
                ("src/a b.rs", "modified"),
                ("both.rs", "modified"),
                ("clash.rs", "conflict"),
                ("notes/todo.md", "untracked"),
            ]
        );
        // A file in conflict says its versions: the ancestor, then the two sides.
        assert_eq!(s.unstaged[2].versions.as_deref(), Some("aaa bbb ccc"));
        assert!(s.unstaged.iter().filter(|f| f.versions.is_some()).count() == 1);
    }

    #[test]
    fn detached_head_has_no_branch() {
        let s = parse_status(b"# branch.oid (initial)\0# branch.head (detached)\0");
        assert_eq!(s, Status::default());
    }

    #[test]
    fn renames_count_once() {
        assert_eq!(count_changes(b" M a.rs\0R  new.rs\0old.rs\0?? c.md\0"), 3);
        assert_eq!(count_changes(b""), 0);
    }

    #[test]
    fn paths_keep_their_spaces() {
        assert_eq!(parse_paths(b" a.rs\0b c.rs\0"), [" a.rs", "b c.rs"]);
        assert!(parse_paths(b"").is_empty());
    }
}
