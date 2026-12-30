// The card of the transfers, under the panes: the copies between them, and the changes sent to a server
// (guidelines, 9.24).

import { ports, ramure } from '../app/ports';
import { errorText } from '../ui/errors';
import { toasts } from '../ui/toasts.svelte';
import type { Files } from './files.svelte';
import { dismiss, isOpen, isRunning, type Transfer } from '../../domain/files/model/transfer';

export class TransfersCard {
  rows = $state<Transfer[]>([]);

  #files: Files;

  constructor(files: Files) {
    this.#files = files;
  }

  get running(): number {
    return this.rows.filter(isRunning).length;
  }

  /** Starts a copy, and says why it could not; its row says the rest. */
  async start(copy: () => Promise<unknown>) {
    try {
      await copy();
    } catch (e) {
      toasts.err('The copy could not start', errorText(e));
    }
  }

  cancel(t: Transfer) {
    // A send that reads the file on the server again has not started copying: it waits again, and
    // the keyboard goes to its "Send changes".
    if (ramure.copies.interrupt(t)) void this.#files.opened.backToSend(t);
    else void ports.files.cancelTransfer(t.id);
  }

  /** "Retry": the same copy, from the panes as they are now; what is already there is asked about. */
  retry(t: Transfer) {
    // The changes of a file opened elsewhere are sent again from its copy.
    return t.watch === undefined ? this.start(() => ramure.transfers.retry(this.#files, t)) : this.#files.opened.send(t);
  }

  dismiss(t: Transfer) {
    dismiss(this.#files, t);
  }

  clearFinished() {
    // A change that waits is not finished: its row stays (guidelines, 9.24).
    this.rows = this.rows.filter(isOpen);
  }
}
