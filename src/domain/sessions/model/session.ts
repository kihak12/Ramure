// The open terminals, as the use cases know them. The store of the screen holds them: what a use case
// writes in them is shown.
import type { Host, Tunnel } from '../../hosts/model/types';
import type { SessionTunnels } from './tunnels';

export interface OpenSession {
  /** `ssh`: a session on a host of the book. `local`: the shell of this machine. */
  kind: 'ssh' | 'local';
  /** The host of an SSH session, as it was when it opened. */
  host: Host;
  title: string;
  /** The id of the local terminal on the core side, while its shell runs. */
  localId?: number;
  /** The tunnels of an SSH session; a local terminal has none. */
  tunnels?: SessionTunnels;
}

export interface OpenSessions {
  sessions: OpenSession[];
  /** The host of a session as the book has it now: its tunnels follow what the form saves. */
  hostOf(session: OpenSession): Host | null;
  /** Saves a host of the book, whose sessions follow it. Answers with a sentence when it could not. */
  save(host: Host): Promise<Host | string>;
  readonly talk: TunnelTalk;
}

/** What the user is told of the tunnels, wherever they look. */
export interface TunnelTalk {
  failed(group: string, tunnel: Tunnel, why: string): void;
  /** What was said of a failure is no longer true: the tunnel started since, or stopped. */
  settled(group: string, id: string): void;
  notStopped(why: string): void;
}

/** The name of a new local terminal: "Terminal", then "Terminal 2"… the smallest free number. */
export function freeTitle(siblings: Pick<OpenSession, 'kind' | 'title'>[]): string {
  const taken = new Set(siblings.filter((s) => s.kind === 'local').map((s) => s.title));
  const title = (n: number) => (n === 1 ? 'Terminal' : `Terminal ${n}`);
  let n = 1;
  while (taken.has(title(n))) n++;
  return title(n);
}
