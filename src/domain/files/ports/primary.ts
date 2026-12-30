// What can be asked of the Files module: its panes, the copies between them, and the files of a server
// opened in other programs (guidelines, 9.24). A call that fails rejects with an `Error`, whose
// message is for the user.
import type { Explorer } from '../model/explorer';
import type { OpenWith } from '../model/opening';
import type { Attempt, Pane } from '../model/pane';
import type { Transfer } from '../model/transfer';
import type { Entry, SftpOpened } from '../model/types';
import type { Watch } from '../model/watch';

export interface ConnectToHost {
  /** From now on, a pane whose connection is lost says so. */
  follow(explorer: Explorer): void;
  /** Connects a pane to its host, and lists its folder there. `null` when it did not: the phase of the
   *  pane tells why, or what it needs. */
  connect(explorer: Explorer, pane: Pane, next?: Attempt): Promise<Connected | null>;
  disconnect(pane: Pane): void;
}

export interface Connected {
  opened: SftpOpened;
  /** Why the default folder of the host could not be opened: the pane shows the home folder. */
  folderRefused: string | null;
}

export interface BrowseFiles {
  /** Lists the folder `path` in the pane; its home folder when `path` is empty. */
  list(explorer: Explorer, pane: Pane, path: string, how?: Listing): Promise<string | null>;
}

export interface Listing {
  /** The names to select once listed. */
  select?: string[];
  /** Where to go when `path` cannot be opened: it was kept from the last launch, and may be gone. */
  fallback?: string;
  /** A folder that cannot be opened leaves the pane as it was, and the reason is returned: the path
   *  was typed. */
  keep?: boolean;
}

export interface TransferFiles {
  /** Copies between two panes, once the user said what to do with the names already there. Rejects
   *  when the copy could not start; how one that started ends is in its row. */
  copy(explorer: Explorer, source: Pane, target: Pane, names: string[], dest: string): Promise<void>;
  /** Copies files of this machine, dropped from the system. Answers with the name that two of them
   *  have, if any: nothing is copied then, both would go to one place. */
  upload(explorer: Explorer, target: Pane, sources: string[], dest: string): Promise<string | null>;
  /** The same copy, from the panes as they are now. */
  retry(explorer: Explorer, transfer: Transfer): Promise<void>;
  /** On one place, moves to another folder. Answers with the names left where they were, the folder
   *  having them already. */
  move(explorer: Explorer, source: Pane, names: string[], dest: string): Promise<string[]>;
}

export interface OpenFiles {
  /** Opens a file: from a server, a copy of it, watched from then on. `program`: the one chosen, else
   *  that of the exceptions `rules`; `editor`: for a file that is text. */
  open(explorer: Explorer, pane: Pane, entry: Entry, how: { program?: string; rules: readonly OpenWith[]; editor: string | null }): Promise<void>;
  /** Sends the changes of a file to its server, or sends them again. False when the user gave it up at
   *  the question: they still wait. */
  send(explorer: Explorer, transfer: Transfer): Promise<boolean>;
  /** Stops a send that has not started copying: its changes wait again. False when it is not one. */
  interrupt(transfer: Transfer): boolean;
  /** Watches these files no longer. The copies whose changes were not sent stay. */
  stop(explorer: Explorer, watches: Watch[]): void;
  /** On quitting: deletes the copies with nothing to send. */
  clean(explorer: Explorer): Promise<void>;
}
