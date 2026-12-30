// State of the SSH module: host book, keys, and open terminals, remote or local.

import { tick } from 'svelte';
import { ports, ramure } from '../app/ports';
import { dialogs } from '../ui/dialogs.svelte';
import { toasts } from '../ui/toasts.svelte';
import type { Carrying } from './guard';
import { secretsHeld } from '../hosts/secrets';
import { lastOfAccount, passwordOf } from '../../domain/hosts/model/account';
import { addressOf, listenOf, type Host, type ImportSource, type KeyInfo, type Tunnel } from '../../domain/hosts/model/types';
import { freeTitle, type OpenSession, type OpenSessions, type TunnelTalk } from '../../domain/sessions/model/session';
import { connectionsOf, noTunnels, pausedSentence, tunnelsOf, type SessionTunnel } from '../../domain/sessions/model/tunnels';
import { focusWithRing } from '../ui/focus';

/** PuTTY keeps its sessions in the registry on Windows, in files on Linux. */
const onWindows = typeof navigator !== 'undefined' && /Windows/.test(navigator.userAgent);

/** The file picker of each source: its title and the kind of file. */
const PICKER: Record<ImportSource, { title: string; name: string; extensions: string[] }> = {
  ramure: { title: 'Choose a file of hosts', name: 'Hosts of Ramure', extensions: ['json'] },
  filezilla: { title: 'Choose a FileZilla export', name: 'FileZilla export', extensions: ['xml'] },
  putty: { title: 'Choose an export of the sessions of PuTTY', name: 'Registry export', extensions: ['reg'] },
};

export interface Session extends OpenSession {
  /** Id of the tab (not the same as that of the connection on the Rust side). */
  key: number;
  /** Starting folder: of a local terminal, the home folder if it is empty; of a session on a host,
   *  the folder a `cd` takes it to once its shell is ready, none if it is empty (guidelines, 9.24). */
  cwd: string;
  status: 'connecting' | 'reconnecting' | 'connected' | 'closed';
  /** The search bar of the terminal is open. */
  searching: boolean;
  /** Counts the requests to open it: each one gives the focus back to the field, even with the bar open. */
  searchAsk: number;
  /** The log of the tab: its file, whether it records, whether it was opened already, and whether
   *  it can resume (after a lost connection, not after a normal end: one session, one file).
   *  It stays after it stops: the header says "log saved" and where it is. */
  journal?: { path: string; header: string; live: boolean; opened: boolean; resumable: boolean } | null;
  /** The log was stopped by hand: a reconnection does not resume it, even for a host that
   *  records every session. */
  journalStopped?: boolean;
  /** Counts the requests to toggle the log that come from the palette or a shortcut. */
  journalAsk?: number;
  /** What the core says of an open local terminal: its shell and its starting folder. */
  opened?: { shell: string; cwd: string };
}

/** The state of a session in words: the dot of a tab or of a header never says it by its color alone. */
export const STATUS: Record<Session['status'], string> = {
  connecting: 'Connecting',
  reconnecting: 'Reconnecting',
  connected: 'Connected',
  closed: 'Session ended',
};

/** The host of a local terminal: it has none, this one only fills the field. */
const LOCAL_HOST: Host = {
  id: '',
  alias: '',
  hostname: '',
  port: 0,
  user: '',
  protocol: 'ssh',
  encryption: 'explicit',
  auth: 'auto',
  keyPath: '',
  group: '',
  tags: [],
  color: '',
  startupCommand: '',
  defaultFolder: '',
  proxyJump: false,
  logSessions: false,
  tunnels: [],
  updatedAt: 0,
};

/** Ids of the terminal tabs, shared by the SSH module and the terminals of the repositories. */
let nextKey = 1;

/** A local terminal that starts in `cwd` (the home folder if it is empty), among `siblings`. */
export function localSession(cwd: string, siblings: Session[]): Session {
  return {
    key: nextKey++,
    kind: 'local',
    cwd,
    host: LOCAL_HOST,
    title: freeTitle(siblings),
    status: 'connecting',
    searching: false,
    searchAsk: 0,
  };
}

const message = (e: unknown) => (typeof e === 'string' ? e : e instanceof Error ? e.message : String(e));

class Ssh implements OpenSessions {
  hosts = $state.raw<Host[]>([]);
  keys = $state.raw<KeyInfo[]>([]);
  /** User of the machine, offered when a host does not give one. */
  defaultUser = $state('');
  loaded = $state(false);

  sessions = $state<Session[]>([]);
  activeKey = $state(0);

