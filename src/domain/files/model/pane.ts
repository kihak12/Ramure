// A pane of the Files module: what it shows, where its connection stands, and what can be dropped on
// it (guidelines, 9.24).
import type { Host, Unverified } from '../../hosts/model/types';
import { paneOf, type Explorer } from './explorer.ts';
import type { Entry, Listing, Place } from './types';
import { joinPath } from './types.ts';

/** Two panes at least, the module being made to copy from one to another, and four at the most
 *  (guidelines, 9.24). */
export const MIN_PANES = 2;
export const MAX_PANES = 4;

/** What a pane shows: this machine, or a host of the book. */
export type Location = { kind: 'local' } | { kind: 'host'; hostId: string };

/** Where the connection of a host pane stands; a pane of this machine is always `ready`. */
export type Phase =
  | { step: 'idle' }
  | { step: 'connecting' }
  | { step: 'hostKey'; fingerprint: string; algorithm: string }
  | { step: 'hostKeyChanged'; fingerprint: string; line: number }
  /** An FTPS certificate this machine could not verify; `changed`: it replaces one trusted for good. */
  | { step: 'certificate'; cert: Unverified; changed: boolean }
  | { step: 'passphrase'; path: string; error: string }
  | { step: 'password'; error: string }
  | { step: 'failed'; message: string }
  | { step: 'lost' }
  | { step: 'ready' };

/** What the next connection carries: an accepted fingerprint, of a key or of a certificate, a
 *  typed secret. */
export interface Attempt {
  accept?: string;
  remember?: boolean;
  password?: string;
  passphrase?: string;
  keyPath?: string;
  keep?: boolean;
}

export type SortBy = 'name' | 'modified' | 'size';

export interface Pane {
  key: number;
  /** Null: the pane chooses its location. */
  location: Location | null;
  phase: Phase;
  /** The SFTP connection of a host pane, while it is open. */
  remoteId: number | null;
  /** The folder shown, or asked for; empty before the first one. */
  path: string;
  entries: Entry[];
  loading: boolean;
  /** Why the folder could not be listed. */
  error: string;
  hidden: boolean;
  sort: { by: SortBy; desc: boolean };
  /** Names of the selected rows. */
  selected: string[];
  /** The row of the keyboard, and the start of a selection with Shift. */
  current: string | null;
  anchor: string | null;
  attempt: Attempt;
  /** Counts the listings asked for: an answer that comes after a newer one is dropped. */
  seq: number;
}

/** What is kept of a pane between two launches: no connection, no listing. */
export interface Saved {
  location: Location | null;
  path: string;
  hidden: boolean;
  sort: Pane['sort'];
}

export function blank(key: number, { location, path, hidden, sort }: Partial<Saved> = {}): Pane {
  return {
    key,
    location: location ?? null,
    phase: location?.kind === 'local' ? { step: 'ready' } : { step: 'idle' },
    remoteId: null,
    path: path ?? '',
    entries: [],
    loading: false,
    error: '',
    hidden: !!hidden,
    sort: sort ?? { by: 'name', desc: false },
    selected: [],
    current: null,
    anchor: null,
    attempt: {},
    seq: 0,
  };
}

/** The panes as they were left, or "This machine" and an empty pane the first time. */
export function restored(kept: unknown, nextKey: () => number): Pane[] {
  const saved: Partial<Saved>[] = Array.isArray(kept) && kept.length ? kept.slice(0, MAX_PANES) : [{ location: { kind: 'local' } }];
  const panes = saved.map((pane) => blank(nextKey(), pane));
  if (panes.length < MIN_PANES) panes.push(blank(nextKey()));
  return panes;
}

/** Kept for the next launch: where each pane is, never a connection. */
export const saved = (panes: Pane[]): Saved[] => panes.map((p) => ({ location: p.location, path: p.path, hidden: p.hidden, sort: p.sort }));

/** The pane shows `location`, in place of what it showed: nothing of it is listed yet. */
export function goTo(pane: Pane, location: Location, path: string) {
  pane.location = location;
  pane.phase = location.kind === 'local' ? { step: 'ready' } : { step: 'idle' };
  pane.path = path;
  pane.entries = [];
  pane.error = '';
  pane.selected = [];
  pane.current = null;
  pane.attempt = {};
  pane.seq++;
}

/** The pane shows no place any more: it chooses one again. */
export function leave(pane: Pane) {
  Object.assign(pane, { location: null, phase: { step: 'idle' }, entries: [], path: '', error: '', selected: [], attempt: {} });
}

/** The connection of the pane dropped: it says so, and offers to connect again. */
export function lose(pane: Pane) {
  pane.remoteId = null;
  if (pane.phase.step === 'ready') pane.phase = { step: 'lost' };
}

/** The pane shows a folder that was just listed. The rows selected stay while the folder is the same;
 *  `select`: the names to select in their place. */
