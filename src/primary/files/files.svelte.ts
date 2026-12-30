// State of the Files module: the panes, their connections, and the transfers between them
// (guidelines, 9.24).

import { tick } from 'svelte';
import { ports, ramure } from '../app/ports';
import { prefs, savePrefs } from '../settings/prefs.svelte';
import { dialogs, type Version as Shown } from '../ui/dialogs.svelte';
import { dateTime } from '../ui/dates';
import { countOnWindows, fromSystem, listenDrops } from './drop';
import { focusBack, focusWithRing } from '../ui/focus';
import { toasts } from '../ui/toasts.svelte';
import { announcer } from '../ui/announce.svelte';
import { book } from '../hosts/book.svelte';
import { ssh } from '../sessions/ssh.svelte';
import { modules } from '../app/modules.svelte';
import { count, emptyHost, hostAddress, isFtp, usualPort, type Host } from '../../domain/hosts/model/types';
import { paneOf, type Explorer, type Talk } from '../../domain/files/model/explorer';
import { exceptionFor, matchFor, withException } from '../../domain/files/model/opening';
import {
  blank,
  goTo,
  labelOf,
  leave,
  MAX_PANES,
  MIN_PANES,
  moves,
  neighbor,
  placeOf,
  refusal,
  restored,
  sameLocation,
  saved,
  SYSTEM,
  whyNotNext,
  type Attempt,
  type Dragged,
  type Location,
  type Pane,
} from '../../domain/files/model/pane';
import { dismiss, isOpen, isRunning, runningWith, type Conflict, type Transfer, type Version } from '../../domain/files/model/transfer';
import { fsMessage, joinPath, nameOf, parentPath, size, type Entry, type Place, type Taken } from '../../domain/files/model/types';
import { unsentLines, unsentOf, unsentSentence, type ChangedThere, type Watch } from '../../domain/files/model/watch';
import type { Listing } from '../../domain/files/ports/primary';
import { shortDate } from './dates';

let lastKey = 0;
const nextKey = () => ++lastKey;

const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

