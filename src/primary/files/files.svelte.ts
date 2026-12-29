// State of the Files module: the panes, their connections, and the transfers between them
// (guidelines, 9.24).

import { Channel, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow, UserAttentionType } from '@tauri-apps/api/window';
import { tick } from 'svelte';
import { prefs, savePrefs } from '../settings/prefs.svelte';
import { dialogs, type Version } from '../ui/dialogs.svelte';
import { exceptionFor, matchFor, normalMatch } from '../../domain/files/model/opening';
import { FIRST, Meter, type Pace } from '../../domain/files/model/speed';
import { dateTime } from '../ui/dates';
import { countOnWindows, fromSystem, listenDrops } from './drop';
import { focusBack, focusWithRing } from '../ui/focus';
import { toasts } from '../ui/toasts.svelte';
import { announcer } from '../ui/announce.svelte';
import { explain } from '../../domain/sessions/model/reasons';
import { ssh } from '../sessions/ssh.svelte';
import { modules } from '../app/modules.svelte';
import { count, emptyHost, hostAddress, isFtp, usualPort, type Host } from '../../domain/hosts/model/types';
import type { SshError } from '../../domain/sessions/model/types';
import {
  fsMessage,
  isLost,
  joinPath,
  nameOf,
  numbered,
  parentPath,
  size,
  type Entry,
  type Existing,
  type Listing,
  type FtpError,
  type Place,
  type Progress,
  type SftpOpened,
  type Unverified,
  type Summary,
  type Taken,
} from '../../domain/files/model/types';
import { shortDate } from './dates';

const STORAGE_KEY = 'ramure.files';
/** Four panes at the most (guidelines, 9.24). */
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
interface Attempt {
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

/** `waiting`: the changes of a file opened in another program, not sent yet (guidelines, 9.24). */
export type TransferState = 'waiting' | 'counting' | 'copying' | 'done' | 'incomplete' | 'failed' | 'canceled';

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
  /** `color`: the color of a host, "0" to "7", or "" (guidelines, 9.24). */
  from: { paneKey: number; place: Place; label: string; color: string };
  to: { paneKey: number; place: Place; label: string; color: string };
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

/**
 * A file of a server opened in another program, from a copy of this machine that Ramure watches
 * (guidelines, 9.24, "Opening a file"). `stamp`: the copy as it was last sent or downloaded;
 * `seen`: as last read; `asked`: as it was when the question was last asked.
 */
export interface Watch {
  id: number;
  paneKey: number;
  /** The host, as the pane names it: "staging". */
  label: string;
  /** The file on the server, and its folder there. */
  remote: string;
  dir: string;
  name: string;
  /** The copy of this machine. */
  copy: string;
  stamp: string;
  seen: string;
  changedAt: number;
  asked: string;
  /** The file on the server as it was downloaded or last sent, "size:seconds", `UNREAD` when it
   *  could not be read, null when it was not there: a send asks first when it changed meanwhile
   *  (guidelines, 9.24). */
  remoteStamp: string | null;
  /** Changes not sent: the row of the card, and the question. */
  pending: boolean;
  toast: number | null;
}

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

/** Where a copy takes its items: a pane, or the folders of this machine they were dropped from.
 *  `entries`: what is known of them: a folder told from a file, its size and date. */
interface Origin {
  key: number;
  place: Place;
  label: string;
  color: string;
  entries: Existing[];
}

/** What is kept of a pane between two launches: no connection, no listing. */
interface Saved {
  location: Location | null;
  path: string;
  hidden: boolean;
  sort: Pane['sort'];
}

let nextKey = 1;
let nextTransfer = 1;
let nextWatch = 1;
/** A save is over once its copy has been quiet that long (guidelines, 9.24). */
const QUIET = 1000;
/** The stamp of a file of a server that could not be read: a send asks first (guidelines, 9.24). */
const UNREAD = '?';

function blank(location: Location | null, path = '', hidden = false, sort: Pane['sort'] = { by: 'name', desc: false }): Pane {
  return {
    key: nextKey++,
    location,
    phase: location?.kind === 'local' ? { step: 'ready' } : { step: 'idle' },
    remoteId: null,
    path,
    entries: [],
    loading: false,
    error: '',
    hidden,
    sort,
    selected: [],
    current: null,
    anchor: null,
    attempt: {},
    seq: 0,
  };
}

function normalize(e: unknown): SshError {
  if (e && typeof e === 'object' && 'kind' in e) return e as SshError;
  return { kind: 'other', message: typeof e === 'string' ? e : String(e) };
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

class Files {
  panes = $state<Pane[]>([]);
  transfers = $state<Transfer[]>([]);
  /** Files of a server opened in another program, and watched (guidelines, 9.24). */
  watches = $state<Watch[]>([]);
  /** The rows of a file of a server being downloaded to be opened: `${paneKey}:${path}`. */
  opening = $state<string[]>([]);
  #poll: number | undefined;
  /** The folders of copies made in this session, and those whose copy holds a change not sent
   *  that the user was told stays: on quitting, the first go, the second stay (guidelines, 9.24). */
  #made = new Set<string>();
  #kept = new Set<string>();
  /** The sends that read the file on the server again, before they copy: a cancel stops them. */
  #checking = new Set<number>();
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
    let saved: Saved[] = [];
    try {
      saved = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '[]');
    } catch {
      saved = [];
    }
    const panes = Array.isArray(saved) && saved.length
      ? saved.slice(0, MAX_PANES).map((s) => blank(s.location ?? null, s.path ?? '', !!s.hidden, s.sort ?? { by: 'name', desc: false }))
      : [blank({ kind: 'local' }), blank(null)];
    // Two panes at least: the module is made to copy from one to another (guidelines, 9.24).
    if (panes.length < 2) panes.push(blank(null));
    this.panes = panes;
    this.focused = panes[0].key;
    for (const pane of this.panes) if (pane.location?.kind === 'local') void this.list(pane, pane.path);
    void listen<{ id: number }>('sftp-closed', (event) => {
      const pane = this.panes.find((p) => p.remoteId === event.payload.id);
      if (!pane) return;
      pane.remoteId = null;
      if (pane.phase.step === 'ready') pane.phase = { step: 'lost' };
    });
    listenDrops((paths) => (this.outside = paths));
  }

