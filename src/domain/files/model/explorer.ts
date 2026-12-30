// The Files module, as the use cases know it: its panes, the copies between them, and the files of a
// server opened in other programs. The store of the screen is one: what a use case writes in it is
// shown. An object that a use case adds is read again from its list before it is changed: the store
// follows the changes of what its lists hold, not of what was given to them.
import type { Host } from '../../hosts/model/types';
import type { Pane } from './pane';
import type { Conflict, Transfer } from './transfer';
import type { Taken } from './types';
import type { ChangedThere, Watch } from './watch';

export interface Explorer {
  panes: Pane[];
  transfers: Transfer[];
  /** Files of a server opened in another program, and watched (guidelines, 9.24). */
  watches: Watch[];
  /** The rows of a file of a server being downloaded to be opened: `${paneKey}:${path}`. */
  opening: string[];
  /** The host of a pane, as the book has it now. */
  host(pane: Pane): Host | null;
  /** The user of a host that gives none. */
  readonly defaultUser: string;
  /** Keeps where each pane is, for the next launch. */
  save(): void;
  readonly talk: Talk;
}

/** What the user is asked, or told, in the middle of an action. */
export interface Talk {
  /** Names are already where a copy goes. `null`: the copy is given up. */
  replace(conflict: Conflict): Promise<Taken | null>;
  /** The file of a server changed after it was opened. `null`: nothing is sent, the changes wait. */
  replaceChanged(change: ChangedThere): Promise<'replace' | 'keepBoth' | null>;
  /** A file opened in another program was saved: its changes wait to be sent. */
  saved(watch: Watch): void;
  /** A copy under way does not move any more: said once each time. */
  stalled(transfer: Transfer): void;
}

export const paneOf = (explorer: Pick<Explorer, 'panes'>, key: number) => explorer.panes.find((p) => p.key === key) ?? null;
