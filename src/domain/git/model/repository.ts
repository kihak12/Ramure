// The repository of a tab, as the use cases know it. The store of the screen is one: what a use case
// writes in it is shown.
import type { CommandLog, LastFetch, Refs } from './types';
import type { UndoHistory } from './undo';

export interface OpenRepository {
  /** Its root; empty while none is open. */
  readonly folder: string;
  readonly refs: Refs | null;
  /** The commands git ran for this tab, the latest at the end (guidelines, 9.13). */
  journal: CommandLog[];
  /** The last actions, to undo and redo (guidelines, 9.28). */
  readonly steps: UndoHistory;
  /** What is typed in the commit box. */
  message: string;
  /** The last fetch known here, made in Ramure or not. */
  lastFetch: LastFetch | null;
}

/** The commands kept in the log. */
const KEPT = 300;

/** Adds commands to the log. `unnamed`: the status bar does not name them, a read or the automatic
 *  fetch: a second later, they would hide the command the user started that did something
 *  (guidelines, 9.13). */
export function record(tab: Pick<OpenRepository, 'journal'>, commands: CommandLog[], unnamed = false) {
  if (!commands.length) return;
  tab.journal = [...tab.journal, ...(unnamed ? commands.map((c) => ({ ...c, unnamed })) : commands)].slice(-KEPT);
}
