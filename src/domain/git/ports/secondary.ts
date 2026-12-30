// What the interface needs from git, which the core runs. Every answer comes with the commands run
// to get it, for the command log (guidelines, 9.13). A call that fails rejects with `Failed`, or
// with a sentence where only text is said to come.
import type {
  Audit,
  Cleaned,
  CommitDetail,
  ConflictFile,
  DeletedBranch,
  Diff,
  Done,
  FileChange,
  FileSnap,
  HistoryOp,
  LastFetch,
  LogResult,
  Mark,
  Outcome,
  PullMode,
  RebasePlan,
  RefOp,
  Refs,
  Relation,
  Reworded,
  Status,
  Step,
  SyncAction,
  TodoItem,
  Undone,
} from '../model/types';

export interface GitCore {
  /** The repository at `path`: its root, or a folder inside it for `log`, which says the root. */
  at(path: string): Repository;
  /** Makes a repository of a folder; answers with its root. */
  init(path: string): Promise<Done<string>>;
  /** Clones `url` into `dest`; `onprogress` receives the lines git writes. Answers with the root. */
  clone(url: string, dest: string, onprogress: (line: string) => void): Promise<Done<string>>;
  cancelClone(): Promise<void>;
}

/** A repository, and what can be asked of it. */
export interface Repository {
  // --- Reading

  /** The history, up to `limit` commits; `null` for all of it. Fails with a sentence. */
  log(limit: number | null): Promise<LogResult>;
  status(): Promise<Done<Status>>;
  refs(): Promise<Done<Refs>>;
  /** When it was fetched last, by Ramure or not. Fails with a sentence. */
  lastFetch(): Promise<LastFetch | null>;
  commitDetail(sha: string, parent: string | null): Promise<Done<CommitDetail>>;
  /** The changes of a file not committed, on one side of the index. */
  fileDiff(file: FileChange, staged: boolean): Promise<Done<Diff>>;
  commitDiff(sha: string, parent: string | null, file: FileChange): Promise<Done<Diff>>;
  stashDiff(index: number): Promise<Done<Diff>>;
  headMessage(): Promise<Done<string>>;

  // --- The index and the commit

  stage(paths: string[]): Promise<Done<Status>>;
  unstage(paths: string[]): Promise<Done<Status>>;
  /** Stages, or unstages when they are staged, the lines `lines` of a diff. */
  applyLines(diff: string, lines: number[], staged: boolean): Promise<Done<Status>>;
  discard(tracked: string[], untracked: string[]): Promise<Done<Status>>;
  commit(message: string, amend: boolean): Promise<Done<null>>;

  // --- The conflicts

  conflict(path: string): Promise<Done<ConflictFile>>;
  /** Writes the result of a resolution, and marks the file as resolved. `versions`: those it was made
   *  from; refused when the file has others by now. */
  writeConflict(path: string, content: string, versions: string): Promise<Done<Status>>;
  /** Resolves a conflict by keeping one side. */
  resolve(path: string, side: 'ours' | 'theirs'): Promise<Done<Status>>;

  // --- The remotes, the references and the history

  /** `pullMode`: how a pull brings the remote commits. */
  sync(action: SyncAction, pullMode?: PullMode): Promise<Done<Outcome>>;
  refOp(op: RefOp): Promise<Done<string>>;
  /** Where the local branch of a remote branch stands. */
  remoteRelation(remote: string): Promise<Done<Relation>>;
  /** The files whose changes a switch to `name` would overwrite. */
  switchBlockers(name: string, remote: boolean): Promise<Done<string[]>>;
  history(op: HistoryOp): Promise<Done<Outcome>>;
  /** Continues, skips or aborts the operation that stopped. */
  operate(action: 'continue' | 'skip' | 'abort'): Promise<Done<Outcome>>;
  /** The local branches read against main, or the one named `only`. */
  auditBranches(only: string | null): Promise<Done<Audit>>;
  deleteBranches(branches: DeletedBranch[]): Promise<Done<Cleaned>>;

  // --- Rewriting

  /** The commits from `sha` up to HEAD, to replay. */
  rebasePlan(sha: string): Promise<Done<RebasePlan>>;
  rebaseInteractive(base: string | null, todo: TodoItem[]): Promise<Done<Outcome>>;
  reword(sha: string, message: string): Promise<Done<Reworded>>;

  // --- Undoing (guidelines, 9.28)

  /** The state of the repository around an action. `index`, `snapshot`: the index and the changes are
   *  copied too; `name`: the tip of that branch is read as well. */
  mark(also: { index: boolean; snapshot: boolean; name: string | null }): Promise<Done<Mark>>;
  /** Copies files before a discard. */
  snapshot(tracked: string[], untracked: string[]): Promise<Done<FileSnap[]>>;
  /** Runs a step back, or forth; a refusal is an answer, and changes nothing. */
  undo(step: Step, redo: boolean): Promise<Done<Undone>>;
}
