// The history of undo and redo of a repository tab (guidelines, 9.28). Each entry holds the step
// the core runs back or forth (`src-tauri/src/domain/git/model/undo.rs`), how the action is named,
// and what an undo and a redo give back, said in their notification.

import type { DeletedBranch } from '../../domain/git/model/types';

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

export interface Entry {
  /** The action, as the tooltip and the notification name it: "commit “Fix the parser”". */
  label: string;
  step: Step;
  /** What an undo gives back, and what a redo does again. */
  undone: string;
  redone: string;
  /** What an undo of a commit says when the commit box held something typed, which it keeps. */
  undoneKept?: string;
  /** The message of a commit, back in the commit box after an undo. */
  message?: string;
  /** The commit a refused undo offers to revert: it is on the remote. */
  revert?: string;
}

/** The history holds the last 50 actions. */
const MAX = 50;

export const short = (sha: string) => sha.slice(0, 7);
export const targetName = (target: Target) => target.branch ?? short(target.sha);
export const target = (mark: Mark): Target | null => (mark.head ? { branch: mark.branch, sha: mark.head } : null);

/** The first line of a message, cut at 50 characters (guidelines, 9.28). */
export function subject(message: string) {
  const line = message.trim().split('\n')[0] ?? '';
  return line.length > 50 ? `${line.slice(0, 49)}…` : line;
}

export class UndoHistory {
  done = $state.raw<Entry[]>([]);
  undone = $state.raw<Entry[]>([]);

  /** A new action: the side of what can be redone is emptied, as in an editor. */
  add(entry: Entry) {
    this.done = [...this.done, entry].slice(-MAX);
    this.undone = [];
  }

  /** The last action, undone: it can be redone. */
  backward(entry: Entry) {
    this.done = this.done.filter((e) => e !== entry);
    this.undone = [...this.undone, entry];
  }

  /** The last action undone, redone. */
  forward(entry: Entry) {
    this.undone = this.undone.filter((e) => e !== entry);
    this.done = [...this.done, entry];
  }

  clear() {
    this.done = [];
    this.undone = [];
  }
}
