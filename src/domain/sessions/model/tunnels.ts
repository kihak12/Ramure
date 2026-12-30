// The tunnels of a session (guidelines, 9.15, "Tunnels").
import { count, type Host, type Tunnel } from '../../hosts/model/types.ts';
import type { OpenSession } from './session';
import type { TunnelState } from './types';

/** What the core last said of a tunnel of the session. */
export type TunnelRuntime = Omit<TunnelState, 'group' | 'id'>;

/** The tunnels of a session belong to a group of the core, which outlives a connection: a lost
 *  connection keeps their ports, and they start again when it comes back. */
export interface SessionTunnels {
  /** The key of the group in the core: the same across the reconnections of a lost connection. */
  group: string;
  /** The group holds tunnels in the core: from the first connection until the session is over. */
  live: boolean;
  /** Tunnels added during the session and not kept on the host: they live as long as it does. */
  own: Tunnel[];
  /** Ids of the tunnels the user stopped: when the session comes back, they stay stopped. */
  stopped: string[];
  /** What the core says of each tunnel, by id (event `tunnel-state`). */
  states: Record<string, TunnelRuntime>;
  /** The definition each tunnel was started with, by id: a change of the host restarts it. */
  running: Record<string, Tunnel>;
  /** The strip of the tunnels is shown. */
  shown: boolean;
}

/** A tunnel of a session, as the strip lists it: `own` for one added during the session. */
export interface SessionTunnel {
  tunnel: Tunnel;
  own: boolean;
  state: TunnelRuntime;
}

export const noTunnels = (group: string): SessionTunnels => ({ group, live: false, own: [], stopped: [], states: {}, running: {}, shown: false });

export const IDLE: TunnelRuntime = { state: 'stopped', connections: 0, error: null, lastFailure: null };

/** Whether a tunnel has to start again: what it listens on or reaches changed, not its name, nor its
 *  start with the session. */
export function changed(before: Tunnel, now: Tunnel): boolean {
  const shape = (t: Tunnel) => JSON.stringify([t.kind, t.listenPort, t.targetHost, t.targetPort, t.bindAny]);
  return shape(before) !== shape(now);
}

/** The tunnels of a session: those of its host, then its own, each with its state. `host`: as the book
 *  has it now, if it is still there. */
export function tunnelsOf(session: OpenSession, host: Host | null): SessionTunnel[] {
  const t = session.tunnels;
  if (!t) return [];
  const kept = (host ?? session.host).tunnels ?? [];
  const ids = new Set(kept.map((tunnel) => tunnel.id));
  return [
    ...kept.map((tunnel) => ({ tunnel, own: false })),
    ...t.own.filter((tunnel) => !ids.has(tunnel.id)).map((tunnel) => ({ tunnel, own: true })),
  ].map((row) => ({ ...row, state: t.states[row.tunnel.id] ?? IDLE }));
}

/** The connections open through these tunnels. */
export const connectionsOf = (rows: SessionTunnel[]) => rows.reduce((n, row) => n + row.state.connections, 0);

/** Those that run, or will as soon as they can. */
export const runningOf = (rows: SessionTunnel[]) => rows.filter((row) => ['starting', 'listening', 'waiting'].includes(row.state.state));

/** "2 tunnels are paused. Connections in progress are cut.", for the panel of a lost connection;
 *  empty when no tunnel was running. */
export function pausedSentence(rows: SessionTunnel[]): string {
  const paused = runningOf(rows).length;
  if (!paused) return '';
  return `${count(paused, 'tunnel')} ${paused === 1 ? 'is' : 'are'} paused. Connections in progress are cut.`;
}

/** An SSH session whose tunnels carry open connections, and their number (guidelines, 9.15). */
export interface Carrying {
  title: string;
  connections: number;
}

/** "3 connections are open through the tunnels of web-staging. They will be cut." */
export function connectionsCut(connections: number, of: string): string {
  return connections === 1
    ? `A connection is open through the tunnels of ${of}. It will be cut.`
    : `${connections} connections are open through the tunnels of ${of}. They will be cut.`;
}
