// What can be asked of the open terminals.
import type { Host, Tunnel } from '../../hosts/model/types';
import type { OpenSession, OpenSessions } from '../model/session';

/** The tunnels of the SSH sessions (guidelines, 9.15, "Tunnels"). How each one goes is written in its
 *  session. */
export interface RunTunnels {
  /** From now on, what the core says of the tunnels is written in their sessions. */
  follow(open: OpenSessions): void;
  /** The first connection of a session has opened: its tunnels start, those of the host that start
   *  with the session and its own, except those the user stopped. */
  startAll(open: OpenSessions, session: OpenSession): void;
  /** The session is over: its tunnels stop and their ports are freed. `resumable`: the connection was
   *  lost, and "Reconnect" brings the same session back, with its own tunnels and those the user
   *  stopped; otherwise the next one starts afresh. */
  closeAll(session: OpenSession, resumable: boolean): void;

  /** Starts a tunnel, or starts it again. */
  start(open: OpenSessions, session: OpenSession, tunnel: Tunnel): Promise<void>;
  /** The tunnel frees its port, and stays stopped when the session comes back. */
  stop(open: OpenSessions, session: OpenSession, id: string): Promise<void>;
  /** The tunnel stops, and leaves the session. */
  remove(open: OpenSessions, session: OpenSession, id: string): Promise<void>;
  /** Adds a tunnel, which starts at once. `keep`: it is saved on the host too. Answers with what kept
   *  it from being saved, or null. */
  add(open: OpenSessions, session: OpenSession, tunnel: Tunnel, keep: boolean): Promise<string | null>;
  /** Changes a tunnel of the session: it starts again if what it listens on or reaches changed, unless
   *  it is stopped. `keep`: it moves to the host. Answers as `add` does. */
  change(open: OpenSessions, session: OpenSession, tunnel: Tunnel, keep: boolean): Promise<string | null>;
  /** A host was saved: its open sessions follow it. A tunnel removed from it stops, a changed one
   *  starts again, a new one that starts with the session starts. */
  followHost(open: OpenSessions, host: Host): void;
}

export interface RunLocalTerminals {
  /** What closing these terminals would stop. `programs`: those where a program runs, other than the
   *  shell. `unknown`: those whose shell runs with no way to know more. */
  running(sessions: Pick<OpenSession, 'kind' | 'localId'>[]): Promise<{ programs: number; unknown: number }>;
}
