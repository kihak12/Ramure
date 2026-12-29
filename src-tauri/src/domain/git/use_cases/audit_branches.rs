//! Cleaning up the local branches whose work has landed in main (guidelines, 9.30): what each one
//! holds that main does not, then the deletion of those the user checked, in one action.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path};

use serde::Serialize;

use super::ops::{ENGLISH, parse_track};
use super::undo::{DeletedBranch, branch_sha, current_branch, quiet};
use super::{CommandLog, Done, Failed, Opts, blocking, check_name, run, step, step_with, text};

type Reply<T> = Result<Done<T>, Failed>;

/// The branches read against main.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Audit {
    /// Main as a local branch, when it exists: `main`.
    pub base: Option<String>,
    /// Main on the remote, when it exists: `origin/main`.
    pub remote_base: Option<String>,
    pub branches: Vec<Audited>,
}

/// A local branch, as main sees it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Audited {
    pub name: String,
    pub sha: String,
    /// The remote branch it tracks, even gone: what an undo links it to again.
    pub upstream: Option<String>,
    /// Its remote branch no longer exists.
    pub gone: bool,
    /// The remote branch that stays when it is deleted: its upstream when not gone, or else a
    /// branch of the same name on the default remote.
    pub remote_branch: Option<String>,
    /// All its commits are in main.
    pub merged: bool,
    /// Its commits are not in main, but merging it would change nothing, as after a squash merge.
    pub content: bool,
    /// Its tip is that of main, and it has not moved since it was created: no commit of its own
    /// yet. A branch merged by a fast-forward has the same tip, but it moved.
    pub fresh: bool,
    /// How many of its commits no other branch, remote branch or tag holds, and the subject of
    /// the last; read only for a branch whose changes are not in main.
    pub lost: u32,
    pub last_lost: Option<String>,
    /// Another worktree where it is checked out, as seen from this one: git cannot delete it.
    pub worktree: Option<String>,
}

struct Local {
    name: String,
    sha: String,
    upstream: Option<String>,
    gone: bool,
    current: bool,
}

/// Main, here or on the remote: its name, its commit and its tree.
struct Base {
    name: String,
    full: String,
    sha: String,
    tree: String,
}

/// The commands a worker ran, and the branches it read.
type Part = (Vec<CommandLog>, Result<Vec<Audited>, String>);

/// What every branch is compared with.
struct Context {
    bases: Vec<Base>,
    /// The local branch that is main, compared with the remote only.
    local_base: Option<String>,
    /// The branches merged into each base, in the order of `bases`.
    merged: Vec<HashSet<String>>,
    /// `merge-tree --write-tree` exists (git 2.38).
    merge_tree: bool,
    remote: Option<String>,
    remote_refs: HashSet<String>,
    worktrees: HashMap<String, String>,
    head: bool,
}

/// The local branches and the remote branches, read in one command.
fn read_refs(journal: &mut Vec<CommandLog>, repo: &Path) -> Result<(Vec<Local>, HashSet<String>), String> {
    let format = "--format=%(refname)%1f%(objectname)%1f%(upstream:short)%1f%(upstream:track)%1f%(HEAD)";
    // git translates `upstream:track`: English is forced to read it.
    let opts = Opts { envs: &ENGLISH, ..Opts::default() };
    let raw = step_with(journal, repo, &["for-each-ref", format, "refs/heads", "refs/remotes"], opts)?;
    let (mut locals, mut remotes) = (Vec::new(), HashSet::new());
    for line in String::from_utf8_lossy(&raw.stdout).lines() {
        let fields: Vec<&str> = line.split('\x1f').collect();
        let [full, sha, upstream, track, head] = fields[..] else { continue };
        if let Some(name) = full.strip_prefix("refs/heads/") {
            let (_, _, gone) = parse_track(track);
            locals.push(Local {
                name: name.into(),
                sha: sha.into(),
                upstream: (!upstream.is_empty()).then(|| upstream.to_string()),
                gone,
                current: head == "*",
            });
        } else if let Some(name) = full.strip_prefix("refs/remotes/") {
            remotes.insert(name.to_string());
        }
    }
    Ok((locals, remotes))
}

