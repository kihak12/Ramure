// The history as it is loaded, and what follows from it: which commits are on the branch, whether
// it still shows the repository, and which commit can be given a new message.
import type { CommitRow, Status } from './types';

/** The commits that can be reached from `sha`, itself included, among those loaded. */
export function reachable(sha: string, commits: ReadonlyMap<string, CommitRow>): Set<string> {
  const reached = new Set<string>();
  const pending = [sha];
  while (pending.length) {
    const next = pending.pop()!;
    if (reached.has(next)) continue;
    reached.add(next);
    pending.push(...(commits.get(next)?.parents ?? []));
  }
  return reached;
}

export const bySha = (commits: CommitRow[]) => new Map(commits.map((c) => [c.sha, c]));

/** Where the selected commit is once the history is loaded again; -1 when it is gone. */
export function placeAgain(selected: CommitRow | null, commits: CommitRow[]): number {
  if (!selected) return -1;
  if (selected.wip) return commits[0]?.wip ? 0 : -1;
  return commits.findIndex((c) => c.sha === selected.sha);
}

/** Whether the history shown no longer matches the repository: it was changed outside Ramure.
 *  `head`: the current commit when the history was loaded. */
export function outdated(status: Status, head: string | null, commits: CommitRow[]): boolean {
  const dirty = status.staged.length + status.unstaged.length > 0;
  return status.head !== head || dirty !== !!commits[0]?.wip;
}

/** What rewording a commit would do, or why it cannot be done (guidelines, 9.25). */
export interface RewordCheck {
  /** Why it cannot be done; empty when it can. */
  reason: string;
  /** The commit is HEAD: only its message is amended. */
  head: boolean;
  /** The commits after it, replayed with new SHAs. */
  replayed: number;
  /** It is on a remote: a force push will be needed. */
  pushed: boolean;
}

/** What is known of a repository from its history and its status. */
export interface Known {
  commits: CommitRow[];
  status: Status | null;
  branch: string | null;
  /** The commit HEAD is on, when it is loaded. */
  head: CommitRow | null;
  /** The loaded commits that are on the current branch. */
  onBranch: ReadonlySet<string>;
  /** It has a remote branch. */
  hasRemote: boolean;
}

/** What rewording `commit` would do, or why it cannot be done, from what is loaded: said before any
 *  click. The core checks it again. */
export function rewordCheck(commit: CommitRow, known: Known): RewordCheck {
  const { status } = known;
  const out: RewordCheck = { reason: '', head: false, replayed: 0, pushed: known.hasRemote && !commit.localOnly };
  if (commit.wip) return { ...out, reason: 'These changes are not committed yet.' };
  if (status?.operation) return { ...out, reason: `A ${status.operation} is in progress. Continue or abort it before rewording.` };
  if (!known.onBranch.has(commit.sha)) {
    return { ...out, reason: `This commit is not on ${known.branch ?? 'the current branch'}. Switch to a branch that contains it to reword it.` };
  }
  if (commit.sha === known.head?.sha) return { ...out, head: true };
  if (commit.parents.length > 1) return { ...out, reason: 'This commit is a merge: only the last commit can be reworded when it is a merge.' };
  // The commits after it: on the branch, and not reachable from it.
  const loaded = bySha(known.commits);
  const below = reachable(commit.sha, loaded);
  const after = [...known.onBranch].filter((sha) => !below.has(sha)).map((sha) => loaded.get(sha));
  if (after.some((c) => c && c.parents.length > 1)) {
    return { ...out, reason: 'A merge commit lies between this commit and HEAD: rewording would flatten it. Choose a more recent commit.' };
  }
  if (status && !status.branch) return { ...out, reason: 'HEAD is detached: switch to a branch to reword an older commit.' };
  if (status && (status.staged.length || status.unstaged.some((f) => f.kind !== 'untracked'))) {
    return { ...out, reason: 'Uncommitted changes are in the way: stash or commit them first.' };
  }
  return { ...out, replayed: after.length };
}
