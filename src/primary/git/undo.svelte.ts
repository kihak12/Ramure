// The history of undo and redo of a repository tab (guidelines, 9.28). Each entry holds the step
// the core runs back or forth (`src-tauri/src/domain/git/model/undo.rs`), how the action is named,
// and what an undo and a redo give back, said in their notification.

import type { Mark, Step, Target } from '../../domain/git/model/types';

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
