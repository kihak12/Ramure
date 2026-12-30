// Mirror of the structures returned by the `git_log` command (src-tauri/src/domain/git/model/history.rs).

export type RefKind = 'head' | 'local' | 'remote' | 'tag' | 'detached';

export interface RefLabel {
  name: string;
  kind: RefKind;
}

export interface CommitRow {
  sha: string;
  parents: string[];
  author: string;
  /** Author date, in Unix seconds. */
  time: number;
  refs: RefLabel[];
  subject: string;
  lane: number;
  /** Segments to the next row: [start column, end column, lane]. */
  edges: [number, number, number][];
  wip: boolean;
  /** Commit absent from every remote branch: not pushed yet. */
  localOnly: boolean;
}

export interface CommandLog {
  command: string;
  ms: number;
  ok: boolean;
  /** Set by the core: the command only reads, it changes no reference, no index and no working
   *  file. The status bar does not name it, the log lists it (guidelines, 9.13). */
  read: boolean;
  /** Set by the interface when the status bar does not name any command of a call: one that
   *  only reads, or the automatic fetch, which the user did not start (9.13). */
  unnamed?: boolean;
}

export interface LogResult {
  repo: string;
  name: string;
  branch: string | null;
  commits: CommitRow[];
  maxLanes: number;
  truncated: boolean;
  wipFiles: number;
  timings: { gitMs: number; parseMs: number; layoutMs: number };
  commands: CommandLog[];
}

// --- Working directory and index (src-tauri/src/domain/git/model/changes.rs) -------------

export type ChangeKind =
  | 'added'
  | 'modified'
  | 'deleted'
  | 'renamed'
  | 'copied'
  | 'typechange'
  | 'untracked'
  | 'conflict';

export interface FileChange {
  path: string;
  oldPath: string | null;
  kind: ChangeKind;
  /** Lines added and removed, for a file of a commit; absent in the status. */
  lines?: { added: number; removed: number; binary: boolean };
  /** The versions a file in conflict is between, the ancestor and the two sides, as git names them. */
  versions?: string;
}

export type Operation = 'merge' | 'rebase' | 'cherry-pick' | 'revert';

export interface Status {
  head: string | null;
  branch: string | null;
  upstream: string | null;
  ahead: number;
  behind: number;
  staged: FileChange[];
  unstaged: FileChange[];
  /** Operation that stopped, to continue or to abort. */
  operation: Operation | null;
}

export interface Diff {
  text: string;
  truncated: boolean;
}

/** A commit given a new message (src-tauri/src/domain/git/model/rewriting.rs). */
export interface Reworded {
  /** The new SHA of the reworded commit. */
  sha: string;
  /** The commits after it, replayed with new SHAs. */
  replayed: number;
  /** It was on a remote: a force push will be needed. */
  pushed: boolean;
}

export interface CommitDetail {
  message: string;
  files: FileChange[];
}

/** Envelope of the git commands: the data, and the commands run to get it. */
export interface Done<T> {
  data: T;
  commands: CommandLog[];
}

export interface Failed {
  message: string;
  commands: CommandLog[];
}

// --- References and history (src-tauri/src/domain/git/model/) ------------------------------

/** Position of the local branch that bears the name of a remote branch, relative to it. */
export interface Relation {
  /** Name of the local branch; `null` if it does not exist yet. */
  local: string | null;
  /** Commits of the local branch absent from the remote branch. */
  ahead: number;
  /** Commits of the remote branch absent from the local branch. */
  behind: number;
}

export interface Branch {
  name: string;
  sha: string;
  upstream: string | null;
  ahead: number;
  behind: number;
  /** The tracked remote branch no longer exists. */
  gone: boolean;
  current: boolean;
}

/** A local branch read against main, for a clean-up (guidelines, 9.30). */
export interface Audited {
  name: string;
  sha: string;
  /** The remote branch it tracks, even gone. */
  upstream: string | null;
  gone: boolean;
  /** The remote branch that stays when it is deleted. */
  remoteBranch: string | null;
  /** All its commits are in main. */
  merged: boolean;
  /** Its commits are not in main, but its changes are, as after a squash merge. */
  content: boolean;
  /** Its tip is that of main: no commit of its own yet. */
  fresh: boolean;
  /** Its commits that no other branch, remote branch or tag holds, and the subject of the last. */
  lost: number;
  lastLost: string | null;
  /** Another worktree where it is checked out, as seen from this one. */
  worktree: string | null;
}

export interface Audit {
  /** Main here (`main`) and on the remote (`origin/main`), when they exist. */
  base: string | null;
  remoteBase: string | null;
  branches: Audited[];
}

