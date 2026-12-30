// Runs the tunnels of the SSH sessions (guidelines, 9.15, "Tunnels").
import type { Host, Tunnel } from '../../hosts/model/types';
import type { Ids } from '../../shared/ports/secondary';
import type { OpenSession, OpenSessions } from '../model/session';
import { changed, IDLE, tunnelsOf } from '../model/tunnels.ts';
import type { TunnelState } from '../model/types';
import type { RunTunnels } from '../ports/primary';
import type { SessionsCore } from '../ports/secondary';

const text = (e: unknown) => (e instanceof Error ? e.message : String(e));

export class Tunnels implements RunTunnels {
  #sessions: SessionsCore;
  #ids: Ids;

  constructor(sessions: SessionsCore, ids: Ids) {
    this.#sessions = sessions;
    this.#ids = ids;
  }

  follow(open: OpenSessions) {
    void this.#sessions.onTunnel((said) => {
      const session = open.sessions.find((s) => s.tunnels?.group === said.group);
      if (session) this.#said(open, session, said);
    });
  }

  /** What the core says of a tunnel. */
  #said(open: OpenSessions, session: OpenSession, said: TunnelState) {
    const t = session.tunnels;
    if (!t || said.group !== t.group) return;
    const before = t.states[said.id];
    // A tunnel that was stopped or removed meanwhile: the core is late, the interface is right.
    if (!t.running[said.id] && (said.state !== 'stopped' || !before)) return;
    t.states[said.id] = { state: said.state, connections: said.connections, error: said.error, lastFailure: said.lastFailure };
    if (said.state !== 'failed') open.talk.settled(said.group, said.id);
    else if (before?.state !== 'failed') open.talk.failed(said.group, t.running[said.id], said.error ?? '');
  }

  startAll(open: OpenSessions, session: OpenSession) {
    const t = session.tunnels;
    if (!t || t.live) return;
    t.live = true;
    for (const { tunnel, own } of tunnelsOf(session, open.hostOf(session))) {
      if ((own || tunnel.autostart) && !t.stopped.includes(tunnel.id)) void this.start(open, session, tunnel);
    }
  }

  closeAll(session: OpenSession, resumable: boolean) {
    const t = session.tunnels;
    if (!t) return;
    if (t.live) void this.#sessions.closeTunnels(t.group).catch(() => {});
    // A new key: what the core still says of the old group no longer reaches this session.
    t.group = this.#ids.unique();
    t.live = false;
    t.states = {};
    t.running = {};
    if (!resumable) {
      t.own = [];
      t.stopped = [];
    }
  }

  async start(open: OpenSessions, session: OpenSession, tunnel: Tunnel) {
    const t = session.tunnels;
    if (!t) return;
    const { group } = t;
    open.talk.settled(group, tunnel.id);
    t.stopped = t.stopped.filter((id) => id !== tunnel.id);
    t.running[tunnel.id] = { ...tunnel };
    // "Starting…" at once; a failure that follows is then a new one, and is said again.
    t.states[tunnel.id] = { ...IDLE, state: 'starting', lastFailure: t.states[tunnel.id]?.lastFailure ?? null };
    try {
      await this.#sessions.startTunnel(group, session.host.alias || session.host.hostname, { ...tunnel });
    } catch (e) {
      this.#said(open, session, { group, id: tunnel.id, state: 'failed', connections: 0, error: text(e), lastFailure: null });
    }
  }

  async stop(open: OpenSessions, session: OpenSession, id: string) {
    const t = session.tunnels;
    if (!t) return;
    if (!t.stopped.includes(id)) t.stopped = [...t.stopped, id];
    open.talk.settled(t.group, id);
    delete t.running[id];
    if (t.states[id]) t.states[id] = { ...t.states[id], state: 'stopped', connections: 0, error: null };
    if (!t.live) return;
    try {
      await this.#sessions.stopTunnel(t.group, id);
    } catch (e) {
      open.talk.notStopped(text(e));
    }
  }

  async remove(open: OpenSessions, session: OpenSession, id: string) {
    const t = session.tunnels;
    if (!t) return;
    t.own = t.own.filter((tunnel) => tunnel.id !== id);
    await this.#drop(open, session, id);
  }

  /** The tunnel leaves the session at once; the core frees its port meanwhile. */
  #drop(open: OpenSessions, session: OpenSession, id: string) {
    const stopping = this.stop(open, session, id);
    const t = session.tunnels!;
    t.stopped = t.stopped.filter((other) => other !== id);
    delete t.states[id];
    return stopping;
  }

  async add(open: OpenSessions, session: OpenSession, tunnel: Tunnel, keep: boolean) {
    const t = session.tunnels;
    if (!t) return null;
    const host = keep ? open.hostOf(session) : null;
    if (host) {
      const why = await this.#keep(open, host, tunnel);
      if (why !== null) return why;
    } else {
      t.own = [...t.own, tunnel];
    }
    // Saving may have started it already, if the session is connected.
    if (t.live && !t.running[tunnel.id]) void this.start(open, session, tunnel);
    return null;
  }

  async change(open: OpenSessions, session: OpenSession, tunnel: Tunnel, keep: boolean) {
    const t = session.tunnels;
    if (!t) return null;
    const host = keep ? open.hostOf(session) : null;
    // The sessions of the host follow it: the tunnel leaves the session's own, and starts again if it
    // changed.
    if (host) return this.#keep(open, host, tunnel);
    t.own = t.own.map((other) => (other.id === tunnel.id ? tunnel : other));
    const before = t.running[tunnel.id];
    if (t.live && before && changed(before, tunnel)) void this.start(open, session, tunnel);
    return null;
  }

  async #keep(open: OpenSessions, host: Host, tunnel: Tunnel) {
    const saved = await open.save({ ...host, tunnels: [...(host.tunnels ?? []), tunnel] });
    return typeof saved === 'string' ? saved : null;
  }

  followHost(open: OpenSessions, host: Host) {
    for (const session of open.sessions) {
      const t = session.tunnels;
      if (!t?.live || session.host.id !== host.id) continue;
      const kept = host.tunnels ?? [];
      const ids = new Set([...kept, ...t.own].map((tunnel) => tunnel.id));
      for (const id of Object.keys(t.running)) if (!ids.has(id)) void this.#drop(open, session, id);
      // A tunnel kept on the host leaves the session's own.
      t.own = t.own.filter((tunnel) => !kept.some((k) => k.id === tunnel.id));
      for (const tunnel of kept) {
        const before = t.running[tunnel.id];
        const starts = before ? changed(before, tunnel) : tunnel.autostart && !t.stopped.includes(tunnel.id) && !t.states[tunnel.id];
        if (starts) void this.start(open, session, tunnel);
      }
    }
  }
}