  /** Host being edited; the form opens when there is one. */
  editing = $state.raw<Host | null>(null);
  /** The pane of the Files module whose "Add host…" opened the form: "Save and connect" opens the
   *  host there (guidelines, 9.24). Null: the form was opened from the book. */
  editingFor = $state<number | null>(null);
  showKeys = $state(false);
  /** The dialog that exports to ~/.ssh/config: for the whole book, for one host (its id), or closed. */
  exporting = $state<'all' | string | null>(null);
  /** The file of hosts whose import is previewed (guidelines, 9.15). */
  importing = $state<{ source: ImportSource; path: string } | null>(null);
  /** The hosts written to a file of Ramure: all, or one host by its id. */
  exportingFile = $state<'all' | string | null>(null);

  active = $derived(this.sessions.find((s) => s.key === this.activeKey) ?? null);
  groups = $derived([...new Set(this.hosts.map((h) => h.group).filter(Boolean))]);

  async load() {
    this.#followTunnels();
    try {
      this.hosts = await ports.hosts.list();
    } catch (e) {
      toasts.err('The hosts could not be loaded', message(e));
    }
    try {
      this.defaultUser = await ports.hosts.defaultUser();
    } catch {
      /* the user will be typed in the form */
    }
    await this.loadKeys();
    this.loaded = true;
  }

  async loadKeys() {
    try {
      this.keys = await ports.hosts.keys();
    } catch {
      this.keys = [];
    }
  }

  /** The saved host, or what kept it from being saved: the form says it itself, since a
   *  notification would stay under its veil (guidelines, 9.11). */
  async save(host: Host): Promise<Host | string> {
    try {
      const saved = await ports.hosts.save(host);
      this.hosts = await ports.hosts.list();
      ramure.tunnels.followHost(this, saved);
      return saved;
    } catch (e) {
      return `The host could not be saved: ${message(e)}`;
    }
  }

  /** True if the host was deleted. `failed`: who to tell the failure to, instead of a notification. */
  async remove(host: Host, failed?: (text: string) => void): Promise<boolean> {
    try {
      await ports.hosts.delete(host.id);
      this.hosts = this.hosts.filter((h) => h.id !== host.id);
      toasts.ok('Host deleted', host.alias);
      return true;
    } catch (e) {
      if (failed) failed(`The host could not be deleted: ${message(e)}`);
      else toasts.err('The host could not be deleted', message(e));
      return false;
    }
  }

  /**
   * Asks for confirmation, then deletes the host: from the right-click on its row, or from the
   * form itself. True if it was deleted.
   */
  async removeAsked(host: Host, failed?: (text: string) => void): Promise<boolean> {
    // The password kept for this account goes with its last host: the confirmation says so.
    const goes = host.auth === 'password' && lastOfAccount(host, this.hosts, this.defaultUser);
    const [kept] = goes ? await secretsHeld([passwordOf(host, this.defaultUser)]) : [false];
    const confirmed = await dialogs.confirm({
      title: `Delete ${host.alias}?`,
      body: `${
        kept
          ? 'The host is deleted, and the password the system keyring keeps for this account is forgotten: neither can be recovered.'
          : 'The host is deleted and cannot be recovered.'
      } ${host.protocol === 'ftp' ? 'The server and its files are left untouched.' : 'The server, its keys and ~/.ssh/config are left untouched.'}`,
      confirmLabel: 'Delete',
      danger: true,
    });
    return confirmed && (await this.remove(host, failed));
  }

  /**
   * After a deletion, the row of the host is gone, and with it what had the focus: it goes to the
   * filter of the book, which is always there, even with no hosts (guidelines, section 9.21). To be
   * called once the dialogs are closed: as it closes, a dialog gives the focus back to what had it
   * before.
   */
  /** The filter of the book takes the keyboard; `ring`: from a key, with its ring (guidelines, 11). */
  async focusBook(ring = false) {
    await tick();
    const filter = document.querySelector<HTMLElement>('.book input[type="search"]');
    if (ring) focusWithRing(filter);
    else filter?.focus();
  }

  /** "From a Ramure file…", "From FileZilla…", "From PuTTY…": the file picker, then the preview of the import. */
  async pickImport(source: ImportSource) {
    let path: string | null;
    const picker = PICKER[source];
    try {
      // On Linux, PuTTY keeps a file per session in ~/.putty/sessions: the folder is chosen.
      const folder = source === 'putty' && !onWindows;
      const home = folder ? await ports.desktop.homeFolder().catch(() => '') : '';
      path = folder
        ? await ports.picker.folder({ title: 'Choose the folder of the sessions of PuTTY', startIn: home ? `${home}/.putty/sessions` : undefined })
        : await ports.picker.file({ title: picker.title, kind: { name: picker.name, extensions: picker.extensions } });
    } catch (e) {
      toasts.err('The file picker could not open', message(e));
      return;
    }
    if (path) this.importing = { source, path };
  }

  async importConfig() {
    try {
      const report = await ports.hosts.importConfig();
      this.hosts = await ports.hosts.list();
      const added = report.added ? `${report.added} host${report.added === 1 ? '' : 's'} imported` : 'No new hosts';
      toasts.ok(added, report.skipped ? `${report.skipped} already listed.` : '');
    } catch (e) {
      toasts.err('~/.ssh/config could not be imported', message(e));
    }
  }

