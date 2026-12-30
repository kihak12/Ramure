// State of the SSH module: the open terminals, remote or local, and the tunnels of the sessions.

import { ramure } from '../app/ports';
import { toasts } from '../ui/toasts.svelte';
import { book } from '../hosts/book.svelte';
import { addressOf, listenOf, type Host, type Tunnel } from '../../domain/hosts/model/types';
import { freeTitle, type OpenSession, type OpenSessions, type TunnelTalk } from '../../domain/sessions/model/session';
import { connectionsOf, noTunnels, pausedSentence, runningOf, tunnelsOf, type Carrying, type SessionTunnel } from '../../domain/sessions/model/tunnels';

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

class Ssh implements OpenSessions {
  sessions = $state<Session[]>([]);
  activeKey = $state(0);

  active = $derived(this.sessions.find((s) => s.key === this.activeKey) ?? null);

  #started = false;
  /** From now on, the sessions follow their tunnels in the core, and their host in the book. */
  start() {
    if (this.#started) return;
    this.#started = true;
    ramure.tunnels.follow(this);
    book.follow((saved) => ramure.tunnels.followHost(this, saved));
  }

  /** Opens a terminal on `host` in a new tab; in the folder `cwd` of the host, if it is given. */
  open(host: Host, cwd = '') {
    // An FTP host has no terminal (guidelines, 9.21).
    if (host.protocol === 'ftp') return;
    const user = host.user || book.defaultUser;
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
    return book.find(session.host.id);
  }

  /** The tunnels of a session: those of its host, then its own, each with its state. */
  tunnelsOf(session: Session): SessionTunnel[] {
    return tunnelsOf(session, this.hostOf(session));
  }

  /** The connections open through the tunnels of a session: closing it asks first (9.15). */
  openConnections(session: Session): number {
    return connectionsOf(this.tunnelsOf(session));
  }

  /** The sessions on a host that are not over. */
  get remote(): number {
    return this.sessions.filter((s) => s.kind === 'ssh' && s.status !== 'closed').length;
  }

  /** The tunnels that run, whatever their session. */
  get tunnelsRunning(): number {
    return runningOf(this.sessions.flatMap((session) => this.tunnelsOf(session))).length;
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

  /** "Keep on the host": the save of the host form. */
  save(host: Host): Promise<Host | string> {
    return book.save(host);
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
