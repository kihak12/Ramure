//! Copies between two places: this machine and a host, two hosts, or two folders of one place.
//!
//! A transfer first counts what it copies, so that its progress is said in bytes, then copies
//! folder by folder, file by file. What cannot be copied is listed with why, and the rest goes
//! on; a lost connection or a cancel stops it. A file left half written is deleted: the files
//! already copied stay.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::Places;
use crate::files::model::entry::{Kind, Meta};
use crate::files::model::error::FsError;
use crate::files::model::paths;
use crate::files::model::transfer::{Failure, Progress, Summary, Taken, TransferParams, numbered};
use crate::files::ports::primary::{Report, TransferFiles};
use crate::files::ports::secondary::FileSystem;
use crate::shared::ports::secondary::Clock;

/// The size of a read: large enough for the parallel requests of SFTP to fill the network.
const CHUNK: usize = 256 * 1024;
/// The least time between two progress reports, in milliseconds.
const REPORT_EVERY: i64 = 100;

/// One thing to copy: a folder to create, or a file to write.
struct Item {
    src: String,
    dst: String,
    /// From the folder it is copied into, with "/": what the progress and the failures say.
    rel: String,
    meta: Meta,
}

/// What a link leads to, for a copy: a file is copied as a file, a folder is not followed.
enum Followed {
    File(Meta),
    Folder,
    Nothing,
}

async fn follow(fs: &dyn FileSystem, path: &str, meta: Meta) -> Result<Followed, FsError> {
    if meta.kind != Kind::Link {
        return Ok(match meta.kind {
            Kind::Dir => Followed::Folder,
            Kind::File => Followed::File(meta),
            _ => Followed::Nothing,
        });
    }
    Ok(match fs.stat(path).await {
        Ok(target) if target.kind == Kind::Dir => Followed::Folder,
        Ok(target) if target.kind == Kind::File => Followed::File(target),
        // A link that leads nowhere, or to something that is not a file.
        _ => Followed::Nothing,
    })
}

fn stop_if_canceled(cancel: &AtomicBool) -> Result<(), FsError> {
    if cancel.load(Ordering::Relaxed) { Err(FsError::Canceled) } else { Ok(()) }
}

/// What a transfer copies, from where to where.
pub struct Job<'a> {
    pub from: &'a dyn FileSystem,
    pub to: &'a dyn FileSystem,
    /// The two places are one: a file is never copied onto itself, nor a folder into itself.
    pub same: bool,
    pub sources: &'a [String],
    pub dest: &'a str,
    pub taken: Taken,
}

/// Why an item is left out when its name, where it is copied, would lead out of its folder.
const NOT_A_NAME: &str = "Its name cannot be used at the destination.";