class Files implements Explorer {
  panes = $state<Pane[]>([]);
  transfers = $state<Transfer[]>([]);
  /** Files of a server opened in another program, and watched (guidelines, 9.24). */
  watches = $state<Watch[]>([]);
  /** The rows of a file of a server being downloaded to be opened: `${paneKey}:${path}`. */
  opening = $state<string[]>([]);
  /** The question of each file whose changes wait: its notification. */
  #asked = new Map<number, number>();
  /** The pane that last had the keyboard or the pointer: its name is in weight 650. */
  focused = $state(0);
  drag = $state.raw<Dragged | null>(null);
  /** The paths of the drag from the system over the window, on Linux: null until they are known,
   *  and once it is dropped or gone. */
  outside = $state.raw<string[] | null>(null);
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
    listenDrops((paths) => (this.outside = paths));
  }

  /** Kept for the next launch: where each pane is, never a connection. */
  save() {
    ports.storage.write('files', saved(this.panes));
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

  get running(): number {
    return this.transfers.filter(isRunning).length;
  }

  /** "Close pane": asks first when a transfer uses it. Of two panes, the one closed becomes empty.
   *  False when it was canceled. */
  async close(pane: Pane): Promise<boolean> {
    const using = runningWith(this.transfers, pane);
    const unsent = unsentOf(this.watches, pane);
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
      for (const t of using) this.cancel(t);
    }
    this.#forget(pane);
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
      if (!(await this.#mayLeave(pane))) return;
      this.#forget(pane);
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
    if (!(await this.#mayLeave(pane))) return;
    this.#forget(pane);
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

  /** "Trust the new certificate…": a certificate trusted for good was replaced by another that
   *  cannot be verified; the user confirms before it takes its place (guidelines, 9.24). */
  async trustChanged(pane: Pane) {
    if (pane.phase.step !== 'certificate') return;
    const { cert } = pane.phase;
    const host = this.host(pane);
    const confirmed = await dialogs.confirm({
      title: 'Trust the new certificate?',
      // What is replaced, and how to go back (guidelines, 9.10 and 9.24).
      body: [
        `The certificate of ${host?.hostname ?? 'this server'} is not the one you trusted, and this machine cannot verify it.`,
        'Trust it only if you know why it changed: your provider renewed it, or moved your account. Otherwise, someone may be intercepting the connection.',
        `It replaces the certificate you trusted${host?.auth === 'anonymous' ? '' : ', and your password is then sent to this server'}. “Forget certificate”, in the form of the host, removes it.`,
      ].join('\n'),
      confirmLabel: 'Trust new certificate',
      danger: true,
    });
    if (confirmed && pane.phase.step === 'certificate' && pane.phase.cert.fingerprint === cert.fingerprint) {
      await this.connect(pane, { accept: cert.fingerprint, remember: true });
    }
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

  /**
   * A double-click on a file, or Enter: a copy into the folder shown by the pane next to it, as a
   * drag does, after asking about a name already there. Never a move, even between two folders of
   * the same place.
   */
  send(pane: Pane, names: string[]) {
    const target = neighbor(this.panes, pane);
    if (!target || !names.length) return;
    const dragged = { paneKey: pane.key, names };
    const why = whyNotNext(this, dragged, target);
    if (why) {
      toasts.warn(names.length === 1 ? `${names[0]} was not copied` : `${count(names.length, 'item')} were not copied`, why);
      return;
    }
    void this.drop(dragged, target, target.path, true);
  }

  /** "New folder…": its name in a dialog; a name that is taken is said there. */
  mkdir(pane: Pane) {
    return this.#create(pane, 'folder');
  }

  /** "New file…": an empty file; it never replaces one that is there (guidelines, 9.24). */
  touch(pane: Pane) {
    return this.#create(pane, 'file');
  }

  async #create(pane: Pane, what: 'folder' | 'file') {
    const place = this.place(pane);
    if (!place) return;
    let made = '';
    const answers = await dialogs.ask({
      title: what === 'folder' ? 'New folder' : 'New file',
      body: `In ${pane.path}`,
      fields: [{ name: 'name', label: 'Name', type: 'text', required: true }],
      confirmLabel: what === 'folder' ? 'Create folder' : 'Create file',
      busyLabel: 'Creating…',
      check: async (a) => {
        try {
          const name = String(a.name);
          made = nameOf(await (what === 'folder' ? ports.files.createFolder(place, pane.path, name) : ports.files.createFile(place, pane.path, name)));
          return null;
        } catch (e) {
          return fsMessage(e);
        }
      },
    });
    if (answers) await this.refresh(pane, [made]);
  }

  /** "Rename…": the name selected up to its extension, so that typing keeps the extension. */
  async rename(pane: Pane, entry: Entry) {
    const place = this.place(pane);
    if (!place) return;
    const dot = entry.dir ? -1 : entry.name.lastIndexOf('.');
    let renamed = '';
    const answers = await dialogs.ask({
      title: `Rename ${entry.name}`,
      fields: [{ name: 'name', label: 'New name', type: 'text', value: entry.name, required: true }],
      select: [0, dot > 0 ? dot : entry.name.length],
      confirmLabel: 'Rename',
      busyLabel: 'Renaming…',
      check: async (a) => {
        try {
          renamed = nameOf(await ports.files.rename(place, joinPath(pane.path, entry.name), String(a.name)));
          return null;
        } catch (e) {
          return fsMessage(e);
        }
      },
    });
    if (answers) await this.refresh(pane, [renamed]);
  }

  /**
   * "Open": a file of this machine, in the program of its exception, else in the text editor if it
   * is text, else in the program of the system (guidelines, 9.24, "Opening a file").
   */
  async openFile(pane: Pane, entry: Entry, program?: string) {
    try {
      await ramure.copies.open(this, pane, entry, { program, rules: prefs.openWith, editor: prefs.textEditor.trim() || null });
    } catch (e) {
      toasts.err(`Could not open ${entry.name}`, errorText(e));
    }
  }

  /** The watch of a row, if its file is opened in another program. */
  watchOf(pane: Pane, name: string): Watch | undefined {
    const remote = joinPath(pane.path, name);
    return this.watches.find((w) => w.paneKey === pane.key && w.remote === remote);
  }

  /** The question of a file whose changes wait: one per file. */
  #askToSend(w: Watch) {
    if (toasts.shown(this.#asked.get(w.id) ?? null)) return;
    const toast = toasts.ask(`Send the changes to ${w.label}?`, w.remote, {
      label: 'Send changes',
      run: () => {
        const t = this.transfers.find((x) => x.watch === w.id && x.state === 'waiting');
        if (t) void this.sendChanges(t);
      },
    });
    this.#asked.set(w.id, toast);
    // Behind the other program, Ramure asks for attention in the taskbar, without taking the focus.
    if (!document.hasFocus()) ports.window.askAttention();
  }

  #unask(watch: number | undefined) {
    if (watch === undefined) return;
    const toast = this.#asked.get(watch);
    if (toast !== undefined) toasts.dismiss(toast);
    this.#asked.delete(watch);
  }

  /** "Send changes": the copy replaces the file on the server, through the card (guidelines, 9.24). */
  async sendChanges(t: Transfer) {
    if (isRunning(t)) return;
    this.#unask(t.watch);
    if (!(await ramure.copies.send(this, t))) await this.#backToSend(t);
  }

  /** The button pressed is gone, that of the row while it read or that of the question: the keyboard
   *  goes to the row that still waits, rather than nowhere (guidelines, 11). */
  async #backToSend(t: Transfer) {
    await tick();
    if (!document.activeElement || document.activeElement === document.body) focusBack(document.querySelector<HTMLElement>(`[data-send="${t.id}"]`));
  }

  /** "Stop watching": asked first while changes are not sent; the copy stays (guidelines, 9.24). */
  async stopWatching(w: Watch) {
    if (w.pending) {
      const sure = await dialogs.confirm({
        title: `Stop watching ${w.name}?`,
        body: `Your changes were not sent to ${w.label}. Your copy stays at ${w.copy}.`,
        confirmLabel: 'Stop watching',
        danger: true,
      });
      if (!sure) return;
    }
    this.#unwatch([w]);
  }

  #unwatch(watches: Watch[]) {
    for (const w of watches) this.#unask(w.id);
    ramure.copies.stop(this, watches);
  }

  /** Every change not sent, one line each, for "Quit Ramure?" and a restart (guidelines, 9.24). */
  get unsent(): string[] {
    return unsentLines(this.watches);
  }

  /** Before a pane shows another place: asked first while a change waits (guidelines, 9.24). */
  async #mayLeave(pane: Pane): Promise<boolean> {
    const unsent = unsentOf(this.watches, pane);
    if (!unsent.length) return true;
    return dialogs.confirm({
      title: `Leave ${this.label(pane)}?`,
      body: unsentSentence(unsent, 'Leaving stops watching'),
      confirmLabel: 'Leave',
      danger: true,
    });
  }

  /** On quitting: the copies with nothing to send are deleted; the others stay (guidelines, 9.24). */
  cleanCopies() {
    return ramure.copies.clean(this);
  }

  /** The files a pane opened elsewhere are no longer watched: it closes or shows another place.
   *  Their copies stay (guidelines, 9.24). */
  #forget(pane: Pane) {
    this.#unwatch(this.watches.filter((w) => w.paneKey === pane.key));
  }

  stopWatchingOf(t: Transfer) {
    const w = this.watches.find((x) => x.id === t.watch);
    return w ? this.stopWatching(w) : this.dismiss(t);
  }

  /** "Open with…": a program for this file, and, asked for, for every file of its kind (9.24). */
  async openWith(pane: Pane, entry: Entry) {
    const always = matchFor(entry.name);
    const answers = await dialogs.ask({
      title: `Open ${entry.name} with…`,
      fields: [
        { name: 'program', label: 'Program', type: 'text', mono: true, required: true, value: exceptionFor(entry.name, prefs.openWith) ?? '', hint: 'A program name, such as code, or its path.', browse: () => ports.picker.file({ title: 'Choose a program' }) },
        { name: 'always', label: always.label, type: 'checkbox', value: false },
      ],
      confirmLabel: 'Open',
      check: async (values) => {
        const program = String(values.program).trim();
        return (await ports.desktop.programFound(program)) ? null : `No program named ${program} was found.`;
      },
    });
    if (!answers) return;
    const program = String(answers.program).trim();
    if (answers.always) savePrefs({ openWith: withException(prefs.openWith, always.match, program) });
    await this.openFile(pane, entry, program);
  }

  /** "Delete…": always asks, and says that nothing can be recovered (guidelines, 9.24). */
  async remove(pane: Pane, names: string[]) {
    const place = this.place(pane);
    if (!place || !names.length) return;
    const what = names.length === 1 ? names[0] : count(names.length, 'item');
    const local = place.kind === 'local';
    const one = names.length === 1;
    // What a folder holds is named only when a folder goes (guidelines, 9.24).
    const folders = names.filter((name) => pane.entries.find((e) => e.name === name)?.dir).length;
    const holds = !folders ? '' : one ? ', with what it holds' : folders === 1 ? ', with what the folder holds' : ', with what the folders hold';
    const confirmed = await dialogs.ask({
      title: `Delete ${what} from ${local ? 'this machine' : this.label(pane)}?`,
      body: local
        ? `${one ? 'It is' : 'They are'} deleted for good${holds}: ${one ? 'it does' : 'they do'} not go to the trash and cannot be recovered.`
        : `${one ? 'It is' : 'They are'} deleted from the server for good${holds}: ${one ? 'it' : 'they'} cannot be recovered.`,
      confirmLabel: 'Delete',
      busyLabel: 'Deleting…',
      danger: true,
      // The user chose what goes and confirms with Enter: "Delete" has the focus (guidelines, 9.10).
      confirmFirst: true,
      check: async () => {
        try {
          await ports.files.remove(place, names.map((n) => joinPath(pane.path, n)));
          return null;
        } catch (e) {
          await this.refresh(pane);
          return fsMessage(e);
        }
      },
    });
    if (confirmed) await this.refresh(pane);
  }

  async copyPath(pane: Pane, entry: Entry) {
    const path = joinPath(pane.path, entry.name);
    try {
      await navigator.clipboard.writeText(path);
      toasts.ok('Path copied', path);
    } catch (e) {
      toasts.err('The path could not be copied', fsMessage(e));
    }
  }

  // --- Transfers ------------------------------------------------------------------------------

  /** A drag from the system, as a pane receives it: its names on Linux, its number on Windows.
   *  Null when it brings no file of this machine, or before its names are known; except at the
   *  drop, which reads its paths beside the page whatever the names said (`drop.ts`). */
  fromSystem(e: DragEvent, dropping = false): Dragged | null {
    if (!fromSystem(e)) return null;
    const counted = countOnWindows(e);
    if (counted !== null) return counted ? { paneKey: SYSTEM, names: [], count: counted } : null;
    if (this.outside?.length) return { paneKey: SYSTEM, names: this.outside.map(nameOf) };
    return dropping ? { paneKey: SYSTEM, names: [] } : null;
  }

  /** Why a drop of `dragged` into `dest` of `target` cannot be made; empty when it can. */
  refusal(dragged: Dragged, target: Pane, dest: string): string {
    return refusal(this, dragged, target, dest);
  }

  /** What a drop would do: "Copy 3 items here", "Move 2 items into releases". */
  verb(dragged: Dragged, target: Pane, into: string | null, copy: boolean): string {
    const what = dragged.names.length === 1 ? dragged.names[0] : count(dragged.count ?? dragged.names.length, 'item');
    return `${moves(this, dragged, target, copy) ? 'Move' : 'Copy'} ${what} ${into ? `into ${into}` : 'here'}`;
  }

  /** A drop, or "Copy to…" and "Move to…" of the menu of a row. */
  async drop(dragged: Dragged, target: Pane, dest: string, copy = false) {
    const source = this.pane(dragged.paneKey);
    if (!source || refusal(this, dragged, target, dest)) return;
    if (!moves(this, dragged, target, copy)) return this.#copying(() => ramure.transfers.copy(this, source, target, dragged.names, dest));
    try {
      const left = await ramure.transfers.move(this, source, dragged.names, dest);
      if (!left.length) return;
      const one = left.length === 1;
      toasts.warn(`${count(left.length, 'item')} ${one ? 'was' : 'were'} not moved`, `${left.join(', ')} already ${one ? 'exists' : 'exist'} in ${dest}.`);
    } catch (e) {
      toasts.err('The items could not be moved', errorText(e));
    }
  }

  /** Says why a copy could not start; its row says the rest. */
  async #copying(start: () => Promise<unknown>) {
    try {
      await start();
    } catch (e) {
      toasts.err('The copy could not start', errorText(e));
    }
  }

  /** Files dropped from the system onto the pane of a host: copied there (guidelines, 9.24). */
  async upload(paths: Promise<string[]>, target: Pane, dest: string) {
    // The window comes to the front, over the program the files came from.
    void ports.window.focus().catch(() => {});
    const sources = await paths;
    if (!sources.length) {
      toasts.err('Nothing was copied', 'Ramure could not read where the dropped files are. Drop them again, or copy them from a pane of this machine.');
      return;
    }
    await this.#copying(async () => {
      const twice = await ramure.transfers.upload(this, target, sources, dest);
      if (twice !== null) toasts.err('Nothing was copied', `Two items are called ${twice}. Drop them separately.`);
    });
  }

  // --- What the user is asked, or told, on the way ----------------------------------------------

  readonly talk: Talk = {
    replace: (conflict) => this.#askReplace(conflict),
    replaceChanged: (change) => this.#askReplaceChanged(change),
    saved: (w) => this.#askToSend(w),
    stalled: (t) => announcer.say(`${t.title} stalled`),
  };

  /** The names a copy finds already there. */
  async #askReplace({ taken, others, dest, label, onServer, example, versions }: Conflict): Promise<Taken | null> {
    // What the buttons answered; set from their callbacks, which TypeScript does not follow.
    const chosen: { answer: Taken | null } = { answer: null };
    const one = taken.length === 1;
    const folderOf = (path: string) => nameOf(path) || path;
    // The facts first: the two versions of one name, or the list of the names (9.10, 9.24).
    const version = (where: string, v: Version, mark?: string): Shown => ({
      label: `${where} ${folderOf(v.folder)}`,
      where: `${v.path} · ${v.label}`,
      size: v.size === null ? '' : size(v.size),
      date: v.modified ? shortDate(v.modified) : '—',
      mark,
    });
    // Then the consequences, one line each.
    const body = [
      'A replaced file cannot be recovered.',
      taken.some((t) => t.dir) ? 'A folder is merged: only the files of the same name inside it are replaced.' : '',
      others ? (others === 1 ? 'The other item is copied unless you cancel.' : `The ${others.toLocaleString('en-US')} other items are copied unless you cancel.`) : '',
    ]
      .filter(Boolean)
      .join('\n');
    const both = !one
      ? 'Copy them under free names and keep the ones there.'
      : example
        ? `Copy it as ${example} and keep the one there.`
        : 'Copy it under a free name and keep the one there.';
    const confirmed = await dialogs.confirm({
      title: `Replace ${one ? taken[0].name : count(taken.length, 'item')} in ${folderOf(dest)}${onServer ? ` on ${label}` : ''}?`,
      items: one ? undefined : taken,
      versions: versions ? [version('In', versions.there), version('From', versions.copied, versions.age ?? undefined)] : undefined,
      body,
      confirmLabel: 'Replace',
      danger: true,
      extra: [
        {
          label: one ? 'Skip it' : 'Skip them',
          title: one ? 'Keep the one there and do not copy it.' : 'Keep the ones there and do not copy them.',
          run: () => (chosen.answer = 'skip'),
        },
        { label: 'Keep both', title: both, run: () => (chosen.answer = 'keepBoth') },
      ],
    });
    return confirmed ? 'replace' : chosen.answer;
  }

  /** The file of a server that changed after it was opened, or that cannot be read (9.24). */
  async #askReplaceChanged({ watch: w, unread, when }: ChangedThere): Promise<'replace' | 'keepBoth' | null> {
    const chosen: { answer: 'keepBoth' | null } = { answer: null };
    const loss = unread
      ? `Ramure could not check whether ${w.name} changed on ${w.label} after you opened it. Replacing it would lose any such changes`
      : `The file changed on ${w.label} after you opened it${when ? ` (${dateTime(when * 1000)})` : ''}. Replacing it loses those changes`;
    const replace = await dialogs.confirm({
      title: `Replace ${w.name} on ${w.label}?`,
      body: `${loss}: a replaced file cannot be recovered. “Keep both” sends your copy beside it, under a new name.`,
      confirmLabel: 'Replace',
      danger: true,
      extra: { label: 'Keep both', run: () => (chosen.answer = 'keepBoth') },
    });
    return replace ? 'replace' : chosen.answer;
  }

  cancel(t: Transfer) {
    // A send that reads the file on the server again has not started copying: it waits again, and
    // the keyboard goes to its "Send changes".
    if (ramure.copies.interrupt(t)) void this.#backToSend(t);
    else void ports.files.cancelTransfer(t.id);
  }

  /** "Retry": the same copy, from the panes as they are now; what is already there is asked about. */
  retry(t: Transfer) {
    // The changes of a file opened elsewhere are sent again from its copy.
    return t.watch === undefined ? this.#copying(() => ramure.transfers.retry(this, t)) : this.sendChanges(t);
  }

  dismiss(t: Transfer) {
    dismiss(this, t);
  }

  clearFinished() {
    // A change that waits is not finished: its row stays (guidelines, 9.24).
    this.transfers = this.transfers.filter(isOpen);
  }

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
