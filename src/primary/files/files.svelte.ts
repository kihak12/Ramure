// The Files module: its panes, their connections and their folders (guidelines, 9.24).
//
// What it shows beside them has a store of its own: the card of the transfers, what is dragged and
// dropped, and the files opened in another program.

import { tick } from 'svelte';
import { ports, ramure } from '../app/ports';
import { modules } from '../app/modules.svelte';
import { announcer } from '../ui/announce.svelte';
import { dialogs } from '../ui/dialogs.svelte';
import { focusWithRing } from '../ui/focus';
import { toasts } from '../ui/toasts.svelte';
import { book } from '../hosts/book.svelte';
import { ssh } from '../sessions/ssh.svelte';
import { listenDrops } from './drop';
import { Drops } from './drops.svelte';
import { OpenedFiles } from './openedFiles.svelte';
import { askReplace, askReplaceChanged } from './questions';
import { TransfersCard } from './transfersCard.svelte';
import { emptyHost, hostAddress, isFtp, usualPort, type Host } from '../../domain/hosts/model/types';
import { paneOf, type Explorer, type Talk } from '../../domain/files/model/explorer';
import {
  blank,
  goTo,
  labelOf,
  leave,
  MAX_PANES,
  MIN_PANES,
  placeOf,
  restored,
  sameLocation,
  saved,
  type Attempt,
  type Location,
  type Pane,
} from '../../domain/files/model/pane';
import { runningWith, type Transfer } from '../../domain/files/model/transfer';
import { joinPath, nameOf, parentPath, type Entry, type Place } from '../../domain/files/model/types';
import { unsentOf, unsentSentence, type Watch } from '../../domain/files/model/watch';
import type { Listing } from '../../domain/files/ports/primary';

let lastKey = 0;
const nextKey = () => ++lastKey;

export class Files implements Explorer {
  panes = $state<Pane[]>([]);
  /** What the module shows beside its panes: each part has its store. */
  readonly card = new TransfersCard(this);
  readonly drops = new Drops(this);
  readonly opened = new OpenedFiles(this);
  /** The pane that last had the keyboard or the pointer: its name is in weight 650. */
  focused = $state(0);
  #started = false;

