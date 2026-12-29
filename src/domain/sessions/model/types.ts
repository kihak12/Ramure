// Mirror of the structures of the sessions (src-tauri/src/domain/sessions/model).

/** How a session signs in. A secret left out is the one the keyring keeps, or is asked for. */
export type Auth =
  | { kind: 'auto' }
  | { kind: 'keyFile'; path: string; passphrase: string | null }
  | { kind: 'password'; password: string | null };

/** The server to reach, and what the user answered about its fingerprint. */
export interface TestParams {
  host: string;
  port: number;
  user: string;
  auth: Auth;
  acceptFingerprint: string | null;
  rememberHost: boolean;
}

/** What the core receives to open a log, or to resume one. */
export interface JournalOpen {
  path: string;
  header: string;
  note?: string | null;
  backlog?: string | null;
}

export interface ConnectParams extends TestParams {
  cols: number;
  rows: number;
  /** Run as the session opens. */
  startupCommand: string | null;
  /** Keep the typed secret in the keyring, once it has worked. */
  rememberSecret: boolean;
  journal: JournalOpen | null;
  /** The group of its tunnels: that of the tab, which outlives a connection. */
  group: string;
}

/** A test that signed in. */
export interface Tested {
  knownHost: boolean;
  learnFailed?: string | null;
  authMethod: string;
  connectMs: number;
}

export interface LocalParams {
  cols: number;
  rows: number;
  /** The folder it starts in; `null` for the home folder. */
  cwd: string | null;
  journal: JournalOpen | null;
}

/** The shell of this machine, once started. */
export interface LocalOpened {
  id: number;
  shell: string;
  cwd: string;
  /** The log that was asked for could not be opened: why. */
  journalFailed?: string | null;
}

/** What the core says of a tunnel of a session, at every change (event `tunnel-state`). */
export interface TunnelState {
  group: string;
  id: string;
  state: 'starting' | 'listening' | 'waiting' | 'stopped' | 'failed';
  /** Open connections through it. */
  connections: number;
  /** When `failed`: why and what to do, a full sentence. */
  error: string | null;
  /** The last connection the other side refused; `at` in ms since the epoch. */
  lastFailure: { message: string; at: number } | null;
}

export interface Connected {
  id: number;
  fingerprint: string;
  knownHost: boolean;
  /** The fingerprint was to be remembered and `known_hosts` could not be written: why. */
  learnFailed?: string | null;
  authMethod: string;
  connectMs: number;
  /** The secret was to be kept and the keyring refused it: what it says. */
  keepFailed?: string | null;
  /** The log that was asked for could not be opened: why. */
  journalFailed?: string | null;
}

export interface Closed {
  id: number;
  exitStatus: number | null;
  reason: string | null;
  /** `user`: closed by the user; `exit`: ended by the server; `lost`: connection lost. */
  ending: 'user' | 'exit' | 'lost';
  /** Local terminal: the signal that stopped the shell, if it did not end by itself. */
  signal?: string | null;
}

export type SshError =
  | { kind: 'hostKeyUnknown'; fingerprint: string; algorithm: string }
  | { kind: 'hostKeyChanged'; fingerprint: string; line: number }
  /** `refused`: the passphrase tried does not unlock the key, typed or kept (and then forgotten). */
  | { kind: 'needPassphrase'; path: string; refused?: 'typed' | 'retained' | null }
  /** `refused`: the password the keyring kept was refused, and forgotten. */
  | { kind: 'needPassword'; refused: boolean }
  | { kind: 'auth'; message: string }
  | { kind: 'other'; message: string };