/// Main: the default branch that the remote names (`origin/HEAD`), or else main, or else master;
/// here, on the remote, or both.
fn bases(repo: &Path, remote: Option<&str>) -> Vec<Base> {
    let base = |full: String, name: String| -> Option<Base> {
        let sha = quiet(repo, &["rev-parse", "--verify", "-q", &format!("{full}^{{commit}}")])?;
        let tree = quiet(repo, &["rev-parse", "--verify", "-q", &format!("{sha}^{{tree}}")])?;
        Some(Base { name, full, sha, tree })
    };
    let pick = |name: &str| -> Vec<Base> {
        let here = base(format!("refs/heads/{name}"), name.to_string());
        let there = remote.and_then(|r| base(format!("refs/remotes/{r}/{name}"), format!("{r}/{name}")));
        here.into_iter().chain(there).collect()
    };
    if let Some(remote) = remote {
        let head = quiet(repo, &["symbolic-ref", "-q", "--short", &format!("refs/remotes/{remote}/HEAD")]);
        if let Some(name) = head.as_deref().and_then(|h| h.strip_prefix(&format!("{remote}/"))) {
            let found = pick(name);
            if !found.is_empty() {
                return found;
            }
        }
    }
    let main = pick("main");
    if main.is_empty() { pick("master") } else { main }
}

fn merged_into(journal: &mut Vec<CommandLog>, repo: &Path, base: &Base) -> Result<HashSet<String>, String> {
    let merged = format!("--merged={}", base.full);
    let out = step(journal, repo, &["for-each-ref", "--format=%(refname)", &merged, "refs/heads"])?;
    Ok(text(&out).lines().filter_map(|l| l.strip_prefix("refs/heads/")).map(str::to_string).collect())
}

/// git 2.38 or later, which has `merge-tree --write-tree`.
fn has_merge_tree(repo: &Path) -> bool {
    let Ok(out) = run(repo, &["version"]) else { return false };
    let version = text(&out);
    let mut parts = version.split_whitespace().nth(2).unwrap_or("").split('.').map(|n| n.parse::<u32>().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0)) >= (2, 38)
}

/// The branches checked out in the other worktrees, each with where, as seen from this one.
fn worktrees(journal: &mut Vec<CommandLog>, repo: &Path) -> HashMap<String, String> {
    let Ok(out) = step(journal, repo, &["worktree", "list", "--porcelain"]) else { return HashMap::new() };
    let top = quiet(repo, &["rev-parse", "--show-toplevel"]).unwrap_or_default();
    let mut found = HashMap::new();
    let mut at = String::new();
    for line in String::from_utf8_lossy(&out).lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            at = path.to_string();
        } else if let Some(name) = line.strip_prefix("branch refs/heads/")
            && at != top
        {
            found.insert(name.to_string(), relative(Path::new(&top), Path::new(&at)));
        }
    }
    found
}