/// Lists everything to copy, folders before what they hold.
async fn count(job: &Job<'_>, cancel: &AtomicBool, summary: &mut Summary) -> Result<Vec<Item>, FsError> {
    let Job { from, to, same, sources, dest, taken } = *job;
    let mut items = Vec::new();
    // The names of a server are not trusted: one may be a path that leads out of the folder.
    let refused = |name: &str| !from.trusts_names() && !to.paths().accepts(name);
    // The names this copy brings, and the free names it chose: none is given twice.
    let mut claimed: std::collections::HashSet<String> = sources.iter().map(|source| from.paths().name_of(source)).collect();
    for source in sources {
        stop_if_canceled(cancel)?;
        let name = from.paths().name_of(source);
        if refused(&name) {
            summary.failed.push(Failure { path: name, reason: NOT_A_NAME.into() });
            continue;
        }
        let mut target = to.paths().join(dest, &name);
        let mut rel = name.clone();
        if same && target == *source {
            summary.failed.push(Failure { path: name, reason: "It is already in this folder.".into() });
            continue;
        }
        if same && from.paths().inside(source, dest) {
            summary.failed.push(Failure { path: name, reason: "A folder cannot be copied into itself.".into() });
            continue;
        }
        let Some(meta) = from.lstat(source).await? else {
            summary.failed.push(Failure { path: name, reason: "It no longer exists.".into() });
            continue;
        };
        let followed = follow(from, source, meta).await?;
        let is_dir = matches!(followed, Followed::Folder);
        if meta.kind == Kind::Link && is_dir {
            summary.links.push(name);
            continue;
        }
        if let Some(there) = to.lstat(&target).await? {
            if taken == Taken::Skip {
                summary.skipped.push(name);
                continue;
            }
            if taken == Taken::KeepBoth {
                // The first numbered name that neither the folder nor this copy has.
                let mut n = 1;
                let fresh = loop {
                    let candidate = numbered(&name, is_dir, n);
                    n += 1;
                    if !claimed.contains(&candidate) && to.lstat(&to.paths().join(dest, &candidate)).await?.is_none() {
                        break candidate;
                    }
                };
                claimed.insert(fresh.clone());
                target = to.paths().join(dest, &fresh);
                summary.renamed.push((name.clone(), fresh.clone()));
                rel = fresh;
            } else if there.is_dir() != is_dir {
                let reason = if is_dir {
                    "The folder has a file of that name: rename one of them first."
                } else {
                    "The folder has a folder of that name: rename one of them first."
                };
                summary.failed.push(Failure { path: name, reason: reason.into() });
                continue;
            }
        }
        match followed {
            Followed::File(meta) => items.push(Item { src: source.clone(), dst: target, rel, meta }),
            Followed::Nothing => {
                summary.failed.push(Failure { path: rel, reason: "It is neither a file nor a folder.".into() });
            }
            Followed::Folder => {
                // Depth first, without recursion; a folder is listed before what it holds.
                let mut pending = vec![(source.clone(), target, rel)];
                while let Some((src, dst, rel)) = pending.pop() {
                    stop_if_canceled(cancel)?;
                    items.push(Item { src: src.clone(), dst: dst.clone(), rel: rel.clone(), meta });
                    let children = match from.children(&src).await {
                        Ok(children) => children,
                        Err(FsError::Lost) => return Err(FsError::Lost),
                        Err(e) => {
                            summary.failed.push(Failure { path: rel, reason: e.message() });
                            items.pop();
                            continue;
                        }
                    };
                    for (child, meta) in children {
                        if refused(&child) {
                            summary.failed.push(Failure { path: format!("{rel}/{child}"), reason: NOT_A_NAME.into() });
                            continue;
                        }
                        let (src, dst, rel) = (from.paths().join(&src, &child), to.paths().join(&dst, &child), format!("{rel}/{child}"));
                        match follow(from, &src, meta).await? {
                            Followed::Folder if meta.kind == Kind::Link => summary.links.push(rel),
                            Followed::Folder => pending.push((src, dst, rel)),
                            Followed::File(meta) => items.push(Item { src, dst, rel, meta }),
                            Followed::Nothing => {
                                summary.failed.push(Failure { path: rel, reason: "It is neither a file nor a folder.".into() })
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(items)
}

/// Copies one file: the bytes written, or why it could not be copied. A lost connection or a
/// cancel stops the whole transfer.
async fn copy_file(
    from: &dyn FileSystem,
    to: &dyn FileSystem,
    item: &Item,
    cancel: &AtomicBool,
    progress: &mut Progress,
    report: &mut (impl FnMut(&Progress, bool) + Send),
) -> Result<Result<u64, String>, FsError> {
    let lost = || from.is_lost() || to.is_lost();
    let mut reader = match from.reader(&item.src).await {
        Ok(reader) => reader,
        Err(FsError::Lost) => return Err(FsError::Lost),
        Err(e) => return Ok(Err(e.message())),
    };
    // The file is written under a name of its own, then renamed: a file already there is replaced
    // only by a whole one, and a transfer that stops leaves no half file under the real name.
    let name = to.paths().name_of(&item.dst);
    let part = match to.paths().parent_of(&item.dst) {
        Some(dir) => to.paths().join(&dir, &paths::part_name(&name)),
        None => return Ok(Err("The root of the disk cannot be written.".into())),
    };
    let mut writer = match to.writer(&part).await {
        Ok(writer) => writer,
        Err(FsError::Lost) => return Err(FsError::Lost),
        Err(e) => return Ok(Err(e.message())),
    };
    let mut buffer = vec![0u8; CHUNK];
    let mut written = 0u64;
    let outcome: Result<(), Result<String, FsError>> = async {
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(Err(FsError::Canceled));
            }
            let n = match reader.read(&mut buffer).await {
                Ok(0) => break,
                Ok(n) => n,
                Err(_) if lost() => return Err(Err(FsError::Lost)),
                Err(e) => return Err(Ok(format!("It could not be read: {e}"))),
            };
            if let Err(e) = writer.write_all(&buffer[..n]).await {
                return Err(if lost() { Err(FsError::Lost) } else { Ok(format!("It could not be written: {e}")) });
            }
            written += n as u64;
            progress.bytes_done += n as u64;
            report(progress, false);
        }
        // Closing the file is where a server says the last writes failed.
        match writer.shutdown().await {
            Ok(()) => Ok(()),
            Err(_) if lost() => Err(Err(FsError::Lost)),
            Err(e) => Err(Ok(format!("It could not be written: {e}"))),
        }
    }
    .await;
    drop(writer);
    let outcome = match outcome {
        Ok(()) => {
            if let Some(mode) = item.meta.mode {
                to.set_mode(&part, mode & 0o7777).await;
            }
            put_in_place(to, &part, &item.dst).await.map_err(|e| match e {
                FsError::Lost => Err(FsError::Lost),
                other => Ok(other.message()),
            })
        }
        Err(stop) => Err(stop),
    };
    match outcome {
        Ok(()) => Ok(Ok(written)),
        Err(stop) => {
            // A file left half written would pass for a copy: it goes.
            if !to.is_lost() {
                let _ = to.remove_file(&part).await;
            }
            progress.bytes_done -= written;
            match stop {
                Ok(reason) => Ok(Err(reason)),
                Err(e) => Err(e),
            }
        }
    }
}

/// Gives the written file its real name, in place of the file that may be there. A server may
/// refuse to rename onto a file that exists (SFTP version 3): the old one goes first, once the
/// new one is whole.
async fn put_in_place(to: &dyn FileSystem, part: &str, dst: &str) -> Result<(), FsError> {
    if !to.replaces_in_one_step() && to.lstat(dst).await?.is_some() {
        to.remove_file(dst).await?;
    }
    to.rename(part, dst).await
}

/// Copies `sources` into the folder `dest`. `report` hears the progress, at most every 100 ms
/// unless it is asked for at once (`true`).
pub async fn run(job: &Job<'_>, cancel: &AtomicBool, mut report: impl FnMut(&Progress, bool) + Send) -> Result<Summary, FsError> {
    let Job { from, to, dest, .. } = *job;
    let mut summary = Summary::default();
    let mut progress = Progress { counting: true, ..Progress::default() };
    report(&progress, true);
    // The folder must be there: dropping onto a pane that has just lost it says so.
    match to.stat(dest).await {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => return Err(FsError::other(format!("{dest} is not a folder."))),
        Err(e) => return Err(e),
    }
    let items = count(job, cancel, &mut summary).await?;
    progress.counting = false;
    progress.files_total = items.iter().filter(|item| !item.meta.is_dir()).count() as u64;
    progress.bytes_total = items.iter().filter(|item| !item.meta.is_dir()).map(|item| item.meta.size).sum();
    report(&progress, true);

    // The folders that could not be created: what they hold is not tried.
    let mut broken: Vec<String> = Vec::new();
    let under = |rel: &str, broken: &[String]| broken.iter().any(|dir| rel.starts_with(&format!("{dir}/")));
    for item in &items {
        stop_if_canceled(cancel)?;
        if under(&item.rel, &broken) {
            continue;
        }
        if item.meta.is_dir() {
            let made = match to.lstat(&item.dst).await? {
                Some(there) if there.is_dir() => Ok(()),
                Some(_) => Err("A file of that name is in the way.".to_string()),
                None => match to.mkdir(&item.dst).await {
                    Ok(()) => Ok(()),
                    Err(FsError::Lost) => return Err(FsError::Lost),
                    Err(e) => Err(e.message()),
                },
            };
            match made {
                Ok(()) => summary.folders += 1,
                Err(reason) => {
                    summary.failed.push(Failure { path: item.rel.clone(), reason });
                    broken.push(item.rel.clone());
                }
            }
            continue;
        }
        progress.current = item.rel.clone();
        report(&progress, true);
        match copy_file(from, to, item, cancel, &mut progress, &mut report).await? {
            Ok(bytes) => {
                summary.files += 1;
                summary.bytes += bytes;
            }
            Err(reason) => summary.failed.push(Failure { path: item.rel.clone(), reason }),
        }
        progress.files_done += 1;
        report(&progress, true);
    }
    Ok(summary)
}

pub struct Transfers {
    places: Arc<Places>,
    clock: Arc<dyn Clock>,
    /// The transfers under way, by the id the interface gave them: setting the flag cancels one.
    under_way: Mutex<HashMap<u32, Arc<AtomicBool>>>,
}

impl Transfers {
    pub fn new(places: Arc<Places>, clock: Arc<dyn Clock>) -> Self {
        Transfers { places, clock, under_way: Mutex::default() }
    }
}

#[async_trait]
impl TransferFiles for Transfers {
    async fn start(&self, params: TransferParams, report: &mut Report<'_>) -> Result<Summary, FsError> {
        let from = self.places.at(params.from)?;
        let to = self.places.at(params.to)?;
        let cancel = Arc::new(AtomicBool::new(false));
        if let Ok(mut under_way) = self.under_way.lock() {
            under_way.insert(params.id, cancel.clone());
        }
        let job = Job {
            from: &*from,
            to: &*to,
            same: params.from == params.to,
            sources: &params.sources,
            dest: &params.dest,
            taken: params.taken,
        };
        let mut last = None;
        let result = run(&job, &cancel, |progress: &Progress, at_once: bool| {
            let now = self.clock.now();
            // A clock set back does not silence what is left of the transfer.
            if at_once || last.is_none_or(|last: i64| (now - last).abs() >= REPORT_EVERY) {
                last = Some(now);
                report(progress);
            }
        })
        .await;
        if let Ok(mut under_way) = self.under_way.lock() {
            under_way.remove(&params.id);
        }
        result
    }

    fn cancel(&self, id: u32) {
        if let Some(flag) = self.under_way.lock().ok().and_then(|under_way| under_way.get(&id).cloned()) {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::model::place::Place;
    use crate::memory::files::MemoryFs;
    use crate::memory::shared::Counter;

    async fn copy(from: &MemoryFs, to: &MemoryFs, sources: &[&str], dest: &str, taken: Taken) -> Result<Summary, FsError> {
        let sources: Vec<String> = sources.iter().map(|source| source.to_string()).collect();
        let cancel = AtomicBool::new(false);
        run(&Job { from, to, same: false, sources: &sources, dest, taken }, &cancel, |_, _| {}).await
    }

    /// The same, from one folder to another of one place.
    async fn copy_within(fs: &MemoryFs, sources: &[&str], dest: &str, taken: Taken) -> Result<Summary, FsError> {
        let sources: Vec<String> = sources.iter().map(|source| source.to_string()).collect();
        let cancel = AtomicBool::new(false);
        run(&Job { from: fs, to: fs, same: true, sources: &sources, dest, taken }, &cancel, |_, _| {}).await
    }

    fn reasons(summary: &Summary) -> Vec<(&str, &str)> {
        summary.failed.iter().map(|failure| (failure.path.as_str(), failure.reason.as_str())).collect()
    }

    #[tokio::test]
    async fn a_folder_is_copied_with_what_it_holds() {
        let big = "7".repeat(600_000);
        let machine = MemoryFs::machine()
            .file("/src/site/index.html", "<h1>hi</h1>")
            .file("/src/site/css/main.css", &big)
            .folder("/src/site/empty")
            .file("/src/site/run.sh", "#!/bin/sh\n")
            .mode("/src/site/run.sh", 0o755)
            .link("/src/site/elsewhere", "/home/ada")
            .link("/src/site/home.html", "/src/site/index.html")
            .link("/src/site/broken", "/nowhere");
        let server = MemoryFs::server().folder("/srv");
        let summary = copy(&machine, &server, &["/src/site"], "/srv", Taken::Skip).await.unwrap();
        // The links to a file are copied as files, and nothing is left under the name of a file
        // being written.
        assert_eq!(server.tree("/srv"), ["site", "site/css", "site/css/main.css", "site/empty", "site/home.html", "site/index.html", "site/run.sh"]);
        assert_eq!(server.text("/srv/site/css/main.css"), Some(big));
        assert_eq!(server.text("/srv/site/home.html").as_deref(), Some("<h1>hi</h1>"));
        assert_eq!(server.mode_of("/srv/site/run.sh"), Some(0o755));
        assert_eq!((summary.folders, summary.files), (3, 4));
        // A link to a folder is not followed, and one that leads nowhere is said.
        assert_eq!(summary.links, ["site/elsewhere"]);
        assert_eq!(reasons(&summary), [("site/broken", "It is neither a file nor a folder.")]);
    }

    #[tokio::test]
    async fn a_name_already_there_is_skipped_or_replaced() {
        // This machine replaces the file in one step; a server refuses the rename, and the old file
        // goes first.
        for to in [MemoryFs::machine(), MemoryFs::server()] {
            let from = MemoryFs::machine().file("/src/a.txt", "new");
            let to = to.file("/dest/a.txt", "old");
            let summary = copy(&from, &to, &["/src/a.txt"], "/dest", Taken::Skip).await.unwrap();
            assert_eq!((summary.files, summary.skipped.as_slice()), (0, ["a.txt".to_string()].as_slice()));
            assert_eq!(to.text("/dest/a.txt").as_deref(), Some("old"));

            let summary = copy(&from, &to, &["/src/a.txt"], "/dest", Taken::Replace).await.unwrap();
            assert_eq!((summary.files, reasons(&summary)), (1, vec![]));
            assert_eq!(to.text("/dest/a.txt").as_deref(), Some("new"));
            assert_eq!(to.tree("/dest"), ["a.txt"]);
        }
    }

    #[tokio::test]
    async fn keeping_both_copies_under_the_first_free_name() {
        let from = MemoryFs::machine().file("/src/a.txt", "new").file("/src/a (1).txt", "other").file("/src/conf/x", "x");
        let to = MemoryFs::server().file("/dest/a.txt", "old").file("/dest/a (2).txt", "older").folder("/dest/conf");
        let summary = copy(&from, &to, &["/src/a.txt", "/src/a (1).txt", "/src/conf"], "/dest", Taken::KeepBoth).await.unwrap();
        // "a (1).txt" is a name this copy brings, "a (2).txt" one the folder has: "a (3).txt" is free.
        assert_eq!(summary.renamed, [("a.txt".to_string(), "a (3).txt".to_string()), ("conf".to_string(), "conf (1)".to_string())]);
        // A folder is copied whole beside the one there, never merged.
        assert_eq!(to.tree("/dest"), ["a (1).txt", "a (2).txt", "a (3).txt", "a.txt", "conf", "conf (1)", "conf (1)/x"]);
        let texts = ["a.txt", "a (1).txt", "a (2).txt", "a (3).txt"].map(|name| to.text(&format!("/dest/{name}")).unwrap());
        assert_eq!(texts, ["old", "other", "older", "new"]);
    }

    #[tokio::test]
    async fn a_folder_replaces_a_folder_by_merging_but_never_a_file() {
        let from = MemoryFs::machine().file("/src/conf/a", "new").folder("/src/data").file("/src/notes", "a file");
        let to = MemoryFs::server().file("/dest/conf/a", "old").file("/dest/conf/b", "kept").file("/dest/data", "a file").folder("/dest/notes");
        let summary = copy(&from, &to, &["/src/conf", "/src/data", "/src/notes"], "/dest", Taken::Replace).await.unwrap();
        assert_eq!(to.text("/dest/conf/a").as_deref(), Some("new"));
        assert_eq!(to.text("/dest/conf/b").as_deref(), Some("kept"));
        assert_eq!(to.text("/dest/data").as_deref(), Some("a file"));
        assert_eq!(
            reasons(&summary),
            [
                ("data", "The folder has a file of that name: rename one of them first."),
                ("notes", "The folder has a folder of that name: rename one of them first.")
            ]
        );
    }

    #[tokio::test]
    async fn a_file_is_never_copied_onto_itself_nor_a_folder_into_itself() {
        let server = MemoryFs::server().file("/srv/a.txt", "keep me").folder("/srv/app/build");
        let summary = copy_within(&server, &["/srv/a.txt"], "/srv", Taken::Replace).await.unwrap();
        assert_eq!(reasons(&summary), [("a.txt", "It is already in this folder.")]);
        assert_eq!(server.text("/srv/a.txt").as_deref(), Some("keep me"));
        let summary = copy_within(&server, &["/srv/app"], "/srv/app/build", Taken::Replace).await.unwrap();
        assert_eq!(reasons(&summary), [("app", "A folder cannot be copied into itself.")]);
        assert_eq!(server.tree("/srv/app"), ["build"]);
    }

    #[tokio::test]
    async fn a_name_that_leads_out_of_the_folder_is_refused_on_this_machine() {
        let server = MemoryFs::server().file("/srv/site/index.html", "hi").lie("/srv/site", "../../.bashrc");
        let machine = MemoryFs::machine().folder("/dest");
        let summary = copy(&server, &machine, &["/srv/site"], "/dest", Taken::Replace).await.unwrap();
        assert_eq!(reasons(&summary), [("site/../../.bashrc", NOT_A_NAME)]);
        assert_eq!(machine.tree("/dest"), ["site", "site/index.html"]);
    }

    #[tokio::test]
    async fn a_name_that_leads_out_of_the_folder_is_refused_on_another_server_too() {
        let from = MemoryFs::server().file("/srv/site/index.html", "hi").file("/srv/site/z", "z").lie("/srv/site", "../../etc/evil");
        let to = MemoryFs::server().folder("/dest");
        let summary = copy(&from, &to, &["/srv/site"], "/dest", Taken::Replace).await.unwrap();
        assert_eq!(reasons(&summary), [("site/../../etc/evil", NOT_A_NAME)]);
        assert_eq!(to.tree("/dest"), ["site", "site/index.html", "site/z"]);
        // A source named "..", which would copy into the folder above.
        let summary = copy(&from, &to, &["/srv/site/.."], "/dest", Taken::Replace).await.unwrap();
        assert_eq!(reasons(&summary), [("..", NOT_A_NAME)]);
    }

    #[tokio::test]
    async fn a_backslash_and_a_colon_are_letters_of_a_name_between_servers() {
        let from = MemoryFs::server().file("/srv/logs/12:30.log", "a").file("/srv/logs/a\\b", "b").file("/srv/C:x", "c");
        let to = MemoryFs::server().folder("/dest");
        let summary = copy(&from, &to, &["/srv/logs", "/srv/C:x"], "/dest", Taken::Skip).await.unwrap();
        assert_eq!(reasons(&summary), []);
        assert_eq!(to.tree("/dest"), ["C:x", "logs", "logs/12:30.log", "logs/a\\b"]);
    }

    #[tokio::test]
    async fn what_cannot_be_copied_is_said_and_the_rest_goes_on() {
        let from = MemoryFs::server().file("/srv/site/a", "a").file("/srv/site/secret", "b").file("/srv/site/private/c", "c").file("/srv/site/z", "z");
        let from = from.deny("/srv/site/secret").deny("/srv/site/private");
        let to = MemoryFs::machine().folder("/dest");
        let summary = copy(&from, &to, &["/srv/site", "/srv/gone"], "/dest", Taken::Skip).await.unwrap();
        assert_eq!(
            reasons(&summary),
            [
                ("site/private", "Access denied to /srv/site/private."),
                ("gone", "It no longer exists."),
                ("site/secret", "Access denied to /srv/site/secret.")
            ]
        );
        assert_eq!(to.tree("/dest"), ["site", "site/a", "site/z"]);
        // The folder to copy into has to be there.
        let gone = copy(&from, &to, &["/srv/site"], "/nowhere", Taken::Skip).await.unwrap_err();
        assert_eq!(gone.message(), "/nowhere does not exist, or no longer does.");
        let file = copy(&from, &to, &["/srv/site"], "/dest/site/a", Taken::Skip).await.unwrap_err();
        assert_eq!(file.message(), "/dest/site/a is not a folder.");
    }

    #[tokio::test]
    async fn a_connection_cut_while_reading_stops_the_transfer_and_leaves_no_half_file() {
        // The first file goes through, and the connection is cut in the middle of the second one.
        let server = MemoryFs::server().file("/srv/a", "a".repeat(1000)).file("/srv/b", "b".repeat(1000)).file("/srv/c", "c").cut_after(1500);
        let machine = MemoryFs::machine().file("/dest/b", "old");
        let stopped = copy(&server, &machine, &["/srv/a", "/srv/b", "/srv/c"], "/dest", Taken::Replace).await;
        assert_eq!(stopped.unwrap_err(), FsError::Lost);
        assert_eq!(machine.tree("/dest"), ["a", "b"]);
        assert_eq!(machine.text("/dest/a").map(|text| text.len()), Some(1000));
        // The file that was to be replaced is still the old one.
        assert_eq!(machine.text("/dest/b").as_deref(), Some("old"));
    }

    #[tokio::test]
    async fn a_connection_cut_while_writing_never_touches_the_file_under_its_name() {
        let machine = MemoryFs::machine().file("/src/b", "b".repeat(1000)).file("/src/c", "c");
        let server = MemoryFs::server().file("/srv/b", "old").cut_after(400);
        let stopped = copy(&machine, &server, &["/src/b", "/src/c"], "/srv", Taken::Replace).await;
        assert_eq!(stopped.unwrap_err(), FsError::Lost);
        assert_eq!(server.text("/srv/b").as_deref(), Some("old"));
        // The part that went through cannot be deleted any more: it keeps the name of a part.
        assert_eq!(server.tree("/srv"), [".b.ramure-part", "b"]);
    }

    #[tokio::test]
    async fn a_connection_already_lost_is_said_as_such() {
        let (server, machine) = (MemoryFs::server().file("/srv/a", "a"), MemoryFs::machine().folder("/dest"));
        server.close().await;
        assert_eq!(copy(&server, &machine, &["/srv/a"], "/dest", Taken::Skip).await.unwrap_err(), FsError::Lost);
        assert_eq!(copy(&machine, &server, &["/dest"], "/srv", Taken::Skip).await.unwrap_err(), FsError::Lost);
    }

    #[tokio::test]
    async fn a_canceled_transfer_stops_before_copying() {
        let (from, to) = (MemoryFs::machine().file("/src/a.txt", "x"), MemoryFs::server().folder("/dest"));
        let sources = ["/src/a.txt".to_string()];
        let job = Job { from: &from, to: &to, same: false, sources: &sources, dest: "/dest", taken: Taken::Skip };
        assert_eq!(run(&job, &AtomicBool::new(true), |_, _| {}).await.unwrap_err(), FsError::Canceled);
        assert!(to.tree("/dest").is_empty());
    }

    #[tokio::test]
    async fn a_transfer_canceled_in_the_middle_of_a_file_deletes_its_part() {
        let (from, to) = (MemoryFs::machine().file("/src/a", "a").file("/src/b", "b".repeat(3 * CHUNK)), MemoryFs::server().folder("/dest"));
        let sources = ["/src/a".to_string(), "/src/b".to_string()];
        let job = Job { from: &from, to: &to, same: false, sources: &sources, dest: "/dest", taken: Taken::Skip };
        let cancel = AtomicBool::new(false);
        let mut last = Progress::default();
        let stopped = run(&job, &cancel, |progress, _| {
            cancel.store(progress.bytes_done > CHUNK as u64, Ordering::Relaxed);
            last = progress.clone();
        })
        .await;
        assert_eq!(stopped.unwrap_err(), FsError::Canceled);
        assert_eq!((last.current.as_str(), last.bytes_done), ("b", 1 + CHUNK as u64));
        assert_eq!(to.tree("/dest"), ["a"]);
    }

    #[tokio::test]
    async fn the_progress_counts_bytes_and_files() {
        let (from, to) = (MemoryFs::machine().file("/src/a", "1".repeat(1000)).file("/src/b", "1".repeat(500)), MemoryFs::server().folder("/dest"));
        let sources = ["/src/a".to_string(), "/src/b".to_string()];
        let job = Job { from: &from, to: &to, same: false, sources: &sources, dest: "/dest", taken: Taken::Skip };
        let mut last = Progress::default();
        run(&job, &AtomicBool::new(false), |p, _| last = p.clone()).await.unwrap();
        assert_eq!((last.files_done, last.files_total, last.bytes_done, last.bytes_total), (2, 2, 1500, 1500));
        assert!(!last.counting);
    }

    /// A transfer as the interface asks for it, from this machine to the first connection.
    fn asked(sources: &[&str]) -> TransferParams {
        TransferParams {
            id: 7,
            from: Place::Local,
            to: Place::Remote { id: 1 },
            sources: sources.iter().map(|source| source.to_string()).collect(),
            dest: "/srv".into(),
            taken: Taken::Skip,
        }
    }

    fn transfers(machine: MemoryFs, server: &MemoryFs) -> Transfers {
        let places = Places::of(Arc::new(machine));
        assert_eq!(places.add(Arc::new(server.clone())), Ok(1));
        Transfers::new(Arc::new(places), Arc::new(Counter::default()))
    }

    #[tokio::test]
    async fn the_progress_is_said_at_the_steps_and_from_time_to_time_between_them() {
        // The clock advances by 1 ms at each piece: one report in a hundred is due.
        let server = MemoryFs::server().folder("/srv");
        let transfers = transfers(MemoryFs::machine().file("/src/big", vec![1; 250 * CHUNK]), &server);
        let mut said = Vec::new();
        let summary = transfers.start(asked(&["/src/big"]), &mut |p: &Progress| said.push(p.bytes_done / CHUNK as u64)).await.unwrap();
        assert_eq!(summary.bytes, 250 * CHUNK as u64);
        assert_eq!(said, [0, 0, 0, 100, 200, 250]);
        assert!(transfers.under_way.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_transfer_is_canceled_by_its_id() {
        let server = MemoryFs::server().folder("/srv");
        let transfers = transfers(MemoryFs::machine().file("/src/a", "a"), &server);
        // Another id, or a transfer that is over: nothing happens.
        transfers.cancel(8);
        let stopped = transfers.start(asked(&["/src/a"]), &mut |_: &Progress| transfers.cancel(7)).await;
        assert_eq!(stopped.unwrap_err(), FsError::Canceled);
        assert!(server.tree("/srv").is_empty());
        let unknown = TransferParams { to: Place::Remote { id: 2 }, ..asked(&["/src/a"]) };
        assert_eq!(transfers.start(unknown, &mut |_: &Progress| {}).await.unwrap_err(), FsError::Lost);
    }
}
