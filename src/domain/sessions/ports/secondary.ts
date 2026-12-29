// What the interface needs from the terminals, their logs and the tunnels, which the core runs.
import type { Tunnel } from '../../hosts/model/types';
import type { Closed, ConnectParams, Connected, JournalOpen, LocalOpened, LocalParams, TestParams, Tested, TunnelState } from '../model/types';

/** The open terminals of one kind: those of this machine, or those of the servers. */
export interface OpenTerminals {
  write(id: number, data: string): Promise<void>;
  resize(id: number, cols: number, rows: number): Promise<void>;
  close(id: number): Promise<void>;
  /** A terminal ended. Resolves once it listens, with how to stop. */
  onClosed(run: (closed: Closed) => void): Promise<() => void>;
}

/** Where nothing else is said, a call that fails rejects with a sentence for the user. */
export interface SessionsCore {
  readonly local: OpenTerminals;
  readonly remote: OpenTerminals;

  /** Opens a terminal on a server; `ondata` receives what it writes. Rejects with an `SshError`. */
  connect(params: ConnectParams, ondata: (chunk: Uint8Array) => void): Promise<Connected>;
  /** Signs in and leaves. Rejects with an `SshError`. */
  test(params: TestParams): Promise<Tested>;
  /** Starts the shell of this machine. */
  openLocal(params: LocalParams, ondata: (chunk: Uint8Array) => void): Promise<LocalOpened>;
  /** For each local terminal, in order: whether a program runs in it; `null` when it is not known. */
  busy(ids: number[]): Promise<(boolean | null)[]>;

  // --- The logs (guidelines, 9.15, "The log of a session")

  /** The folder of the logs when none is chosen. */
  journalFolder(): Promise<string | null>;
  openJournalFolder(path: string): Promise<void>;
  /** Starts the log of the session `key`; answers with the path of its file. */
  startJournal(key: string, open: JournalOpen): Promise<string>;
  stopJournal(key: string): Promise<string | null>;

  // --- The tunnels (guidelines, 9.15, "Tunnels")

  /** Starts a tunnel in the group of a tab; `owner`: the host, as the messages name it. */
  startTunnel(group: string, owner: string, tunnel: Tunnel): Promise<void>;
  stopTunnel(group: string, id: string): Promise<void>;
  closeTunnels(group: string): Promise<void>;
  /** A tunnel changed. Resolves once it listens, with how to stop. */
  onTunnel(run: (state: TunnelState) => void): Promise<() => void>;
}