export function show(pane: Pane, listing: Listing, select?: string[]) {
  const changed = listing.path !== pane.path;
  pane.path = listing.path;
  pane.entries = listing.entries;
  pane.error = '';
  const names = new Set(listing.entries.map((e) => e.name));
  if (select) {
    pane.selected = select.filter((n) => names.has(n));
    pane.current = pane.selected[0] ?? null;
    pane.anchor = pane.current;
  } else if (changed) {
    pane.selected = [];
    pane.current = null;
    pane.anchor = null;
  } else {
    pane.selected = pane.selected.filter((n) => names.has(n));
    if (pane.current && !names.has(pane.current)) pane.current = null;
  }
}

/** The rows as the list shows them: hidden files left out unless asked for, folders first, then
 *  the chosen column. */
export function visible(pane: Pane): Entry[] {
  const rows = pane.hidden ? pane.entries : pane.entries.filter((e) => !e.hidden);
  const by = pane.sort.by;
  const sign = pane.sort.desc ? -1 : 1;
  const names = new Intl.Collator('en-US', { numeric: true, sensitivity: 'base' });
  return [...rows].sort((a, b) => {
    if (a.dir !== b.dir) return a.dir ? -1 : 1;
    const order = by === 'size' ? a.size - b.size : by === 'modified' ? (a.modified ?? 0) - (b.modified ?? 0) : 0;
    return (order || names.compare(a.name, b.name)) * sign;
  });
}

/** The name of a pane: "This machine", the name of its host, or "Empty pane". `host`: that of the
 *  book, when it is still there. */
export function labelOf(pane: Pane, host: Host | null): string {
  if (!pane.location) return 'Empty pane';
  if (pane.location.kind === 'local') return 'This machine';
  return host?.alias || 'Host';
}

/** Where commands of the pane act; null while a host pane is not connected. */
export function placeOf(pane: Pane): Place | null {
  if (pane.location?.kind === 'local') return { kind: 'local' };
  if (pane.location?.kind === 'host' && pane.remoteId !== null && pane.phase.step === 'ready') return { kind: 'remote', id: pane.remoteId };
  return null;
}

/** Whether two panes are on one place: this machine twice, or the same host. A drop between them
 *  moves. */
export function sameLocation(a: Location | null, b: Location | null): boolean {
  if (!a || !b) return false;
  if (a.kind === 'local' || b.kind === 'local') return a.kind === b.kind;
  return a.hostId === b.hostId;
}

/** The pane next to `pane`: on its right, or on its left for the last one (guidelines, 9.24). */
export function neighbor(panes: Pane[], pane: Pane): Pane | null {
  const at = panes.findIndex((p) => p.key === pane.key);
  if (at < 0 || panes.length < 2) return null;
  return panes[at + 1] ?? panes[at - 1];
}

// --- What is dragged

/** The pane of what comes from the system, which has none: files dropped from the file manager,
 *  a copy of a file of a server whose changes are sent (guidelines, 9.24). */
export const SYSTEM = -1;

/** What is being dragged: rows of a pane, or files of the system (`paneKey` SYSTEM), whose names
 *  are known during the drag on Linux only. `count`: how many, when the names are not known. */
export interface Dragged {
  paneKey: number;
  names: string[];
  count?: number;
}

/** Why a drop of `dragged` into `dest` of `target` cannot be made; empty when it can. */
export function refusal(explorer: Pick<Explorer, 'panes'>, dragged: Dragged, target: Pane, dest: string): string {
  // From the system: to a server only, the file manager copies between two folders of this machine.
  if (dragged.paneKey === SYSTEM) {
    if (target.location?.kind === 'local') return 'Drop on a server pane to upload.';
    return placeOf(target) ? '' : 'Not connected.';
  }
  const source = paneOf(explorer, dragged.paneKey);
  if (!source || !placeOf(source)) return 'Not connected.';
  if (!placeOf(target)) return 'Not connected.';
  if (sameLocation(source.location, target.location)) {
    if (dest === source.path) return 'Already in this folder.';
    for (const name of dragged.names) {
      const path = joinPath(source.path, name);
      if (dest === path || dest.startsWith(`${path}/`) || dest.startsWith(`${path}\\`)) return 'A folder cannot go into itself.';
    }
  }
  return '';
}

/** Why the rows of a pane cannot be copied into the folder shown by the pane next to it; empty when
 *  they can. It says what to do first: choose a place, or wait for its connection. */
export function whyNotNext(explorer: Pick<Explorer, 'panes'>, dragged: Dragged, target: Pane): string {
  if (!target.location) return 'Choose a place in the pane next to this one first.';
  if (!placeOf(target)) return 'The pane next to this one is not connected yet.';
  return refusal(explorer, dragged, target, target.path);
}

/** Whether a drop moves: on one place, unless a copy is asked for. */
export function moves(explorer: Pick<Explorer, 'panes'>, dragged: Dragged, target: Pane, copy: boolean): boolean {
  const source = paneOf(explorer, dragged.paneKey);
  return !!source && sameLocation(source.location, target.location) && !copy;
}
