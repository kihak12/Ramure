// The history of undo and redo of a repository tab (guidelines, 9.28). Each entry holds the step
// the core runs back or forth (`src-tauri/src/domain/git/model/undo.rs`), how the action is named,
// and what an undo and a redo give back, said in their notification.
import type { DeletedBranch, FileChange, FileSnap, Mark, RefOp, ResetMode, Step, Target } from './types';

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

/** The last actions, the most recent at the end: those that can be undone, and those undone, that
 *  can be done again. */
export interface UndoHistory {
  done: Entry[];
  undone: Entry[];
}

/** The history holds the last 50 actions. */
const MAX = 50;

/** A new action: the side of what can be redone is emptied, as in an editor. Nothing to add when the
 *  action changed nothing. */
export function add(history: UndoHistory, entry: Entry | null) {
  if (!entry) return;
  history.done = [...history.done, entry].slice(-MAX);
  history.undone = [];
}

/** The last action, undone: it can be redone. */
export function backward(history: UndoHistory, entry: Entry) {
  history.done = history.done.filter((e) => e !== entry);
  history.undone = [...history.undone, entry];
}

/** The last action undone, redone. */
export function forward(history: UndoHistory, entry: Entry) {
  history.undone = history.undone.filter((e) => e !== entry);
  history.done = [...history.done, entry];
}

/** What came before no longer applies. */
export function clear(history: UndoHistory) {
  history.done = [];
  history.undone = [];
}

/** Whether `entry` is still the action that the next undo, or the next redo, runs. */
export const isNext = (history: UndoHistory, entry: Entry, redo: boolean) => (redo ? history.undone : history.done).at(-1) === entry;

const short = (sha: string) => sha.slice(0, 7);
const targetName = (target: Target) => target.branch ?? short(target.sha);
const target = (mark: Mark): Target | null => (mark.head ? { branch: mark.branch, sha: mark.head } : null);

/** The first line of a message, cut at 50 characters (guidelines, 9.28). */
export function subject(message: string) {
  const line = message.trim().split('\n')[0] ?? '';
  return line.length > 50 ? `${line.slice(0, 49)}…` : line;
}

// --- What an action adds, from the state of the repository before and after it. `null`: nothing
// that an undo could take back.

/** A commit, an amend or a reword: the branch moved, nothing else did. */
export function moved(kind: 'commit' | 'amend' | 'reword', message: string, before: Mark, after: Mark): Entry | null {
  if (!before.head || !after.head || !before.branch || before.branch !== after.branch || before.head === after.head) return null;
  const branch = before.branch;
  const what = subject(message);
  const at = short(before.head);
  const texts = {
    commit: { label: `commit “${what}”`, undone: `${branch} is back at ${at}. Its changes are staged, and its message is in the commit box.` },
    amend: { label: `amend “${what}”`, undone: `${branch} is back at ${at}, the commit as it was before the amend.` },
    reword: { label: `reword “${what}”`, undone: `${branch} is back at ${at}, with the message it had.` },
  }[kind];
  return {
    ...texts,
    step: { kind: 'move', branch, before: before.head, after: after.head },
    redone: `${branch} is at ${short(after.head)} again.`,
    // The commit box holds something typed: it keeps it, and the notification says so.
    undoneKept: kind === 'commit' ? `${branch} is back at ${at}. Its changes are staged; the commit box keeps what you typed.` : undefined,
    message: kind === 'commit' ? message : undefined,
    revert: kind === 'commit' ? after.head : undefined,
  };
}

/** The actions on the references that an undo takes back. */
export const undoable = (op: RefOp) => ['switch', 'switch-remote', 'detach', 'branch-create', 'branch-rename', 'branch-delete'].includes(op.op);

