// Opens a file in another program. That of a server is opened from a copy of this machine, which is
// watched: once it is saved, its changes can be sent (guidelines, 9.24, "Opening a file").
import type { Clock, Ids } from '../../shared/ports/secondary';
import { paneOf, type Explorer } from '../model/explorer.ts';
import { exceptionFor, type OpenWith } from '../model/opening.ts';
import { labelOf, placeOf, SYSTEM, type Pane } from '../model/pane.ts';
import { dismiss, isRunning, newTransfer, type Transfer } from '../model/transfer.ts';
import { fsMessage, isLost, joinPath, parentPath, type Entry, type Place, type Taken } from '../model/types.ts';
import { changedThere, QUIET, saveEnded, UNREAD, type Watch } from '../model/watch.ts';
import type { OpenFiles } from '../ports/primary';
import type { FilesCore, LocalCopies } from '../ports/secondary';
import { Running } from './running.ts';

export class OpenedFiles implements OpenFiles {
  #files: FilesCore;
  #copies: LocalCopies;
  #clock: Clock;
  #ids: Ids;
  #running: Running;
  /** The folders of copies made in this session, and those whose copy holds a change not sent that
   *  the user was told stays: on quitting, the first go, the second stay (guidelines, 9.24). */
  #made = new Set<string>();
  #kept = new Set<string>();
  /** The sends that read the file on the server again, before they copy: a cancel stops them. */
  #checking = new Set<number>();
  /** Stops reading the copies. */
  #rest: (() => void) | null = null;

  constructor(files: FilesCore, copies: LocalCopies, clock: Clock, ids: Ids) {
    this.#files = files;
    this.#copies = copies;
    this.#clock = clock;
    this.#ids = ids;
    this.#running = new Running(files, clock);
  }