  /** Opens a terminal on `host` in a new tab; in the folder `cwd` of the host, if it is given. */
  open(host: Host, cwd = '') {
    // An FTP host has no terminal (guidelines, 9.21).
    if (host.protocol === 'ftp') return;
    const user = host.user || this.defaultUser;
    const session: Session = {
      key: nextKey++,
      kind: 'ssh',
      cwd,
      host: { ...host, user },
      title: host.alias || addressOf(user, host.hostname),
      status: 'connecting',
      searching: false,
      searchAsk: 0,
      tunnels: noTunnels(crypto.randomUUID()),
    };
    this.sessions.push(session);
    this.activeKey = session.key;
  }

  /** Opens a local terminal in a new tab: "Terminal", then "Terminal 2"… the smallest free number. */
  openLocal(cwd = '') {
    const session = localSession(cwd, this.sessions);
    this.sessions.push(session);
    this.activeKey = session.key;
  }

  close(key: number) {
    const at = this.sessions.findIndex((s) => s.key === key);
    if (at < 0) return;
    this.sessions.splice(at, 1);
    if (this.activeKey === key) this.activeKey = this.sessions[Math.min(at, this.sessions.length - 1)]?.key ?? 0;
  }

  // --- Tunnels (guidelines, 9.15, "Tunnels") ---------------------------------------------------

  /** The host of a session as the book has it now: its tunnels follow what the form saves. */
  hostOf(session: OpenSession): Host | null {
    return this.hosts.find((h) => h.id === session.host.id) ?? null;
  }

  /** The tunnels of a session: those of its host, then its own, each with its state. */
  tunnelsOf(session: Session): SessionTunnel[] {
    return tunnelsOf(session, this.hostOf(session));
  }

  /** The connections open through the tunnels of a session: closing it asks first (9.15). */
  openConnections(session: Session): number {
    return connectionsOf(this.tunnelsOf(session));
  }

  /** The sessions whose tunnels carry open connections: quitting says them, once for all. */
  carrying(): Carrying[] {
    return this.sessions.flatMap((session) => {
      const connections = this.openConnections(session);
      return connections ? [{ title: session.title, connections }] : [];
    });
  }

  /** "2 tunnels are paused. Connections in progress are cut.", for the panel of a lost connection;
   *  empty when no tunnel was running. */
  tunnelsPaused(session: Session): string {
    return pausedSentence(this.tunnelsOf(session));
  }

  tunnelsStart(session: Session) {
    ramure.tunnels.startAll(this, session);
  }

  /** The session is over; `resumable`: "Reconnect" brings the same one back. */
  tunnelsClose(session: Session, resumable = false) {
    ramure.tunnels.closeAll(session, resumable);
  }

  /** "Start", "Retry". */
  tunnelStart(session: Session, tunnel: Tunnel) {
    return ramure.tunnels.start(this, session, tunnel);
  }

  tunnelStop(session: Session, id: string) {
    return ramure.tunnels.stop(this, session, id);
  }

  tunnelRemove(session: Session, id: string) {
    return ramure.tunnels.remove(this, session, id);
  }

  /** "Add tunnel" in the strip. `keep`: it is saved on the host too, through the save of the host
   *  form. What kept it from being saved, or null. */
  tunnelAdd(session: Session, tunnel: Tunnel, keep: boolean): Promise<string | null> {
    return ramure.tunnels.add(this, session, tunnel, keep);
  }

  /** "Apply" on a tunnel of the session edited in the strip; `keep` and the answer as above. */
  tunnelUpdate(session: Session, tunnel: Tunnel, keep: boolean): Promise<string | null> {
    return ramure.tunnels.change(this, session, tunnel, keep);
  }

  #following = false;
  #followTunnels() {
    if (this.#following) return;
    this.#following = true;
    ramure.tunnels.follow(this);
  }

  /** The error notification of each tunnel that could not start, by group and tunnel: it goes away
   *  once the tunnel starts or stops (guidelines, 9.15). */
  #failures = new Map<string, number>();

  /** A start that fails is said in a notification too, since the user may be looking at the terminal
   *  (guidelines, 9.15). */
  readonly talk: TunnelTalk = {
    failed: (group, tunnel, why) => void this.#failures.set(`${group}:${tunnel.id}`, toasts.err(`Tunnel ${listenOf(tunnel)} could not start`, why)),
    settled: (group, id) => {
      const toast = this.#failures.get(`${group}:${id}`);
      if (toast === undefined) return;
      this.#failures.delete(`${group}:${id}`);
      toasts.dismiss(toast);
    },
    notStopped: (why) => void toasts.err('The tunnel could not be stopped', why),
  };
}

export const ssh = new Ssh();