/** A branch to delete, as it was read: what brings it back. */
export interface DeletedBranch {
  name: string;
  sha: string;
  upstream: string | null;
}

/** What a clean-up deleted, and what it kept, with why. */
export interface Cleaned {
  deleted: DeletedBranch[];
  kept: { name: string; why: string }[];
}

export interface NamedRef {
  name: string;
  sha: string;
}

export interface Stash {
  index: number;
  sha: string;
  message: string;
  time: number;
}

export interface Refs {
  branches: Branch[];
  remotes: NamedRef[];
  tags: NamedRef[];
  stashes: Stash[];
  remoteNames: string[];
}

export type RefOp =
  | { op: 'switch'; name: string }
  | { op: 'switch-remote'; name: string }
  | { op: 'detach'; sha: string }
  | { op: 'branch-create'; name: string; start: string; switch: boolean }
  | { op: 'branch-rename'; name: string; newName: string }
  | { op: 'branch-delete'; name: string; force: boolean }
  | { op: 'remote-branch-delete'; name: string }
  | { op: 'tag-create'; name: string; sha: string; message: string }
  | { op: 'tag-delete'; name: string }
  | { op: 'tag-push'; name: string }
  | { op: 'tag-delete-remote'; name: string }
  | { op: 'stash-push'; message: string }
  | { op: 'stash-pop'; index: number }
  | { op: 'stash-apply'; index: number }
  | { op: 'stash-drop'; index: number };

/** What is asked of the remote. */
export type SyncAction = 'fetch' | 'pull' | 'push' | 'push-force';

/** How a pull brings the remote commits into the branch. */
export type PullMode = 'ff-only' | 'rebase' | 'merge';

/** The last fetch of a repository, made by Ramure or not. */
export interface LastFetch {
  /** In milliseconds since the epoch. */
  at: number;
  ok: boolean;
}

export type ResetMode = 'soft' | 'mixed' | 'hard';

export type HistoryOp =
  | { op: 'merge'; target: string }
  | { op: 'rebase'; onto: string }
  | { op: 'cherry-pick'; sha: string; mainline: boolean }
  | { op: 'revert'; sha: string; mainline: boolean }
  | { op: 'reset'; sha: string; mode: ResetMode };

/** Result of an operation that can stop on a conflict. */
export interface Outcome {
  output: string;
  stopped: Operation | null;
}

export interface RebasePlan {
  base: string | null;
  /** From the oldest to the newest. */
  commits: { sha: string; subject: string; message: string }[];
  pushed: boolean;
}

export type TodoAction = 'pick' | 'reword' | 'squash' | 'fixup' | 'drop';

export interface TodoItem {
  action: TodoAction;
  sha: string;
  message?: string;
}

/** Versions of a conflicted file (src-tauri/src/domain/git/model/conflict.rs). */
export interface ConflictFile {
  base: string | null;
  ours: string | null;
  theirs: string | null;
  /** File of the working directory, with the conflict markers. */
  merged: string | null;
  /** A version is not text, or is too large for the editor. */
  binary: boolean;
  /** The versions read here, as the status names them. */
  versions: string;
}

// --- Undo and redo (src-tauri/src/domain/git/model/undo.rs) --------------------------------

/** Where HEAD is: on a branch, or detached on a commit. */
export interface Target {
  branch: string | null;
  sha: string;
}

/** A file as it was before a discard. */
export interface FileSnap {
  path: string;
  blob: string | null;
  exec: boolean;
  tracked: boolean;
}

/** What an undo runs back, and a redo forth. */
export type Step =
  | { kind: 'move'; branch: string; before: string; after: string }
  | { kind: 'reset-mixed'; branch: string; before: string; after: string; index: string }
  | { kind: 'reset-hard'; branch: string; before: string; after: string; snapshot: string | null }
  | { kind: 'switch'; from: Target; to: Target }
  | { kind: 'branch-create'; name: string; sha: string; from: Target | null }
  | { kind: 'branch-delete'; name: string; sha: string; upstream: string | null }
  | { kind: 'branches-delete'; branches: DeletedBranch[] }
  | { kind: 'branch-rename'; from: string; to: string }
  | { kind: 'discard'; files: FileSnap[] };

/** The state of the repository around an action, as the core reads it. */
export interface Mark {
  head: string | null;
  branch: string | null;
  index: string | null;
  snapshot: string | null;
  named: string | null;
  upstream: string | null;
}

/** Why a step was not run: the repository changed, the commit is on the remote, or local
 *  changes would be overwritten. */
export interface Undone {
  refused: { why: 'moved' | 'pushed' | 'changes'; message: string } | null;
}