  /** The panes as they were left, or "This machine" and an empty pane the first time. */
  start() {
    if (this.#started) return;
    this.#started = true;
    const panes = restored(ports.storage.read('files'), nextKey);
    this.panes = panes;
    this.focused = panes[0].key;
    for (const pane of this.panes) if (pane.location?.kind === 'local') void this.list(pane, pane.path);
    ramure.connections.follow(this);
    listenDrops((paths) => (this.drops.outside = paths));
  }

  /** Kept for the next launch: where each pane is, never a connection. */
  save() {
    ports.storage.write('files', saved(this.panes));
  }

  // The lists that the use cases read and write, where the screen keeps them.
  get transfers() {
    return this.card.rows;
  }
  set transfers(rows: Transfer[]) {
    this.card.rows = rows;
  }
  get watches() {
    return this.opened.watches;
  }
  set watches(watches: Watch[]) {
    this.opened.watches = watches;
  }
  get opening() {
    return this.opened.opening;
  }
  set opening(rows: string[]) {
    this.opened.opening = rows;
  }

  pane(key: number) {
    return paneOf(this, key);
  }

  get defaultUser() {
    return book.defaultUser;
  }

  host(pane: Pane): Host | null {
    return pane.location?.kind === 'host' ? book.find(pane.location.hostId) : null;
  }

  /** The name of a pane: "This machine", the name of its host, or "Empty pane". */
  label(pane: Pane): string {
    return labelOf(pane, this.host(pane));
  }

  /** The address of the host of a pane (guidelines, 9.21). */
  address(pane: Pane): string {
    const host = this.host(pane);
    return host ? hostAddress(host, book.defaultUser) : '';
  }

  /** Where commands of the pane act; null while a host pane is not connected. */
  place(pane: Pane): Place | null {
    return placeOf(pane);
  }

  /** Two panes on one place: this machine twice, or the same host. A drop between them moves. */
  samePlace(a: Pane, b: Pane): boolean {
    return sameLocation(a.location, b.location);
  }

  // --- Panes ----------------------------------------------------------------------------------

  /** "Add pane": an empty pane to the right of `after`. */
  add(after?: Pane): Pane | null {
    if (this.panes.length >= MAX_PANES) return null;
    const pane = blank(nextKey());
    const at = after ? this.panes.findIndex((p) => p.key === after.key) + 1 : this.panes.length;
    this.panes.splice(at, 0, pane);
    this.focused = pane.key;
    this.save();
    // The pane as the state holds it: changing the object given to `splice` would change nothing
    // that is shown ("Browse files" then left the new pane empty).
    return this.panes[at];
  }

  /** "Close pane": asks first when a transfer uses it. Of two panes, the one closed becomes empty.
   *  False when it was canceled. */
  async close(pane: Pane): Promise<boolean> {
    const using = runningWith(this.card.rows, pane);
    const unsent = unsentOf(this.opened.watches, pane);
    if (using.length || unsent.length) {
      const way = using[0]?.to.paneKey === pane.key ? 'to' : 'from';
      const what = !using.length
        ? ''
        : using.length === 1
          ? `A transfer ${way} ${this.label(pane)} is running. It will be stopped; the files already copied stay.`
          : `${using.length} transfers of ${this.label(pane)} are running. They will be stopped; the files already copied stay.`;
      const confirmed = await dialogs.confirm({
        title: 'Close this pane?',
        // One line per thing that stops or stays (guidelines, 9.10).
        body: [what, unsentSentence(unsent, 'Closing the pane stops watching')].filter(Boolean).join('\n'),
        confirmLabel: 'Close pane',
        danger: true,
      });
      if (!confirmed) return false;
      for (const t of using) this.card.cancel(t);
    }
    this.opened.forget(pane);
    ramure.connections.disconnect(pane);
    // Of two panes, the one closed becomes empty and offers the locations again (9.24).
    if (this.panes.length <= MIN_PANES) {
      Object.assign(pane, blank(pane.key));
    } else {
      const at = this.panes.indexOf(pane);
      this.panes.splice(at, 1);
      if (this.focused === pane.key) this.focused = this.panes[Math.min(at, this.panes.length - 1)].key;
    }
    this.save();
    return true;
  }

  /** Opens `location` in the pane, in place of what it showed. */
  async choose(pane: Pane, location: Location, path = '') {
    // Another place: the files it opened elsewhere are no longer watched, asked first while a
    // change waits (guidelines, 9.24).
    if (!sameLocation(pane.location, location)) {
      if (!(await this.opened.mayLeave(pane))) return;
      this.opened.forget(pane);
    }
    ramure.connections.disconnect(pane);
    goTo(pane, location, path);
    this.focused = pane.key;
    this.save();
    if (location.kind === 'local') void this.list(pane, path);
    else void this.connect(pane);
  }

  /** "Cancel" in a panel of the connection: the pane chooses a location again. */
  async unchoose(pane: Pane) {
    if (!(await this.opened.mayLeave(pane))) return;
    this.opened.forget(pane);
    ramure.connections.disconnect(pane);
    leave(pane);
    this.save();
  }

  /** "Browse files" on a host of the book: the pane that already shows it takes the focus; else
   *  in an empty pane if there is one, else in a new pane, else in place of the last one
   *  (guidelines, 9.24). */
  browse(host: Host) {
    this.start();
    const shown = this.panes.find((p) => p.location?.kind === 'host' && p.location.hostId === host.id);
    if (shown) {
      // Its connection, if it was lost or never opened, is a click away in the pane.
      void this.focus(shown);
      return;
    }
    const pane = this.panes.find((p) => !p.location) ?? this.add(this.panes.at(-1)) ?? this.panes.at(-1);
    if (pane) this.choose(pane, { kind: 'host', hostId: host.id });
  }

  /** "Add host…", from an empty pane or the menu of the locations: the form of a new host, FTP
   *  chosen; "Save and connect" opens it in this pane (guidelines, 9.24). */
  addHost(pane: Pane) {
    const draft: Host = { ...emptyHost(), protocol: 'ftp', auth: 'password', port: usualPort('ftp', 'explicit') };
    book.add(draft, (added) => void this.choose(pane, { kind: 'host', hostId: added.id }));
  }

  /** "Open terminal here": a terminal on the machine of the pane, in the SSH module, in the folder
   *  whose menu asked for it, else in the folder the pane shows (guidelines, 9.24). */
  terminalHere(pane: Pane, entry?: Entry) {
    const path = entry?.dir ? joinPath(pane.path, entry.name) : pane.path;
    if (pane.location?.kind === 'local') {
      ssh.openLocal(path);
    } else {
      const host = this.host(pane);
      // FTP has no terminal: the menus say so (guidelines, 9.24).
      if (!host || isFtp(host)) return;
      ssh.open(host, path);
    }
    modules.show('ssh');
  }

  // --- Connection -----------------------------------------------------------------------------

  async connect(pane: Pane, next: Attempt = {}) {
    const host = this.host(pane);
    const connected = await ramure.connections.connect(this, pane, next);
    if (!host || !connected) return;
    const { opened, folderRefused } = connected;
    if (opened.learnFailed) toasts.warn(isFtp(host) ? 'The certificate could not be remembered' : 'The fingerprint could not be remembered', opened.learnFailed);
    if (opened.keepFailed) toasts.warn('The secret could not be kept', `The system keyring refused it: ${opened.keepFailed}`);
    if (folderRefused !== null) toasts.warn(`${host.alias} opened in its home folder`, `${folderRefused} Change the default folder in the form of the host.`);
  }

  // --- Folders --------------------------------------------------------------------------------

  /** Lists the folder `path` in the pane; its home folder when `path` is empty. Answers with why it
   *  could not, for a path that was typed (`keep`): the pane stays as it was. */
  list(pane: Pane, path: string, how?: Listing): Promise<string | null> {
    return ramure.folders.list(this, pane, path, how);
  }

  refresh(pane: Pane, select?: string[]) {
    return this.list(pane, pane.path, { select });
  }

  up(pane: Pane) {
    const parent = parentPath(pane.path);
    if (parent !== null) void this.list(pane, parent, { select: [nameOf(pane.path)] });
  }

  open(pane: Pane, entry: Entry) {
    if (entry.dir) void this.list(pane, joinPath(pane.path, entry.name));
  }

  // --- What the user is asked, or told, on the way ----------------------------------------------

  readonly talk: Talk = {
    replace: askReplace,
    replaceChanged: askReplaceChanged,
    saved: (w) => this.opened.ask(w),
    stalled: (t) => announcer.say(`${t.title} stalled`),
  };

  /**
   * Gives the keyboard to a pane: its list, or, when it has none that can take it (an empty pane, a
   * host not connected, whose list is inert under its panel), the main button of its panel
   * ("Connect"), the filter of an empty pane, or else its first control. `ring`: from the keyboard,
   * the arrival shows its ring (guidelines, 11).
   */
  async focus(pane: Pane, ring = false) {
    this.focused = pane.key;
    await tick();
    const root = document.querySelector<HTMLElement>(`[data-pane="${pane.key}"]`);
    const target =
      root?.querySelector<HTMLElement>('.rows:not([inert])') ??
      root?.querySelector<HTMLElement>('.veil .btn.primary:not(:disabled)') ??
      root?.querySelector<HTMLElement>('input[type="search"]:not(:disabled)') ??
      root?.querySelector<HTMLElement>('button:not(:disabled), input:not(:disabled)');
    if (ring) focusWithRing(target);
    else target?.focus();
  }

  /** Ctrl + Tab, Ctrl + Shift + Tab: the keyboard goes to the next or the previous pane, in turn. */
  cycle(by: 1 | -1) {
    if (this.panes.length < 2) return;
    const at = Math.max(0, this.panes.findIndex((p) => p.key === this.focused));
    void this.focus(this.panes[(at + by + this.panes.length) % this.panes.length], true);
  }
}

export const files = new Files();