  async open(explorer: Explorer, pane: Pane, entry: Entry, { program, rules, editor }: { program?: string; rules: readonly OpenWith[]; editor: string | null }) {
    const launch = (path: string) => this.#copies.openFile(path, program ?? exceptionFor(entry.name, rules), editor);
    try {
      const path = joinPath(pane.path, entry.name);
      await (pane.location?.kind === 'local' ? launch(path) : this.#openRemote(explorer, pane, entry.name, path, launch));
    } catch (e) {
      throw new Error(isLost(e) ? `The connection to ${labelOf(pane, explorer.host(pane))} was lost. Connect again, then open it again.` : fsMessage(e));
    }
  }

  async #openRemote(explorer: Explorer, pane: Pane, name: string, remote: string, launch: (path: string) => Promise<void>) {
    const place = placeOf(pane);
    if (place?.kind !== 'remote') return;
    const known = explorer.watches.find((w) => w.paneKey === pane.key && w.remote === remote);
    // A copy with changes not sent opens again: it is never downloaded over (guidelines, 9.24).
    if (known?.pending) return launch(known.copy);
    const key = `${pane.key}:${remote}`;
    if (explorer.opening.includes(key)) return;
    explorer.opening.push(key);
    try {
      const folder = known ? (parentPath(known.copy) ?? known.copy) : await this.#copies.newCopyFolder();
      this.#made.add(folder);
      await this.#files.transfer({ id: this.#ids.next(), from: place, to: { kind: 'local' }, sources: [remote], dest: folder, taken: 'replace' });
      const copy = known?.copy ?? joinPath(folder, name);
      const stamp = (await this.#copies.fileStamp(copy)) ?? '';
      const read = { stamp, seen: stamp, asked: stamp, changedAt: 0, remoteStamp: await this.#stampThere(place, remote) };
      if (known) Object.assign(known, read);
      else explorer.watches.push({ id: this.#ids.next(), paneKey: pane.key, label: labelOf(pane, explorer.host(pane)), remote, dir: pane.path, name, copy, pending: false, ...read });
      this.#rest ??= this.#clock.every(QUIET, () => void this.#look(explorer));
      await launch(copy);
    } finally {
      explorer.opening = explorer.opening.filter((k) => k !== key);
    }
  }

  /** The copies are read once a second, while there are some (guidelines, 9.24). */
  async #look(explorer: Explorer) {
    if (!explorer.watches.length) {
      this.#rest?.();
      this.#rest = null;
      return;
    }
    for (const w of explorer.watches) {
      // While its changes are being sent, a copy is not asked about.
      if (explorer.transfers.some((t) => t.watch === w.id && isRunning(t))) continue;
      const stamp = await this.#copies.fileStamp(w.copy).catch(() => null);
      if (saveEnded(w, stamp, this.#clock.now())) this.#saved(explorer, w);
    }
  }

  /** A row "To send" in the card, and one question per file. */
  #saved(explorer: Explorer, w: Watch) {
    w.asked = w.seen;
    if (!w.pending) {
      w.pending = true;
      const pane = paneOf(explorer, w.paneKey);
      const from = { paneKey: SYSTEM, place: { kind: 'local' as const }, label: 'This machine', color: '' };
      const to = { paneKey: w.paneKey, place: (pane && placeOf(pane)) ?? { kind: 'local' as const }, label: w.label, color: (pane && explorer.host(pane)?.color) ?? '' };
      explorer.transfers.push(newTransfer({ id: this.#ids.next(), title: w.name, from, to, sources: [w.copy], dest: w.dir, watch: w.id }, 'waiting'));
    }
    explorer.talk.saved(w);
  }

  async send(explorer: Explorer, t: Transfer) {
    // The notification and the card can both ask: one send at a time.
    if (isRunning(t) || t.state === 'done') return true;
    const w = explorer.watches.find((x) => x.id === t.watch);
    if (!w) {
      dismiss(explorer, t);
      return true;
    }
    const pane = paneOf(explorer, t.to.paneKey);
    const place = pane && placeOf(pane);
    if (!place) {
      t.state = 'failed';
      t.error = `The connection to ${w.label} was lost. Connect again, then retry.`;
      return true;
    }
    // The file on the server is read again, the row saying so: it cannot be sent twice (9.24).
    t.error = '';
    t.state = 'counting';
    this.#checking.add(t.id);
    const now = await this.#stampThere(place, w.remote);
    // Interrupted meanwhile, from the card.
    if (!this.#checking.delete(t.id)) return true;
    let taken: Taken = 'replace';
    const changed = changedThere(w, now);
    if (changed) {
      const answer = await explorer.talk.replaceChanged(changed);
      if (!answer) {
        t.state = 'waiting';
        return false;
      }
      taken = answer;
    }
    const sending = w.seen;
    t.to.place = place;
    const ended = await this.#running.run(explorer, t, taken);
    if (ended === 'done') {
      w.stamp = sending;
      w.asked = sending;
      w.pending = false;
      // What the server holds now is what the next send compares with. After "Keep both", the file
      // there is still not the one opened: the next send asks again.
      if (taken === 'replace') w.remoteStamp = await this.#stampThere(place, w.remote);
    } else if (ended === 'canceled') {
      // A send stopped: the change still waits, to be sent (guidelines, 9.24).
      t.state = 'waiting';
    }
    return true;
  }

  interrupt(t: Transfer) {
    if (!this.#checking.delete(t.id)) return false;
    t.state = 'waiting';
    return true;
  }

  /** The file `path` of a server, as "size:seconds"; null when it is not there, `UNREAD` when it
   *  cannot be read. */
  #stampThere(place: Place, path: string): Promise<string | null> {
    return this.#files.stamp(place, path).catch(() => UNREAD);
  }

  stop(explorer: Explorer, watches: Watch[]) {
    const ids = new Set(watches.map((w) => w.id));
    this.#keep(watches);
    explorer.watches = explorer.watches.filter((w) => !ids.has(w.id));
    explorer.transfers = explorer.transfers.filter((t) => t.watch === undefined || !ids.has(t.watch) || (t.state !== 'waiting' && t.state !== 'failed'));
  }

  async clean(explorer: Explorer) {
    this.#keep(explorer.watches);
    await this.#copies.cleanCopies([...this.#made].filter((folder) => !this.#kept.has(folder))).catch(() => {});
  }

  /** The copies that hold a change not sent stay. */
  #keep(watches: Watch[]) {
    for (const w of watches) {
      const folder = w.pending && parentPath(w.copy);
      if (folder) this.#kept.add(folder);
    }
  }
}