/** `hadLocal`: the local branch of a remote one was there before a switch to it. */
export function refChanged(op: RefOp, before: Mark, after: Mark, hadLocal: boolean): Entry | null {
  const from = target(before);
  const to = target(after);
  if (op.op === 'branch-create' && after.named) {
    return {
      label: `create branch ${op.name}`,
      step: { kind: 'branch-create', name: op.name, sha: after.named, from: op.switch ? from : null },
      undone: op.switch && from ? `${op.name} is deleted, and you are back on ${targetName(from)}.` : `${op.name} is deleted.`,
      redone: `${op.name} is created again at ${short(after.named)}.`,
    };
  }
  if (op.op === 'branch-delete' && before.named) {
    return {
      label: `delete branch ${op.name}`,
      step: { kind: 'branch-delete', name: op.name, sha: before.named, upstream: before.upstream },
      undone: `${op.name} is back at ${short(before.named)}.`,
      redone: `${op.name} is deleted again.`,
    };
  }
  if (op.op === 'branch-rename') {
    return {
      label: `rename branch ${op.name} to ${op.newName}`,
      step: { kind: 'branch-rename', from: op.name, to: op.newName },
      undone: `${op.newName} is ${op.name} again.`,
      redone: `${op.name} is ${op.newName} again.`,
    };
  }
  if ((op.op === 'switch' || op.op === 'switch-remote' || op.op === 'detach') && from && to) {
    const label = `switch to ${targetName(to)}`;
    // A remote branch with no local one: switching created it.
    if (op.op === 'switch-remote' && !hadLocal && to.branch) {
      return {
        label,
        step: { kind: 'branch-create', name: to.branch, sha: to.sha, from },
        undone: `${to.branch} is deleted, and you are back on ${targetName(from)}.`,
        redone: `${to.branch} is created again, and you are on it.`,
      };
    }
    if (from.branch !== to.branch || from.sha !== to.sha) {
      return { label, step: { kind: 'switch', from, to }, undone: `Back on ${targetName(from)}.`, redone: `On ${targetName(to)} again.` };
    }
  }
  return null;
}

/** A reset: what a mixed one took out of the index, or a hard one out of the files, comes back. */
export function wasReset(mode: ResetMode, before: Mark, after: Mark): Entry | null {
  if (!before.head || !after.head || !before.branch || before.branch !== after.branch) return null;
  const branch = before.branch;
  const label = `reset ${branch} to ${short(after.head)}`;
  const redone = `${branch} is at ${short(after.head)} again.`;
  const at = { branch, before: before.head, after: after.head };
  const undone = `${branch} is back at ${short(before.head)}`;
  if (mode === 'hard') {
    const { snapshot } = before;
    return { label, step: { kind: 'reset-hard', ...at, snapshot }, undone: snapshot ? `${undone}, with your changes.` : `${undone}.`, redone };
  }
  if (mode === 'soft') return { label, step: { kind: 'move', ...at }, undone: `${undone}.`, redone };
  return before.index ? { label, step: { kind: 'reset-mixed', ...at, index: before.index }, undone: `${undone}, with your staged changes.`, redone } : null;
}

/** `snaps`: the copies of `files`, taken before their changes were discarded. */
export function discarded(files: FileChange[], snaps: FileSnap[]): Entry {
  const what = files.length === 1 ? `“${files[0].path}”` : `${files.length.toLocaleString('en-US')} files`;
  return {
    label: `discard changes to ${what}`,
    step: { kind: 'discard', files: snaps },
    undone: `The changes to ${what} are back in your files.`,
    redone: `The changes to ${what} are discarded again.`,
  };
}

/** The branches a clean-up deleted, as one action. */
export function branchesDeleted(deleted: DeletedBranch[]): Entry | null {
  const step: Step = { kind: 'branches-delete', branches: deleted };
  if (deleted.length === 0) return null;
  if (deleted.length === 1) {
    const [one] = deleted;
    return { label: `delete branch ${one.name}`, step, undone: `${one.name} is back at ${short(one.sha)}.`, redone: `${one.name} is deleted again.` };
  }
  const count = `${deleted.length} branches`;
  return {
    label: `delete ${count}`,
    step,
    undone: `The ${count} are back: ${deleted.map((b) => b.name).join(', ')}.`,
    redone: `The ${count} are deleted again.`,
  };
}