  /** Kept for the next launch: where each pane is, never a connection. */
  save() {
    const saved: Saved[] = this.panes.map((p) => ({ location: p.location, path: p.path, hidden: p.hidden, sort: p.sort }));
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(saved));
    } catch {
      /* not kept: the module opens as the first time */
    }
  }

  pane(key: number) {
    return this.panes.find((p) => p.key === key) ?? null;
  }

  host(pane: Pane): Host | null {
    return pane.location?.kind === 'host' ? (ssh.hosts.find((h) => h.id === (pane.location as { hostId: string }).hostId) ?? null) : null;
  }

  /** The name of a pane: "This machine", the name of its host, or "Empty pane". */
  label(pane: Pane): string {
    if (!pane.location) return 'Empty pane';
    if (pane.location.kind === 'local') return 'This machine';
    return this.host(pane)?.alias || 'Host';
  }

  /** The address of the host of a pane (guidelines, 9.21). */
  address(pane: Pane): string {
    const host = this.host(pane);
    return host ? hostAddress(host, ssh.defaultUser) : '';
  }

  /** Where commands of the pane act; null while a host pane is not connected. */
  place(pane: Pane): Place | null {
    if (pane.location?.kind === 'local') return { kind: 'local' };
    if (pane.location?.kind === 'host' && pane.remoteId !== null && pane.phase.step === 'ready') return { kind: 'remote', id: pane.remoteId };
    return null;
  }

  /** Two panes on one place: this machine twice, or the same host. A drop between them moves. */
  samePlace(a: Pane, b: Pane): boolean {
    if (!a.location || !b.location) return false;
    if (a.location.kind === 'local' || b.location.kind === 'local') return a.location.kind === b.location.kind;
    return a.location.hostId === b.location.hostId;
  }

  // --- Panes ----------------------------------------------------------------------------------

  /** "Add pane": an empty pane to the right of `after`. */
  add(after?: Pane): Pane | null {
    if (this.panes.length >= MAX_PANES) return null;
    const pane = blank(null);
    const at = after ? this.panes.findIndex((p) => p.key === after.key) + 1 : this.panes.length;
    this.panes.splice(at, 0, pane);
    this.focused = pane.key;
    this.save();
    // The pane as the state holds it: changing the object given to `splice` would change nothing
    // that is shown ("Browse files" then left the new pane empty).
    return this.panes[at];
  }

  /** The transfers under way that use the connection of a pane. */
  runningWith(pane: Pane): Transfer[] {
    return this.transfers.filter(
      (t) => (t.state === 'counting' || t.state === 'copying') && (t.from.paneKey === pane.key || t.to.paneKey === pane.key),
    );
  }

  get running(): number {
    return this.transfers.filter((t) => t.state === 'counting' || t.state === 'copying').length;
  }

  /** "Close pane": asks first when a transfer uses it. Of two panes, the one closed becomes empty.
   *  False when it was canceled. */
  async close(pane: Pane): Promise<boolean> {
    const using = this.runningWith(pane);
    const unsent = this.unsentOf(pane);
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
        body: [what, this.#unsentSentence(unsent, 'Closing the pane stops watching')].filter(Boolean).join('\n'),
        confirmLabel: 'Close pane',
        danger: true,
      });
      if (!confirmed) return false;
      for (const t of using) this.cancel(t);
    }
    this.#forget(pane);
    this.#disconnect(pane);
    // Of two panes, the one closed becomes empty and offers the locations again (9.24).
    if (this.panes.length <= 2) {
      Object.assign(pane, blank(null), { key: pane.key });
    } else {
      const at = this.panes.indexOf(pane);
      this.panes.splice(at, 1);
      if (this.focused === pane.key) this.focused = this.panes[Math.min(at, this.panes.length - 1)].key;
    }
    this.save();
    return true;
  }

  #disconnect(pane: Pane) {
    if (pane.remoteId !== null) void invoke('sftp_close', { id: pane.remoteId }).catch(() => {});
    pane.remoteId = null;
  }

  /** Opens `location` in the pane, in place of what it showed. */
  async choose(pane: Pane, location: Location, path = '') {
    // Another place: the files it opened elsewhere are no longer watched, asked first while a
    // change waits (guidelines, 9.24).
    const same = pane.location?.kind === location.kind && (location.kind === 'local' || (pane.location?.kind === 'host' && pane.location.hostId === location.hostId));
    if (!same) {
      if (!(await this.#mayLeave(pane))) return;
      this.#forget(pane);
    }
    this.#disconnect(pane);
    pane.location = location;
    pane.path = path;
    pane.entries = [];
    pane.error = '';
    pane.selected = [];
    pane.current = null;
    pane.attempt = {};
    pane.seq++;
    this.focused = pane.key;
    this.save();
    if (location.kind === 'local') {
      pane.phase = { step: 'ready' };
      void this.list(pane, path);
    } else {
      pane.phase = { step: 'idle' };
      void this.connect(pane);
    }
  }

  /** "Cancel" in a panel of the connection: the pane chooses a location again. */
  async unchoose(pane: Pane) {
    if (!(await this.#mayLeave(pane))) return;
    this.#forget(pane);
    this.#disconnect(pane);
    Object.assign(pane, { location: null, phase: { step: 'idle' }, entries: [], path: '', error: '', selected: [], attempt: {} });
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
    ssh.editingFor = pane.key;
    ssh.editing = { ...emptyHost(), protocol: 'ftp', auth: 'password', port: usualPort('ftp', 'explicit') };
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
    if (!host) {
      pane.phase = { step: 'failed', message: 'This host is no longer in the book. Choose another location.' };
      return;
    }
    if (isFtp(host)) return this.#connectFtp(pane, host, next);
    const user = host.user || ssh.defaultUser;
    if (host.proxyJump) {
      pane.phase = { step: 'failed', message: 'This host goes through a bastion (ProxyJump). Connecting through a bastion is not supported yet.' };
      return;
    }
    if (!user) {
      pane.phase = { step: 'failed', message: 'This host has no user: edit the host to add one.' };
      return;
    }
    pane.attempt = { ...pane.attempt, ...next };
    const attempt = pane.attempt;
    pane.phase = { step: 'connecting' };
    this.#disconnect(pane);
    const keyPath = attempt.keyPath ?? (host.auth === 'keyFile' ? host.keyPath : '');
    const auth =
      host.auth === 'password'
        ? { kind: 'password', password: attempt.password ?? null }
        : keyPath
          ? { kind: 'keyFile', path: keyPath, passphrase: attempt.passphrase ?? null }
          : { kind: 'auto' };
    const asked = pane.seq;
    try {
      const opened = await invoke<SftpOpened>('sftp_connect', {
        params: {
          host: host.hostname,
          port: host.port || 22,
          user,
          auth,
          acceptFingerprint: attempt.accept ?? null,
          rememberHost: attempt.remember ?? false,
          rememberSecret: attempt.keep ?? false,
        },
      });
      await this.#opened(pane, host, opened, asked);
    } catch (e) {
      if (pane.seq !== asked) return;
      const problem = normalize(e);
      if (problem.kind === 'hostKeyUnknown') {
        pane.phase = { step: 'hostKey', fingerprint: problem.fingerprint, algorithm: problem.algorithm };
      } else if (problem.kind === 'hostKeyChanged') {
        pane.phase = { step: 'hostKeyChanged', fingerprint: problem.fingerprint, line: problem.line };
      } else if (problem.kind === 'needPassphrase') {
        pane.attempt.passphrase = undefined;
        pane.phase = {
          step: 'passphrase',
          path: problem.path,
          error:
            problem.refused === 'typed'
              ? 'This passphrase does not unlock the key.'
              : problem.refused === 'retained'
                ? 'The remembered passphrase no longer unlocks the key. It has been forgotten.'
                : '',
        };
      } else if (problem.kind === 'needPassword') {
        pane.attempt.password = undefined;
        pane.phase = { step: 'password', error: problem.refused ? 'The server refused the remembered password. It has been forgotten.' : '' };
      } else if (problem.kind === 'auth' && host.auth === 'password') {
        pane.attempt.password = undefined;
        pane.phase = { step: 'password', error: problem.message };
      } else {
        pane.phase = { step: 'failed', message: problem.kind === 'auth' ? problem.message : explain(problem.message) };
      }
    }
  }

  /** The connection of a pane is open: the pane lists its folder. */
  async #opened(pane: Pane, host: Host, opened: SftpOpened, asked: number) {
    // The pane was given another location meanwhile: this connection has no place.
    if (pane.seq !== asked || pane.location?.kind !== 'host') {
      void invoke('sftp_close', { id: opened.id }).catch(() => {});
      return;
    }
    pane.remoteId = opened.id;
    pane.phase = { step: 'ready' };
    // Secrets do not outlive the opening of the connection.
    pane.attempt = {};
    if (opened.learnFailed) toasts.warn(isFtp(host) ? 'The certificate could not be remembered' : 'The fingerprint could not be remembered', opened.learnFailed);
    if (opened.keepFailed) toasts.warn('The secret could not be kept', `The system keyring refused it: ${opened.keepFailed}`);
    // A pane that has no folder yet, the host just chosen, opens on its default folder; a pane
    // restored at launch or connected again keeps the folder it shows (guidelines, 9.24).
    const folder = pane.path ? '' : (host.defaultFolder ?? '').trim();
    const refused = folder ? await this.list(pane, folder, undefined, undefined, true) : null;
    if (refused !== null) {
      toasts.warn(`${host.alias} opened in its home folder`, `${refused} Change the default folder in the form of the host.`);
      await this.list(pane, opened.home);
    } else if (!folder) {
      await this.list(pane, pane.path || opened.home, undefined, pane.path ? opened.home : undefined);
    }
  }

  /** The connection of a pane to an FTP host: its password, typed or kept, or anonymous, and the
   *  certificate of an FTPS server (guidelines, 9.24). */
  async #connectFtp(pane: Pane, host: Host, next: Attempt) {
    const anonymous = host.auth === 'anonymous';
    if (!anonymous && !host.user.trim()) {
      pane.phase = { step: 'failed', message: 'This host has no user: edit the host to add one.' };
      return;
    }
    pane.attempt = { ...pane.attempt, ...next };
    const attempt = pane.attempt;
    pane.phase = { step: 'connecting' };
    this.#disconnect(pane);
    const asked = pane.seq;
    try {
      const opened = await invoke<SftpOpened>('ftp_connect', {
        params: {
          host: host.hostname,
          port: host.port || usualPort('ftp', host.encryption),
          security: host.encryption,
          user: host.user,
          anonymous,
          password: attempt.password ?? null,
          acceptCertificate: attempt.accept ?? null,
          rememberCertificate: attempt.remember ?? false,
          rememberSecret: attempt.keep ?? false,
        },
      });
      await this.#opened(pane, host, opened, asked);
    } catch (e) {
      if (pane.seq !== asked) return;
      const problem: FtpError = e && typeof e === 'object' && 'kind' in e ? (e as FtpError) : { kind: 'other', message: String(e) };
      if (problem.kind === 'certificate') {
        const { kind: _, ...cert } = problem;
        pane.phase = { step: 'certificate', cert, changed: !!cert.previous };
      } else if (problem.kind === 'needPassword') {
        pane.attempt.password = undefined;
        pane.phase = { step: 'password', error: problem.refused ? 'The server refused the remembered password. It has been forgotten.' : '' };
      } else if (problem.kind === 'auth' && !anonymous) {
        pane.attempt.password = undefined;
        pane.phase = { step: 'password', error: problem.message };
      } else {
        // An anonymous sign-in refused has no password to ask for: it fails, and says why.
        pane.phase = { step: 'failed', message: problem.message };
      }
    }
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

  /**
   * Lists the folder `path` in the pane; its home folder when `path` is empty. `select`: the
   * names to select once listed. `fallback`: where to go when `path` cannot be opened (a folder
   * kept from the last launch that no longer exists). `keep`: a folder that cannot be opened
   * leaves the pane as it was, and the reason is returned (a path typed in the path bar).
   */
  async list(pane: Pane, path: string, select?: string[], fallback?: string, keep = false): Promise<string | null> {
    const place = this.place(pane);
    if (!place) return null;
    const asked = ++pane.seq;
    pane.loading = true;
    try {
      const listing = await invoke<Listing>('files_list', { place, path });
      if (pane.seq !== asked) return null;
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
      this.save();
      return null;
    } catch (e) {
      if (pane.seq !== asked) return null;
      if (isLost(e)) {
        pane.remoteId = null;
        pane.phase = { step: 'lost' };
      } else if (keep) {
        return fsMessage(e);
      } else if (fallback !== undefined && fallback !== path) {
        pane.loading = false;
        return this.list(pane, fallback, select);
      } else {
        pane.path = path || pane.path;
        pane.entries = [];
        pane.selected = [];
        pane.current = null;
        pane.error = fsMessage(e);
      }
      return null;
    } finally {
      if (pane.seq === asked) pane.loading = false;
    }
  }

  refresh(pane: Pane, select?: string[]) {
    return this.list(pane, pane.path, select);
  }

  up(pane: Pane) {
    const parent = parentPath(pane.path);
    if (parent !== null) void this.list(pane, parent, [nameOf(pane.path)]);
  }

  open(pane: Pane, entry: Entry) {
    if (entry.dir) void this.list(pane, joinPath(pane.path, entry.name));
  }

  /** The pane next to `pane`: on its right, or on its left for the last one (guidelines, 9.24). */
  neighbor(pane: Pane): Pane | null {
    const at = this.panes.findIndex((p) => p.key === pane.key);
    if (at < 0 || this.panes.length < 2) return null;
    return this.panes[at + 1] ?? this.panes[at - 1];
  }

  /**
   * A double-click on a file, or Enter: a copy into the folder shown by the pane next to it, as a
   * drag does, after asking about a name already there. Never a move, even between two folders of
   * the same place.
   */
  send(pane: Pane, names: string[]) {
    const target = this.neighbor(pane);
    if (!target || !names.length) return;
    const dragged = { paneKey: pane.key, names };
    // The pane next to it says what to do first: choose a place, or wait for its connection.
    const refusal = !target.location
      ? 'Choose a place in the pane next to this one first.'
      : !this.place(target)
        ? 'The pane next to this one is not connected yet.'
        : this.refusal(dragged, target, target.path);
    if (refusal) {
      toasts.warn(names.length === 1 ? `${names[0]} was not copied` : `${count(names.length, 'item')} were not copied`, refusal);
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
          const command = what === 'folder' ? 'files_mkdir' : 'files_create';
          made = nameOf(await invoke<string>(command, { place, dir: pane.path, name: String(a.name) }));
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
          renamed = nameOf(await invoke<string>('files_rename', { place, path: joinPath(pane.path, entry.name), name: String(a.name) }));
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
    const chosen = program ?? exceptionFor(entry.name, prefs.openWith);
    if (pane.location?.kind === 'local') return this.#launch(joinPath(pane.path, entry.name), entry.name, chosen);
    // A file of a server: downloaded to a copy of this machine, opened from there, and watched.
    const place = this.place(pane);
    if (place?.kind !== 'remote') return;
    const remote = joinPath(pane.path, entry.name);
    const known = this.watches.find((w) => w.paneKey === pane.key && w.remote === remote);
    // A copy with changes not sent opens again: it is never downloaded over (guidelines, 9.24).
    if (known?.pending) return this.#launch(known.copy, entry.name, chosen);
    const key = `${pane.key}:${remote}`;
    if (this.opening.includes(key)) return;
    this.opening.push(key);
    try {
      const dir = known ? (parentPath(known.copy) ?? known.copy) : await invoke<string>('open_copy_dir');
      this.#made.add(dir);
      await invoke('transfer_start', {
        params: { id: nextTransfer++, from: place, to: { kind: 'local' }, sources: [remote], dest: dir, taken: 'replace' },
        onProgress: new Channel<Progress>(),
      });
      const copy = known?.copy ?? joinPath(dir, entry.name);
      const stamp = (await invoke<string | null>('file_stamp', { path: copy })) ?? '';
      const remoteStamp = await this.#remoteStamp(place, remote);
      if (known) Object.assign(known, { stamp, seen: stamp, asked: stamp, changedAt: 0, remoteStamp });
      else
        this.watches.push({
          id: nextWatch++,
          paneKey: pane.key,
          label: this.label(pane),
          remote,
          dir: pane.path,
          name: entry.name,
          copy,
          stamp,
          seen: stamp,
          changedAt: 0,
          asked: stamp,
          remoteStamp,
          pending: false,
          toast: null,
        });
      this.#watch();
      await this.#launch(copy, entry.name, chosen);
    } catch (e) {
      toasts.err(`Could not open ${entry.name}`, isLost(e) ? `The connection to ${this.label(pane)} was lost. Connect again, then open it again.` : fsMessage(e));
    } finally {
      this.opening = this.opening.filter((k) => k !== key);
    }
  }

  async #launch(path: string, name: string, program: string | null) {
    try {
      await invoke('open_file', { path, program, editor: prefs.textEditor.trim() || null });
    } catch (e) {
      toasts.err(`Could not open ${name}`, String(e));
    }
  }

  /** The watch of a row, if its file is opened in another program. */
  watchOf(pane: Pane, name: string): Watch | undefined {
    const remote = joinPath(pane.path, name);
    return this.watches.find((w) => w.paneKey === pane.key && w.remote === remote);
  }

  /** The copies are read once a second, while there are some (guidelines, 9.24). */
  #watch() {
    if (this.#poll === undefined && this.watches.length) this.#poll = window.setInterval(() => void this.#check(), QUIET);
  }

  async #check() {
    if (!this.watches.length) {
      window.clearInterval(this.#poll);
      this.#poll = undefined;
      return;
    }
    for (const w of this.watches) {
      // While its changes are being sent, a copy is not asked about.
      if (this.transfers.some((t) => t.watch === w.id && (t.state === 'counting' || t.state === 'copying'))) continue;
      const now = await invoke<string | null>('file_stamp', { path: w.copy }).catch(() => null);
      // Missing: between the two steps of a save that writes a new file and renames it.
      if (now === null) continue;
      if (now !== w.seen) {
        w.seen = now;
        w.changedAt = Date.now();
        continue;
      }
      if (w.seen !== w.stamp && w.seen !== w.asked && Date.now() - w.changedAt >= QUIET) this.#changed(w);
    }
  }

  /** A save, quiet for a second: a row "To send" in the card, and one question per file. */
  #changed(w: Watch) {
    w.asked = w.seen;
    const pane = this.pane(w.paneKey);
    if (!w.pending) {
      w.pending = true;
      this.transfers.push({
        id: nextTransfer++,
        title: w.name,
        route: `This machine → ${w.label}`,
        relayed: false,
        state: 'waiting',
        progress: { counting: false, filesTotal: 0, filesDone: 0, bytesTotal: 0, bytesDone: 0, current: '' },
        summary: null,
        error: '',
        from: { paneKey: SYSTEM, place: { kind: 'local' }, label: 'This machine', color: '' },
        to: { paneKey: w.paneKey, place: (pane && this.place(pane)) ?? { kind: 'local' }, label: w.label, color: (pane && this.host(pane)?.color) ?? '' },
        sources: [w.copy],
        dest: w.dir,
        watch: w.id,
      });
    }
    if (toasts.shown(w.toast)) return;
    w.toast = toasts.ask(`Send the changes to ${w.label}?`, w.remote, {
      label: 'Send changes',
      run: () => {
        const t = this.transfers.find((x) => x.watch === w.id && x.state === 'waiting');
        if (t) void this.sendChanges(t);
      },
    });
    // Behind the other program, Ramure asks for attention in the taskbar, without taking the focus.
    if (!document.hasFocus()) void getCurrentWindow().requestUserAttention(UserAttentionType.Informational).catch(() => {});
  }

  /** "Send changes": the copy replaces the file on the server, through the card (guidelines, 9.24). */
  async sendChanges(t: Transfer) {
    // The notification and the card can both ask: one send at a time.
    if (t.state !== 'waiting') return;
    const w = this.watches.find((x) => x.id === t.watch);
    if (!w) return this.dismiss(t);
    if (w.toast !== null) toasts.dismiss(w.toast);
    w.toast = null;
    const pane = this.pane(t.to.paneKey);
    const place = pane ? this.place(pane) : null;
    if (!place) {
      t.state = 'failed';
      t.error = `The connection to ${w.label} was lost. Connect again, then retry.`;
      return;
    }
    // The file on the server is read again, the row saying so: it cannot be sent twice (9.24).
    t.state = 'counting';
    this.#checking.add(t.id);
    const now = await this.#remoteStamp(place, w.remote);
    // Canceled meanwhile, from the card.
    if (!this.#checking.delete(t.id)) return;
    // The file changed on the server after it was opened, or cannot be read: asked before it is
    // replaced. A file gone from the server is sent with no question.
    let taken: Taken = 'replace';
    const unread = now === UNREAD || w.remoteStamp === UNREAD;
    if (now !== null && (unread || now !== w.remoteStamp)) {
      const when = unread ? 0 : Number(now.split(':')[1] ?? 0);
      const loss = unread
        ? `Ramure could not check whether ${w.name} changed on ${w.label} after you opened it. Replacing it would lose any such changes`
        : `The file changed on ${w.label} after you opened it${when ? ` (${dateTime(when * 1000)})` : ''}. Replacing it loses those changes`;
      const chosen: { answer?: Taken } = {};
      const replace = await dialogs.confirm({
        title: `Replace ${w.name} on ${w.label}?`,
        body: `${loss}: a replaced file cannot be recovered. “Keep both” sends your copy beside it, under a new name.`,
        confirmLabel: 'Replace',
        danger: true,
        extra: { label: 'Keep both', run: () => (chosen.answer = 'keepBoth') },
      });
      if (replace) chosen.answer = 'replace';
      if (!chosen.answer) {
        t.state = 'waiting';
        // The button pressed is gone, that of the row while it read or that of the question: the
        // keyboard goes to the row that still waits, rather than nowhere (guidelines, 11).
        await tick();
        if (!document.activeElement || document.activeElement === document.body) focusBack(document.querySelector<HTMLElement>(`[data-send="${t.id}"]`));
        return;
      }
      taken = chosen.answer;
    }
    const sending = w.seen;
    t.to.place = place;
    await this.#run(t, taken);
    // The run changed the state meanwhile.
    const ended = t.state as TransferState;
    if (ended === 'done') {
      w.stamp = sending;
      w.asked = sending;
      w.pending = false;
      // What the server holds now is what the next send compares with. After "Keep both", the file
      // there is still not the one opened: the next send asks again.
      if (taken === 'replace') w.remoteStamp = await this.#remoteStamp(place, w.remote);
    } else if (ended === 'canceled') {
      // A send stopped: the change still waits, to be sent (guidelines, 9.24).
      t.state = 'waiting';
    }
  }

  /** The file `path` of a server, as "size:seconds"; null when it is not there, `UNREAD` when it
   *  cannot be read. */
  #remoteStamp(place: Place, path: string): Promise<string | null> {
    return invoke<string | null>('files_stamp', { place, path }).catch(() => UNREAD);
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
    if (w.pending) this.#keep(w);
    if (w.toast !== null) toasts.dismiss(w.toast);
    this.watches = this.watches.filter((x) => x !== w);
    this.transfers = this.transfers.filter((t) => !(t.watch === w.id && (t.state === 'waiting' || t.state === 'failed')));
  }

  /** The changes not sent of the files a pane opened elsewhere. */
  unsentOf(pane: Pane): Watch[] {
    return this.watches.filter((w) => w.paneKey === pane.key && w.pending);
  }

  /** Every change not sent, one line each, for "Quit Ramure?" and a restart (guidelines, 9.24). */
  get unsent(): string[] {
    return this.watches.filter((w) => w.pending).map((w) => `Changes to ${w.name} were not sent to ${w.label}. Your copy stays at ${w.copy}.`);
  }

  /** "nginx.conf was changed and not sent to staging. Closing the pane stops watching it; your copy
   *  stays at …". Of several files, one line per copy (guidelines, 9.24). */
  #unsentSentence(unsent: Watch[], how: string): string {
    if (!unsent.length) return '';
    if (unsent.length === 1) {
      const w = unsent[0];
      return `${w.name} was changed and not sent to ${w.label}. ${how} it; your copy stays at ${w.copy}.`;
    }
    const intro = `${unsent.length} files were changed and not sent to ${unsent[0].label}. ${how} them; your copies stay at:`;
    return [intro, ...unsent.map((w) => w.copy)].join('\n');
  }

  /** Before a pane shows another place: asked first while a change waits (guidelines, 9.24). */
  async #mayLeave(pane: Pane): Promise<boolean> {
    const unsent = this.unsentOf(pane);
    if (!unsent.length) return true;
    return dialogs.confirm({
      title: `Leave ${this.label(pane)}?`,
      body: this.#unsentSentence(unsent, 'Leaving stops watching'),
      confirmLabel: 'Leave',
      danger: true,
    });
  }

  /** On quitting: the copies with nothing to send are deleted; the others stay (guidelines, 9.24). */
  async cleanCopies() {
    for (const w of this.watches) if (w.pending) this.#keep(w);
    const dirs = [...this.#made].filter((dir) => !this.#kept.has(dir));
    await invoke('open_copies_clean', { dirs }).catch(() => {});
  }

  /** The copy of `w` holds a change not sent, and stays. */
  #keep(w: Watch) {
    const dir = parentPath(w.copy);
    if (dir) this.#kept.add(dir);
  }

  /** The files a pane opened elsewhere are no longer watched: it closes or shows another place.
   *  Their copies stay (guidelines, 9.24). */
  #forget(pane: Pane) {
    for (const w of this.watches.filter((x) => x.paneKey === pane.key)) {
      if (w.pending) this.#keep(w);
      if (w.toast !== null) toasts.dismiss(w.toast);
      this.transfers = this.transfers.filter((t) => !(t.watch === w.id && (t.state === 'waiting' || t.state === 'failed')));
    }
    this.watches = this.watches.filter((x) => x.paneKey !== pane.key);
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
        { name: 'program', label: 'Program', type: 'text', mono: true, required: true, value: exceptionFor(entry.name, prefs.openWith) ?? '', hint: 'A program name, such as code, or its path.', browse: 'Choose a program' },
        { name: 'always', label: always.label, type: 'checkbox', value: false },
      ],
      confirmLabel: 'Open',
      check: async (values) => {
        const program = String(values.program).trim();
        return (await invoke<boolean>('program_found', { program })) ? null : `No program named ${program} was found.`;
      },
    });
    if (!answers) return;
    const program = String(answers.program).trim();
    if (answers.always) {
      // "conf" and ".conf" are the same exception: it is replaced where it stands, keeping its rank.
      const key = (match: string) => normalMatch(match).replace(/^\./, '');
      const rules = [...prefs.openWith];
      const at = rules.findIndex((rule) => key(rule.match) === key(always.match));
      if (at >= 0) rules[at] = { match: rules[at].match, program };
      else rules.push({ match: always.match, program });
      savePrefs({ openWith: rules });
    }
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
          await invoke('files_remove', { place, paths: names.map((n) => joinPath(pane.path, n)) });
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
    // From the system: to a server only, the file manager copies between two folders of this machine.
    if (dragged.paneKey === SYSTEM) {
      if (target.location?.kind === 'local') return 'Drop on a server pane to upload.';
      return this.place(target) ? '' : 'Not connected.';
    }
    const source = this.pane(dragged.paneKey);
    if (!source || !this.place(source)) return 'Not connected.';
    if (!this.place(target)) return 'Not connected.';
    if (this.samePlace(source, target)) {
      if (dest === source.path) return 'Already in this folder.';
      for (const name of dragged.names) {
        const path = joinPath(source.path, name);
        if (dest === path || dest.startsWith(`${path}/`) || dest.startsWith(`${path}\\`)) return 'A folder cannot go into itself.';
      }
    }
    return '';
  }

  /** What a drop would do: "Copy 3 items here", "Move 2 items into releases". */
  verb(dragged: Dragged, target: Pane, into: string | null, copy: boolean): string {
    const source = this.pane(dragged.paneKey);
    const move = !!source && this.samePlace(source, target) && !copy;
    const what = dragged.names.length === 1 ? dragged.names[0] : count(dragged.count ?? dragged.names.length, 'item');
    return `${move ? 'Move' : 'Copy'} ${what} ${into ? `into ${into}` : 'here'}`;
  }

  /** A drop, or "Copy to…" and "Move to…" of the menu of a row. */
  async drop(dragged: Dragged, target: Pane, dest: string, copy = false) {
    const source = this.pane(dragged.paneKey);
    const from = source && this.place(source);
    const to = this.place(target);
    if (!source || !from || !to || this.refusal(dragged, target, dest)) return;
    if (this.samePlace(source, target) && !copy) return this.#move(source, target, from, dragged.names, dest);
    return this.copy(source, target, dragged.names, dest);
  }

  /** On one place, a drop moves: a rename. What the folder has already stays where it is. */
  async #move(source: Pane, target: Pane, place: Place, names: string[], dest: string) {
    try {
      const moved = await invoke<{ moved: number; taken: string[] }>('files_move', {
        place,
        sources: names.map((n) => joinPath(source.path, n)),
        dest,
      });
      if (moved.taken.length) {
        toasts.warn(
          `${count(moved.taken.length, 'item')} ${moved.taken.length === 1 ? 'was' : 'were'} not moved`,
          `${moved.taken.join(', ')} already ${moved.taken.length === 1 ? 'exists' : 'exist'} in ${dest}.`,
        );
      }
    } catch (e) {
      toasts.err('The items could not be moved', fsMessage(e));
    }
    await this.refresh(source);
    for (const pane of this.panes) {
      if (pane !== source && this.samePlace(pane, source) && (pane.path === dest || pane.path === source.path)) {
        await this.refresh(pane, pane.path === dest ? names : undefined);
      }
    }
  }

  /** Copies between two places, after asking about the names already there. */
  async copy(source: Pane, target: Pane, names: string[], dest: string) {
    const from = this.place(source);
    if (!from) return;
    const origin = { key: source.key, place: from, label: this.label(source), color: this.host(source)?.color ?? '', entries: source.entries };
    return this.#copy(origin, target, names.map((n) => joinPath(source.path, n)), dest);
  }

  /** Files dropped from the system onto the pane of a host: copied there (guidelines, 9.24). */
  async upload(paths: Promise<string[]>, target: Pane, dest: string) {
    // The window comes to the front, over the program the files came from.
    void getCurrentWindow().setFocus().catch(() => {});
    const sources = await paths;
    if (!sources.length) {
      toasts.err('Nothing was copied', 'Ramure could not read where the dropped files are. Drop them again, or copy them from a pane of this machine.');
      return;
    }
    // Two items of one name, from two folders, would go to one place.
    const seen = new Set<string>();
    for (const source of sources) {
      const name = nameOf(source);
      if (seen.has(name)) {
        toasts.err('Nothing was copied', `Two items are called ${name}. Drop them separately.`);
        return;
      }
      seen.add(name);
    }
    await this.#fromSystem(target, sources, dest);
  }

  /** Copies files of this machine, read where they are, to `dest` of `target`. */
  async #fromSystem(target: Pane, sources: string[], dest: string) {
    const folderOf = (path: string) => parentPath(path) ?? path;
    const folders = [...new Set(sources.map(folderOf))];
    const entries = (
      await Promise.all(
        folders.map((dir) =>
          invoke<Existing[]>('files_existing', { place: { kind: 'local' }, dir, names: sources.filter((s) => folderOf(s) === dir).map(nameOf) }).catch(() => []),
        ),
      )
    ).flat();
    await this.#copy({ key: SYSTEM, place: { kind: 'local' }, label: 'This machine', color: '', entries }, target, sources, dest);
  }

  async #copy(origin: Origin, target: Pane, sources: string[], dest: string) {
    const from = origin.place;
    const to = this.place(target);
    if (!to) return;
    const names = sources.map(nameOf);
    let mode: Taken = 'skip';
    try {
      const taken = await invoke<Existing[]>('files_existing', { place: to, dir: dest, names });
      if (taken.length) {
        // What the buttons answered; set from their callbacks, which TypeScript does not follow.
        const chosen: { answer: Taken | null } = { answer: null };
        const one = taken.length === 1;
        const first = taken[0];
        const copied = (name: string) => origin.entries.find((e) => e.name === name);
        const isDir = (t: Existing) => t.dir || !!copied(t.name)?.dir;
        // The free name of the first one, as an example, among the names the destination pane
        // shows when it shows that folder: the core finds the real ones as it copies.
        const visible = target.path === dest;
        const there = new Set(visible ? target.entries.map((e) => e.name) : taken.map((t) => t.name));
        for (const name of names) there.add(name);
        let n = 1;
        while (there.has(numbered(first.name, isDir(first), n))) n++;
        const example = numbered(first.name, isDir(first), n);
        // The facts first: the two versions of one name, or the list of the names (9.10, 9.24).
        const folderOf = (path: string) => nameOf(path) || path;
        const targetLabel = this.label(target);
        let versions: Version[] | undefined;
        if (one) {
          // The copied file as it is now, not as the pane listed it: it may have changed since.
          const path = sources[names.indexOf(first.name)];
          const folder = parentPath(path) ?? path;
          const now = await invoke<Existing[]>('files_existing', { place: from, dir: folder, names: [first.name] }).catch(() => []);
          const mine: Pick<Existing, 'dir' | 'size' | 'modified'> | undefined = now[0] ?? copied(first.name);
          const when = (seconds: number | null | undefined) => (seconds ? shortDate(seconds) : '—');
          const mark =
            first.modified && mine?.modified
              ? mine.modified > first.modified
                ? 'newer'
                : mine.modified < first.modified
                  ? 'older'
                  : 'same date'
              : undefined;
          versions = [
            { label: `In ${folderOf(dest)}`, where: `${joinPath(dest, first.name)} · ${targetLabel}`, size: isDir(first) ? '' : size(first.size), date: when(first.modified) },
            {
              label: `From ${folderOf(folder)}`,
              where: `${path} · ${origin.label}`,
              size: mine && !mine.dir ? size(mine.size) : '',
              date: when(mine?.modified),
              mark,
            },
          ];
        }
        // Then the consequences, one line each.
        const others = names.length - taken.length;
        const body = [
          'A replaced file cannot be recovered.',
          taken.some(isDir) ? 'A folder is merged: only the files of the same name inside it are replaced.' : '',
          others ? (others === 1 ? 'The other item is copied unless you cancel.' : `The ${others.toLocaleString('en-US')} other items are copied unless you cancel.`) : '',
        ]
          .filter(Boolean)
          .join('\n');
        // The name is promised only when the pane shows the folder it goes into.
        const both = !one
          ? 'Copy them under free names and keep the ones there.'
          : visible
            ? `Copy it as ${example} and keep the one there.`
            : 'Copy it under a free name and keep the one there.';
        const on = to.kind === 'remote' ? ` on ${targetLabel}` : '';
        const confirmed = await dialogs.confirm({
          title: `Replace ${one ? first.name : count(taken.length, 'item')} in ${folderOf(dest)}${on}?`,
          items: one ? undefined : taken.map((t) => ({ name: t.name, dir: isDir(t) })),
          versions,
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
        if (confirmed) chosen.answer = 'replace';
        if (!chosen.answer) return;
        mode = chosen.answer;
        // Everything is already there and skipped: nothing to do.
        if (mode === 'skip' && taken.length === names.length) return;
      }
    } catch (e) {
      toasts.err('The copy could not start', fsMessage(e));
      return;
    }
    const targetLabel = this.label(target);
    const transfer: Transfer = {
      id: nextTransfer++,
      title: names.length === 1 ? names[0] : count(names.length, 'item'),
      route: `${origin.label} → ${targetLabel}`,
      relayed: from.kind === 'remote' && to.kind === 'remote',
      state: 'counting',
      progress: { counting: true, filesTotal: 0, filesDone: 0, bytesTotal: 0, bytesDone: 0, current: '' },
      summary: null,
      error: '',
      from: { paneKey: origin.key, place: from, label: origin.label, color: origin.color },
      to: { paneKey: target.key, place: to, label: targetLabel, color: this.host(target)?.color ?? '' },
      sources,
      dest,
    };
    this.transfers.push(transfer);
    await this.#run(this.transfers.at(-1)!, mode);
  }

  async #run(t: Transfer, taken: Taken) {
    // The pace is measured from the first bytes, counting left out, and written once a second:
    // the speed does not flicker (guidelines, 9.24).
    const meter = new Meter();
    t.pace = undefined;
    t.average = undefined;
    const progress = new Channel<Progress>();
    progress.onmessage = (p) => {
      t.progress = p;
      if (t.state === 'counting' && !p.counting) t.state = 'copying';
      if (!p.counting) meter.add(performance.now(), p.bytesDone, p.filesDone);
    };
    const clock = setInterval(() => {
      if (t.state !== 'copying') return;
      const was = t.pace?.stalled;
      t.pace = meter.pace(performance.now(), t.progress.bytesTotal);
      // A copy that stalls is said once, as an operation that stopped (guidelines, 11).
      if (t.pace.stalled && !was) announcer.say(`${t.title} stalled`);
    }, 1000);
    try {
      const summary = await invoke<Summary>('transfer_start', {
        params: { id: t.id, from: t.from.place, to: t.to.place, sources: t.sources, dest: t.dest, taken },
        onProgress: progress,
      });
      t.summary = summary;
      t.state = summary.failed.length ? 'incomplete' : 'done';
      const ms = meter.elapsed(performance.now());
      if (t.state === 'done' && ms >= FIRST) t.average = { rate: t.progress.bytesDone / (ms / 1000), ms };
    } catch (e) {
      const error = e as { kind?: string };
      if (error?.kind === 'canceled') {
        t.state = 'canceled';
      } else {
        t.state = 'failed';
        t.error = isLost(e) ? `The connection to ${this.#lostOf(t)} was lost. Connect again, then retry.` : fsMessage(e);
      }
    }
    clearInterval(clock);
    t.pace = undefined;
    // The folder it went to is listed again, and what was copied becomes its selection, under the
    // new names of what was kept beside a name already there.
    const target = this.pane(t.to.paneKey);
    if (target && target.path === t.dest && this.place(target)) {
      const renamed = new Map(t.summary?.renamed ?? []);
      await this.refresh(target, t.sources.map((s) => renamed.get(nameOf(s)) ?? nameOf(s)));
    }
  }

  /** The host whose connection a transfer lost: the remote side, or between two hosts the one
   *  whose pane says so. */
  #lostOf(t: Transfer): string {
    const sides = [t.from, t.to].filter((side) => side.place.kind === 'remote');
    if (sides.length === 1) return sides[0].label;
    const lost = sides.find((side) => this.pane(side.paneKey)?.phase.step !== 'ready');
    return lost?.label ?? 'a host';
  }

  cancel(t: Transfer) {
    // A send that reads the file on the server again has not started copying: it waits again, and
    // the keyboard goes to its "Send changes", the stop button pressed being gone (guidelines, 11).
    if (this.#checking.delete(t.id)) {
      t.state = 'waiting';
      void tick().then(() => {
        if (!document.activeElement || document.activeElement === document.body) focusBack(document.querySelector<HTMLElement>(`[data-send="${t.id}"]`));
      });
      return;
    }
    void invoke('transfer_cancel', { id: t.id });
  }

  /** "Retry": the same copy, from the panes as they are now; what is already there is asked about. */
  async retry(t: Transfer) {
    // The changes of a file opened elsewhere are sent again from its copy.
    if (t.watch !== undefined) {
      t.error = '';
      t.state = 'waiting';
      return this.sendChanges(t);
    }
    const target = this.pane(t.to.paneKey);
    // Dropped from the system: copied again from where the files were.
    if (t.from.paneKey === SYSTEM) {
      this.dismiss(t);
      if (!target || !this.place(target)) {
        toasts.err('The copy could not start', `Connect ${t.to.label} first.`);
        return;
      }
      return this.#fromSystem(target, t.sources, t.dest);
    }
    const source = this.pane(t.from.paneKey);
    this.dismiss(t);
    if (!source || !target || !this.place(source) || !this.place(target)) {
      toasts.err('The copy could not start', 'Connect both panes first.');
      return;
    }
    const dir = parentPath(t.sources[0]) ?? source.path;
    const names = t.sources.map((s) => nameOf(s));
    if (dir !== source.path) await this.list(source, dir, names);
    await this.copy(source, target, names, t.dest);
  }

  dismiss(t: Transfer) {
    this.transfers = this.transfers.filter((other) => other.id !== t.id);
  }

  clearFinished() {
    // A change that waits is not finished: its row stays (guidelines, 9.24).
    this.transfers = this.transfers.filter((t) => t.state === 'counting' || t.state === 'copying' || t.state === 'waiting');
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
