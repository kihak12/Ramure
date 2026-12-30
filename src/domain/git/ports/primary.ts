// What can be asked of the repository of a tab. Each method keeps the commands git ran in the log of
// the tab, success or not, and those that act write in its history what an undo takes back. A call
// that fails rejects with an `Error`, whose message is for the user.
import type { OpenRepository } from '../model/repository';
import type { Cleaned, DeletedBranch, Done, FileChange, HistoryOp, Outcome, PullMode, RefOp, Reworded, Status, SyncAction, TodoItem } from '../model/types';
import type { Entry } from '../model/undo';
import type { Repository } from './secondary';

/** What has no rule beyond the log: reading, or a change that an undo does not take back. */
export interface AskRepository {
  /** Answers with the commands too: the time they took is that of git. `unnamed`: the status bar does
   *  not name them (guidelines, 9.13). */
  ask<T>(tab: OpenRepository, question: (git: Repository) => Promise<Done<T>>, unnamed?: boolean): Promise<Done<T>>;
}

export interface ChangeRepository {
  stage(tab: OpenRepository, files: FileChange[]): Promise<Status>;
  unstage(tab: OpenRepository, files: FileChange[]): Promise<Status>;
  /** Discards the changes of `files`, once they are copied for an undo. `refused`: why they could not
   *  be; nothing was discarded. */
  discard(tab: OpenRepository, files: FileChange[]): Promise<{ status: Status } | { refused: string }>;
  commit(tab: OpenRepository, message: string, amend: boolean): Promise<void>;

  /** A push that the remote rejects is an answer: there is something to do about it. */
  sync(tab: OpenRepository, action: SyncAction, pullMode: PullMode): Promise<Outcome | { rejected: Rejection }>;
  /** Whether the automatic fetch has to run: the last fetch, made in Ramure or not, is older than
   *  `every` minutes, or there was none. 0: never. */
  fetchIsDue(tab: OpenRepository, every: number): Promise<boolean>;
  /** The automatic fetch. True when it brought something: the history has to be read again. A
   *  failure is only written in `lastFetch`. */
  fetchQuietly(tab: OpenRepository): Promise<boolean>;

  /** Answers with what git wrote. */
  changeRefs(tab: OpenRepository, op: RefOp): Promise<string>;
  /** Deletes the branches chosen in a clean-up, as one action (guidelines, 9.30). */
  deleteBranches(tab: OpenRepository, branches: DeletedBranch[]): Promise<Cleaned>;
  changeHistory(tab: OpenRepository, op: HistoryOp): Promise<Outcome>;
  /** Goes on with the operation that a conflict stopped. */
  resume(tab: OpenRepository, action: 'continue' | 'skip' | 'abort'): Promise<Outcome>;
}

/** Why a push was rejected. `diverged`: the branch and its remote counterpart have, after a rebase, an
 *  amend or a reword; a force push can be offered. `unfetched`: the remote has commits that were not
 *  fetched. */
export type Rejection = 'diverged' | 'unfetched';

export interface RewriteHistory {
  /** Gives a commit a new message (guidelines, 9.25). */
  reword(tab: OpenRepository, sha: string, message: string): Promise<Reworded>;
  rebase(tab: OpenRepository, base: string | null, todo: TodoItem[]): Promise<Outcome>;
}

/** Undoing and redoing the last action (guidelines, 9.28). `null`: there is none. */
export interface UndoActions {
  undo(tab: OpenRepository): Promise<Travel | null>;
  redo(tab: OpenRepository): Promise<Travel | null>;
}

export interface Travel {
  entry: Entry;
  /** Nothing was changed, and `said` tells why; otherwise `said` tells what came back. */
  refused: boolean;
  said: string;
  /** The commit to revert instead: it is on the remote, where an undo does not reach. */
  revert: string | null;
}
