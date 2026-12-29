// Mirror of the structures of the sessions (src-tauri/src/domain/sessions/model).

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