/// `path` as seen from `from`: `../shop-hotfix`; the whole path when they share no folder, or
/// when it is more than two folders up.
fn relative(from: &Path, path: &Path) -> String {
    let a: Vec<Component> = from.components().collect();
    let b: Vec<Component> = path.components().collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let shares_a_folder = a[..common].iter().any(|c| matches!(c, Component::Normal(_)));
    let up = a.len() - common;
    if !shares_a_folder || up > 2 {
        return path.display().to_string();
    }
    let mut parts: Vec<String> = vec!["..".into(); up];
    parts.extend(b[common..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    if parts.is_empty() { ".".into() } else { parts.join("/") }
}

/// Merging `sha` into `base` would leave its tree as it is: the changes of the branch are there.
fn changes_in(journal: &mut Vec<CommandLog>, repo: &Path, base: &Base, sha: &str) -> bool {
    // Exit code 1: the merge has conflicts, so the changes are not all there.
    let opts = Opts { accepted: &[1], ..Opts::default() };
    match step_with(journal, repo, &["merge-tree", "--write-tree", &base.sha, sha], opts) {
        Ok(out) if out.status.success() => text(&out.stdout).lines().next() == Some(base.tree.as_str()),
        _ => false,
    }
}

/// The commits of the branch that no other branch, remote branch, tag or HEAD holds: their count
/// and the subject of the last.
fn lost(journal: &mut Vec<CommandLog>, repo: &Path, name: &str, sha: &str, head: bool) -> Result<(u32, Option<String>), String> {
    // `--exclude` takes the name without `refs/heads/`, and applies to the `--branches` after it.
    let exclude = format!("--exclude={name}");
    let mut args = vec![sha, "--not", exclude.as_str(), "--branches", "--remotes", "--tags"];
    if head {
        args.push("HEAD");
    }
    let count_args: Vec<&str> = ["rev-list", "--count"].into_iter().chain(args.iter().copied()).collect();
    let count = text(&step(journal, repo, &count_args)?).parse().unwrap_or(0);
    if count == 0 {
        return Ok((0, None));
    }
    let log_args: Vec<&str> = ["log", "-1", "--format=%s"].into_iter().chain(args.iter().copied()).collect();
    let last = text(&step(journal, repo, &log_args)?);
    Ok((count, Some(last)))
}

/// The branch has not moved since it was created: its reflog holds one entry at most. With no
/// reflog, it is taken as not moved, so the branch stays unchecked.
fn never_moved(journal: &mut Vec<CommandLog>, repo: &Path, name: &str) -> bool {
    let full = format!("refs/heads/{name}");
    step(journal, repo, &["reflog", "show", "-n", "2", "--format=%H", &full]).map_or(true, |out| text(&out).lines().count() <= 1)
}

/// Reads one branch. `None`: neither merged, nor its changes in main, nor gone, so not shown,
/// unless `wanted`.
fn read_one(journal: &mut Vec<CommandLog>, repo: &Path, cx: &Context, b: &Local, wanted: bool) -> Result<Option<Audited>, String> {
    // The local main is compared with the remote one only.
    let against: Vec<usize> = (0..cx.bases.len()).filter(|&i| cx.local_base.as_deref() != Some(b.name.as_str()) || cx.bases[i].full.starts_with("refs/remotes/")).collect();
    let merged = against.iter().any(|&i| cx.merged[i].contains(&b.name));
    let content = !merged && cx.merge_tree && against.iter().any(|&i| changes_in(journal, repo, &cx.bases[i], &b.sha));
    if !(merged || content || b.gone || wanted) {
        return Ok(None);
    }
    let (lost, last_lost) = if merged || content { (0, None) } else { lost(journal, repo, &b.name, &b.sha, cx.head)? };
    let remote_branch = match (&b.upstream, b.gone) {
        (Some(upstream), false) => Some(upstream.clone()),
        (None, _) => cx.remote.as_ref().map(|r| format!("{r}/{}", b.name)).filter(|r| cx.remote_refs.contains(r)),
        (Some(_), true) => None,
    };
    Ok(Some(Audited {
        name: b.name.clone(),
        sha: b.sha.clone(),
        upstream: b.upstream.clone(),
        gone: b.gone,
        remote_branch,
        merged,
        content,
        fresh: against.iter().any(|&i| cx.bases[i].sha == b.sha) && never_moved(journal, repo, &b.name),
        lost,
        last_lost,
        worktree: cx.worktrees.get(&b.name).cloned(),
    }))
}

/// Reads the local branches against main: all those that could go, the current branch and main
/// aside; or the branch `only`, whatever it holds.
pub fn audit(journal: &mut Vec<CommandLog>, repo: &Path, only: Option<&str>) -> Result<Audit, String> {
    if let Some(name) = only {
        check_name(name)?;
    }
    let (locals, remote_refs) = read_refs(journal, repo)?;
    let remotes = text(&step(journal, repo, &["remote"])?);
    let remote = remotes.lines().find(|r| *r == "origin").or_else(|| remotes.lines().next()).map(str::to_string);
    let bases = bases(repo, remote.as_deref());
    if bases.is_empty() {
        return Err("No main branch to compare with: there is no main nor master, and the remote names no default branch.".into());
    }
    let merged = bases.iter().map(|b| merged_into(journal, repo, b)).collect::<Result<Vec<_>, _>>()?;
    let local_base = bases.iter().find(|b| b.full.starts_with("refs/heads/")).map(|b| b.name.clone());
    let cx = Context {
        local_base,
        merged,
        merge_tree: has_merge_tree(repo),
        remote,
        remote_refs,
        worktrees: worktrees(journal, repo),
        head: quiet(repo, &["rev-parse", "--verify", "-q", "HEAD"]).is_some(),
        bases,
    };
    let candidates: Vec<&Local> = locals
        .iter()
        .filter(|b| match only {
            Some(name) => b.name == name,
            None => !b.current && cx.local_base.as_deref() != Some(b.name.as_str()),
        })
        .collect();
    if let Some(name) = only
        && candidates.is_empty()
    {
        return Err(format!("There is no branch {name} any more."));
    }
    // Each branch costs a merge and a walk of the history: the branches are read side by side.
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8);
    let size = candidates.len().div_ceil(workers).max(1);
    let parts: Vec<Part> = std::thread::scope(|scope| {
        let cx = &cx;
        let handles: Vec<_> = candidates
            .chunks(size)
            .map(|part| {
                scope.spawn(move || {
                    let mut journal = Vec::new();
                    let read = part.iter().filter_map(|b| read_one(&mut journal, repo, cx, b, only.is_some()).transpose()).collect();
                    (journal, read)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| (Vec::new(), Err("Reading the branches stopped.".into())))).collect()
    });
    let mut branches = Vec::new();
    for (commands, read) in parts {
        journal.extend(commands);
        branches.extend(read?);
    }
    let name_of = |full: &str| cx.bases.iter().find(|b| b.full.starts_with(full)).map(|b| b.name.clone());
    Ok(Audit { base: name_of("refs/heads/"), remote_base: name_of("refs/remotes/"), branches })
}

/// A branch the deletion left in place, and why.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    pub name: String,
    pub why: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cleaned {
    pub deleted: Vec<DeletedBranch>,
    pub kept: Vec<Kept>,
}

/// Deletes the branches, each one only if it is still at the commit the dialog read: one that has
/// moved since is kept.
pub fn delete(journal: &mut Vec<CommandLog>, repo: &Path, branches: &[DeletedBranch]) -> Result<Cleaned, String> {
    for branch in branches {
        check_name(&branch.name)?;
    }
    let current = current_branch(repo);
    let mut cleaned = Cleaned { deleted: Vec::new(), kept: Vec::new() };
    for branch in branches {
        let name = branch.name.as_str();
        let why = if branch_sha(repo, name).as_deref() != Some(branch.sha.as_str()) {
            Some(format!("{name} has moved since: kept."))
        } else if current.as_deref() == Some(name) {
            Some(format!("{name} is the current branch: kept."))
        } else {
            // Ramure has checked what `-d` cannot see after a squash merge: `-D` deletes it.
            step(journal, repo, &["branch", "-D", name]).err().map(|e| format!("{name}: {e}"))
        };
        match why {
            Some(why) => cleaned.kept.push(Kept { name: name.to_string(), why }),
            None => cleaned.deleted.push(branch.clone()),
        }
    }
    Ok(cleaned)
}

#[tauri::command]
pub async fn git_branches_audit(repo: String, only: Option<String>) -> Reply<Audit> {
    blocking(move |j| audit(j, Path::new(&repo), only.as_deref())).await
}

#[tauri::command]
pub async fn git_branches_delete(repo: String, branches: Vec<DeletedBranch>) -> Reply<Cleaned> {
    blocking(move |j| delete(j, Path::new(&repo), &branches)).await
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::frozen;
    use crate::git::work::tests::Scratch;

    fn commit(repo: &Scratch, file: &str, content: &str, message: &str) {
        repo.write(file, content);
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", message]);
    }

    /// A remote and a clone whose branches are in every state a clean-up meets.
    pub fn shop(label: &str) -> (Scratch, Scratch) {
        let origin = Scratch::new(&format!("{label}-origin"));
        origin.git(&["config", "receive.denyCurrentBranch", "ignore"]);
        commit(&origin, "README.md", "# Shop\n", "Initial commit");
        let repo = Scratch::new(label);
        repo.git(&["remote", "add", "origin", origin.0.to_str().unwrap()]);
        repo.git(&["fetch", "-q", "origin"]);
        repo.git(&["reset", "-q", "--hard", "origin/main"]);
        repo.git(&["branch", "-q", "--set-upstream-to=origin/main"]);
        let push = |name: &str| repo.git(&["push", "-q", "-u", "origin", name]);
        let gone = |name: &str| {
            origin.git(&["branch", "-q", "-D", name]);
        };

        // Merged, then its remote branch deleted.
        repo.git(&["switch", "-q", "-c", "feature/login"]);
        commit(&repo, "login.txt", "login\n", "Add the login page");
        push("feature/login");
        repo.git(&["switch", "-q", "main"]);
        repo.git(&["merge", "-q", "--no-ff", "feature/login", "-m", "Merge feature/login"]);
        gone("feature/login");
        // Squash-merged, then its remote branch deleted.
        repo.git(&["switch", "-q", "-c", "feature/search"]);
        commit(&repo, "search.txt", "search\n", "Add the search box");
        commit(&repo, "search.txt", "search\nfilters\n", "Add search filters");
        push("feature/search");
        repo.git(&["switch", "-q", "main"]);
        repo.git(&["merge", "-q", "--squash", "feature/search"]);
        repo.git(&["commit", "-q", "-m", "Add search (#12)"]);
        gone("feature/search");
        // Merged, its remote branch still there.
        repo.git(&["switch", "-q", "-c", "fix/typo"]);
        commit(&repo, "README.md", "# Shop\ntypo fixed\n", "Fix a typo");
        push("fix/typo");
        repo.git(&["switch", "-q", "main"]);
        repo.git(&["merge", "-q", "--ff-only", "fix/typo"]);
        repo.git(&["push", "-q", "origin", "main"]);
        // Never pushed, merged.
        repo.git(&["branch", "-q", "old/spike", "HEAD~1"]);
        // Just created at the tip of main.
        repo.git(&["branch", "-q", "new/idea"]);
        // In progress.
        repo.git(&["switch", "-q", "-c", "feature/cart"]);
        commit(&repo, "cart.txt", "cart\n", "Start the cart");
        push("feature/cart");
        // In progress, never pushed.
        repo.git(&["switch", "-q", "-c", "experiment", "main"]);
        commit(&repo, "idea.txt", "idea\n", "Try an idea");
        // Gone, with commits that nothing else holds.
        repo.git(&["switch", "-q", "-c", "feature/export", "main"]);
        commit(&repo, "export.txt", "export\n", "Add the export");
        push("feature/export");
        commit(&repo, "export.txt", "export\ncsv\n", "Export to CSV");
        gone("feature/export");
        // Gone, its commits still on another branch.
        repo.git(&["switch", "-q", "-c", "feature/copy", "feature/cart"]);
        push("feature/copy");
        gone("feature/copy");
        repo.git(&["switch", "-q", "main"]);
        repo.git(&["fetch", "-q", "--prune", "origin"]);
        (origin, repo)
    }

    fn find<'a>(audit: &'a Audit, name: &str) -> Option<&'a Audited> {
        audit.branches.iter().find(|b| b.name == name)
    }

    #[test]
    fn branches_are_read_against_main_here_and_on_the_remote() {
        let (_origin, repo) = shop("cleanup-audit");
        let wt = Scratch::new("cleanup-audit-wt");
        let elsewhere = wt.0.join("hotfix");
        repo.git(&["worktree", "add", "-q", "-b", "hotfix/x", elsewhere.to_str().unwrap(), "main~1"]);
        let audit = audit(&mut Vec::new(), &repo.0, None).unwrap();
        assert_eq!(audit.base.as_deref(), Some("main"));
        assert_eq!(audit.remote_base.as_deref(), Some("origin/main"));
        let names: Vec<&str> = audit.branches.iter().map(|b| b.name.as_str()).collect();
        // Not listed: main, the current branch, and the branches still in progress.
        assert!(!names.contains(&"main") && !names.contains(&"feature/cart") && !names.contains(&"experiment"), "{names:?}");

        let login = find(&audit, "feature/login").unwrap();
        assert!(login.merged && login.gone && login.remote_branch.is_none());
        assert_eq!(login.upstream.as_deref(), Some("origin/feature/login"));
        let search = find(&audit, "feature/search").unwrap();
        assert!(!search.merged && search.content && search.gone, "{search:?}");
        let typo = find(&audit, "fix/typo").unwrap();
        assert!(typo.merged && !typo.gone && typo.remote_branch.as_deref() == Some("origin/fix/typo"));
        // At the tip of main too, merged by a fast-forward: it moved since it was created.
        assert!(!typo.fresh, "{typo:?}");
        let spike = find(&audit, "old/spike").unwrap();
        assert!(spike.merged && spike.remote_branch.is_none() && spike.upstream.is_none() && !spike.fresh);
        let idea = find(&audit, "new/idea").unwrap();
        assert!(idea.merged && idea.fresh);
        let export = find(&audit, "feature/export").unwrap();
        assert!(!export.merged && !export.content && export.gone);
        assert_eq!((export.lost, export.last_lost.as_deref()), (2, Some("Export to CSV")));
        let copy = find(&audit, "feature/copy").unwrap();
        assert!(!copy.merged && !copy.content && copy.gone && copy.lost == 0);
        let hotfix = find(&audit, "hotfix/x").unwrap();
        let worktree = hotfix.worktree.as_deref().unwrap();
        assert!(worktree.starts_with("../") && worktree.ends_with("/hotfix"), "{worktree}");

        // A single branch is read whatever it holds.
        let one = super::audit(&mut Vec::new(), &repo.0, Some("feature/cart")).unwrap();
        assert_eq!(one.branches.len(), 1);
        let cart = &one.branches[0];
        assert!(!cart.merged && !cart.content && !cart.gone && cart.lost == 0, "{cart:?}");
        let one = super::audit(&mut Vec::new(), &repo.0, Some("experiment")).unwrap();
        let experiment = &one.branches[0];
        assert_eq!((experiment.lost, experiment.last_lost.as_deref()), (1, Some("Try an idea")));
        assert!(super::audit(&mut Vec::new(), &repo.0, Some("nothing")).is_err());
    }

    #[test]
    fn a_local_main_behind_the_remote_hides_nothing() {
        let (origin, repo) = shop("cleanup-behind");
        // The branch is merged on the server only: the local main has not pulled it.
        repo.git(&["switch", "-q", "-c", "feature/pay"]);
        commit(&repo, "pay.txt", "pay\n", "Add the payment");
        repo.git(&["push", "-q", "-u", "origin", "feature/pay"]);
        repo.git(&["switch", "-q", "main"]);
        // The pushes moved main on the remote, not its files: they are brought in line first.
        origin.git(&["reset", "-q", "--hard"]);
        origin.git(&["merge", "-q", "--no-ff", "feature/pay", "-m", "Merge feature/pay"]);
        origin.git(&["branch", "-q", "-D", "feature/pay"]);
        repo.git(&["fetch", "-q", "--prune", "origin"]);
        let audit = audit(&mut Vec::new(), &repo.0, None).unwrap();
        let pay = find(&audit, "feature/pay").unwrap();
        assert!(pay.merged && pay.gone, "{pay:?}");
    }

    #[test]
    fn checked_branches_are_deleted_unless_they_moved() {
        let (_origin, repo) = shop("cleanup-delete");
        let audit = audit(&mut Vec::new(), &repo.0, None).unwrap();
        let pick = |name: &str| {
            let b = find(&audit, name).unwrap();
            DeletedBranch { name: b.name.clone(), sha: b.sha.clone(), upstream: b.upstream.clone() }
        };
        let doomed = vec![pick("feature/login"), pick("feature/search"), pick("old/spike")];
        // old/spike moves after the dialog read it.
        repo.git(&["branch", "-q", "-f", "old/spike", "main"]);
        let mut journal = Vec::new();
        let cleaned = delete(&mut journal, &repo.0, &doomed).unwrap();
        let deleted: Vec<&str> = cleaned.deleted.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(deleted, ["feature/login", "feature/search"]);
        assert_eq!(cleaned.kept.len(), 1);
        assert_eq!(cleaned.kept[0].why, "old/spike has moved since: kept.");
        assert_eq!(journal.iter().filter(|c| c.command.starts_with("git branch -D")).count(), 2);
        assert!(branch_sha(&repo.0, "feature/login").is_none() && branch_sha(&repo.0, "old/spike").is_some());
    }

    #[test]
    fn paths_are_shown_from_the_repository() {
        assert_eq!(relative(Path::new("/home/a/shop"), Path::new("/home/a/shop-hotfix")), "../shop-hotfix");
        assert_eq!(relative(Path::new("/home/a/shop"), Path::new("/home/a/shop/.wt/x")), ".wt/x");
        assert_eq!(relative(Path::new("/home/a/shop"), Path::new("/tmp/x")), "/tmp/x");
    }

    #[test]
    fn the_json_is_frozen() {
        let some = |text: &str| Some(text.to_string());
        let read = Audited {
            name: "feature/login".into(),
            sha: "1de100d".into(),
            upstream: some("origin/feature/login"),
            gone: true,
            remote_branch: some("origin/feature/login"),
            merged: true,
            content: true,
            fresh: true,
            lost: 2,
            last_lost: some("Export to CSV"),
            worktree: some("../hotfix"),
        };
        let bare = Audited { upstream: None, remote_branch: None, last_lost: None, worktree: None, ..read.clone() };
        frozen::sent("git", "Audit", &[
            Audit { base: some("main"), remote_base: some("origin/main"), branches: vec![read.clone()] },
            Audit { base: None, remote_base: None, branches: vec![] },
        ]);
        frozen::sent("git", "Audited", &[read, bare]);
        let kept = || Kept { name: "topic".into(), why: "topic has moved since: kept.".into() };
        frozen::sent("git", "Kept", &[kept()]);
        let deleted = vec![DeletedBranch { name: "old/spike".into(), sha: "1de100d".into(), upstream: None }];
        frozen::sent("git", "Cleaned", &[Cleaned { deleted, kept: vec![kept()] }]);
    }
}
