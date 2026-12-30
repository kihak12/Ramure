// Terminals and tunnels that only exist in memory: the tunnels listen as soon as they start.
import type { OpenTerminals, SessionsCore } from '../../domain/sessions/ports/secondary';
import type { TunnelState } from '../../domain/sessions/model/types';

class MemoryTerminals implements OpenTerminals {
  write = async () => {};
  resize = async () => {};
  close = async () => {};
  onClosed = async () => () => {};
}

export class MemorySessions implements SessionsCore {
  readonly local = new MemoryTerminals();
  readonly remote = new MemoryTerminals();
  /** What was asked of the tunnels, in order: "start db for staging in g", "stop db in g", "close g". */
  asked: string[] = [];
  /** The tunnels that listen: "g:db". */
  listening = new Set<string>();
  /** The calls that fail, with their sentence: "start db", "stop db", "busy". */
  fails = new Map<string, string>();
  /** Whether a program runs in each local terminal; `null` when it is not known. */
  programs = new Map<number, boolean | null>();
  #hear: (state: TunnelState) => void = () => {};
  #last = 0;

  /** The core says something of a tunnel. */
  say(group: string, id: string, state: Partial<TunnelState>) {
    this.#hear({ group, id, state: 'listening', connections: 0, error: null, lastFailure: null, ...state });
  }

  #check(call: string) {
    const why = this.fails.get(call);
    if (why !== undefined) throw why;
  }

  connect: SessionsCore['connect'] = async () => ({ id: ++this.#last, fingerprint: '', knownHost: true, authMethod: 'password', connectMs: 1 });
  test: SessionsCore['test'] = async () => ({ knownHost: true, authMethod: 'password', connectMs: 1 });
  openLocal: SessionsCore['openLocal'] = async ({ cwd }) => ({ id: ++this.#last, shell: 'bash', cwd: cwd ?? '/home/me' });
  busy: SessionsCore['busy'] = async (ids) => {
    this.#check('busy');
    return ids.map((id) => this.programs.get(id) ?? null);
  };

  journalFolder: SessionsCore['journalFolder'] = async () => '/home/me/logs';
  openJournalFolder: SessionsCore['openJournalFolder'] = async () => {};
  startJournal: SessionsCore['startJournal'] = async (_key, { path }) => path;
  stopJournal: SessionsCore['stopJournal'] = async () => null;

  startTunnel: SessionsCore['startTunnel'] = async (group, owner, { id }) => {
    this.asked.push(`start ${id} for ${owner} in ${group}`);
    // The core answers later, never at once.
    await Promise.resolve();
    this.#check(`start ${id}`);
    this.listening.add(`${group}:${id}`);
    this.say(group, id, {});
  };
  stopTunnel: SessionsCore['stopTunnel'] = async (group, id) => {
    this.asked.push(`stop ${id} in ${group}`);
    this.#check(`stop ${id}`);
    this.listening.delete(`${group}:${id}`);
    this.say(group, id, { state: 'stopped' });
  };
  closeTunnels: SessionsCore['closeTunnels'] = async (group) => {
    this.asked.push(`close ${group}`);
    for (const key of this.listening) if (key.startsWith(`${group}:`)) this.listening.delete(key);
  };
  onTunnel: SessionsCore['onTunnel'] = async (run) => {
    this.#hear = run;
    return () => {};
  };
}
