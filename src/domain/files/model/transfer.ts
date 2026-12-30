// A copy between two places, as the card of the transfers shows it, and what is asked before it
// replaces a file (guidelines, 9.24, "Transfers").
import type { Explorer } from './explorer';
import { labelOf, type Pane } from './pane.ts';
import type { Pace } from './speed';
import type { Existing, Place, Progress, Summary } from './types';

/** `waiting`: the changes of a file opened in another program, not sent yet (guidelines, 9.24). */
export type TransferState = 'waiting' | 'counting' | 'copying' | 'done' | 'incomplete' | 'failed' | 'canceled';

/** One side of a copy. `color`: the color of a host, "0" to "7", or "" (guidelines, 9.24). */
export interface Side {
  paneKey: number;
  place: Place;
  label: string;
  color: string;
}

export interface Transfer {
  id: number;
  /** "dist", or "3 items". */
  title: string;
  /** "This machine → staging". */
  route: string;
  /** Between two hosts: the files go through this machine. */
  relayed: boolean;
  state: TransferState;
  progress: Progress;
  summary: Summary | null;
  /** Why it failed. */
  error: string;
  /** What to run again for "Retry". */
  from: Side;
  to: Side;
  sources: string[];
  dest: string;
  /** The file opened in another program whose changes this sends. */
  watch?: number;
  /** Its pace while it copies, written once a second; once copied, `average` (guidelines, 9.24). */
  pace?: Pace;
  /** Once copied: its average speed, in bytes per second, and how long it took, counting left
   *  out. None for a copy of less than a second. */
  average?: { rate: number; ms: number };
}

/** The side of a copy that a pane is. */
export function sideOf(explorer: Pick<Explorer, 'host'>, pane: Pane, place: Place): Side {
  const host = explorer.host(pane);
  return { paneKey: pane.key, place, label: labelOf(pane, host), color: host?.color ?? '' };
}

/** A copy that starts, or the changes of a file that wait. */
export function newTransfer(asked: Pick<Transfer, 'id' | 'title' | 'from' | 'to' | 'sources' | 'dest' | 'watch'>, state: 'counting' | 'waiting'): Transfer {
  return {
    ...asked,
    route: `${asked.from.label} → ${asked.to.label}`,
    relayed: asked.from.place.kind === 'remote' && asked.to.place.kind === 'remote',
    state,
    progress: { counting: state === 'counting', filesTotal: 0, filesDone: 0, bytesTotal: 0, bytesDone: 0, current: '' },
    summary: null,
    error: '',
  };
}

/** Takes its row off the card. */
export function dismiss(explorer: Pick<Explorer, 'transfers'>, t: Transfer) {
  explorer.transfers = explorer.transfers.filter((other) => other.id !== t.id);
}

/** Whether it reads or copies now. */
export const isRunning = (t: Transfer) => t.state === 'counting' || t.state === 'copying';

/** Whether its row stays when the finished ones are cleared: a change that waits is not finished. */
export const isOpen = (t: Transfer) => isRunning(t) || t.state === 'waiting';

/** The transfers under way that use the connection of a pane. */
export const runningWith = (transfers: Transfer[], pane: Pane) =>
  transfers.filter((t) => isRunning(t) && (t.from.paneKey === pane.key || t.to.paneKey === pane.key));

/** The host whose connection a transfer lost: the remote side, or between two hosts the one whose
 *  pane says so. */
export function lostBy(t: Transfer, panes: Pane[]): string {
  const sides = [t.from, t.to].filter((side) => side.place.kind === 'remote');
  if (sides.length === 1) return sides[0].label;
  const lost = sides.find((side) => panes.find((p) => p.key === side.paneKey)?.phase.step !== 'ready');
  return lost?.label ?? 'a host';
}

/** One of the two versions of a name: where it is, and what is known of it. */
export interface Version {
  /** Its folder, and its whole path. */
  folder: string;
  path: string;
  /** The machine it is on. */
  label: string;
  /** Null for a folder, or when it is not known. */
  size: number | null;
  /** Seconds since the epoch. */
  modified: number | null;
}

/** What a copy would replace, for the question asked first (guidelines, 9.10 and 9.24). */
export interface Conflict {
  /** The names already there. `dir`: a folder, on one side at least: it is merged. */
  taken: { name: string; dir: boolean }[];
  /** The other items, copied whatever the answer. */
  others: number;
  /** The folder the copy goes into, and the machine it is on; `onServer`: another than this one. */
  dest: string;
  label: string;
  onServer: boolean;
  /** The free name "Keep both" would give, when it can be promised: a single name, and a folder that
   *  the pane shows. */
  example: string | null;
  /** Of a single name: the one there, then the one copied, `age` telling how the second compares. */
  versions: { there: Version; copied: Version; age: 'newer' | 'older' | 'same date' | null } | null;
}

/** How a copied file compares with the one there; null when a date is missing. */
export function ageOf(copied: Existing['modified'] | undefined, there: Existing['modified']): 'newer' | 'older' | 'same date' | null {
  if (!copied || !there) return null;
  return copied > there ? 'newer' : copied < there ? 'older' : 'same date';
}
