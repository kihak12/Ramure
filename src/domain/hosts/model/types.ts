// Mirror of the structures of the host book (src-tauri/src/domain/hosts/model).

/** SSH: `auto`, `keyFile` or `password`; FTP: `password` or `anonymous`. */
export type AuthKind = 'auto' | 'keyFile' | 'password' | 'anonymous';

/** `ssh`, or `ftp` for a host that has no SSH: no terminal, its files only (guidelines, 9.21). */
export type Protocol = 'ssh' | 'ftp';

/** How an FTP host is protected: TLS on port 21, TLS from the start on 990, or none. */
export type Encryption = 'explicit' | 'implicit' | 'none';

/** The usual port of a protocol (guidelines, 9.21). */
export const usualPort = (protocol: Protocol, encryption: Encryption) => (protocol === 'ssh' ? 22 : encryption === 'implicit' ? 990 : 21);

/** A host of the book (src-tauri/src/domain/hosts/model/host.rs). */
export interface Host {
  /** Empty for a host that is not saved yet. */
  id: string;
  alias: string;
  hostname: string;
  port: number;
  user: string;
  protocol: Protocol;
  /** For FTP only. */
  encryption: Encryption;
  auth: AuthKind;
  keyPath: string;
  group: string;
  tags: string[];
  /** Index in the palette of the lanes (`0` to `7`), or empty. */
  color: string;
  startupCommand: string;
  /** Where a pane of the Files module opens this host when it chooses it; empty for the home
   *  folder (guidelines, 9.21 and 9.24). */
  defaultFolder: string;
  proxyJump: boolean;
  /** Every session of this host records its log (guidelines, 9.15, "The log of a session"). */
  logSessions: boolean;
  /** The tunnels that start with each session of this host (guidelines, 9.15, "Tunnels"). */
  tunnels: Tunnel[];
  updatedAt: number;
}

export type TunnelKind = 'local' | 'remote' | 'socks';

/** A tunnel, kept on a host or added during a session (src-tauri/src/domain/hosts/model/host.rs). */
export interface Tunnel {
  /** Random, made by the interface. */
  id: string;
  /** Optional: empty for none. */
  name: string;
  kind: TunnelKind;
  /** Where it listens: this machine for `local` and `socks`, the server for `remote`. */
  listenPort: number;
  /** As the other side sees it: the server for `local`, this machine for `remote`; empty for `socks`. */
  targetHost: string;
  /** 0 for `socks`. */
  targetPort: number;
  /** "Let other machines connect": every interface, not localhost only. */
  bindAny: boolean;
  /** "Start with the session". */
  autostart: boolean;
}

/** The kinds of tunnel, named with the words and the flag of `ssh` (guidelines, 9.15). */
export const TUNNEL_KINDS: Record<TunnelKind, string> = {
  local: 'Local forward (-L)',
  remote: 'Remote forward (-R)',
  socks: 'SOCKS proxy (-D)',
};

/** The kind without its flag, before the summary in the host form (guidelines, 9.21). */
export const TUNNEL_KIND_SHORT: Record<TunnelKind, string> = {
  local: 'Local forward',
  remote: 'Remote forward',
  socks: 'SOCKS proxy',
};

/** Where a tunnel listens, as its summary says it: `localhost:5433`, `server:8080`. */
export const listenOf = (t: Tunnel) => `${t.kind === 'remote' ? 'server' : 'localhost'}:${t.listenPort}`;

/** The summary of a tunnel: `localhost:5433 → localhost:5432`, `server:8080 → localhost:3000`,
 *  `localhost:1080 (SOCKS)` (guidelines, 9.15). */
export function tunnelSummary(t: Tunnel): string {
  return t.kind === 'socks' ? `${listenOf(t)} (SOCKS)` : `${listenOf(t)} → ${t.targetHost}:${t.targetPort}`;
}

/** What a row shows of a tunnel: its name, or its summary when it has none. */
export const tunnelLabel = (t: Tunnel) => t.name.trim() || tunnelSummary(t);

/** The address to give a program, on the side where the tunnel listens: `localhost:5433`. */
export const tunnelAddress = (t: Tunnel) => `localhost:${t.listenPort}`;

/** A piece of the sentence of a tunnel; `code`: an address, in the code font (guidelines, 9.21). */
export interface Words {
  text: string;
  code?: boolean;
}

/** The tunnel in words, since `localhost` is the server's in a local forward and this machine's in
 *  a remote one (guidelines, 9.21). */
export function tunnelSentence(t: Tunnel): Words[] {
  const target = `${t.targetHost}:${t.targetPort}`;
  if (t.kind === 'local') {
    return [{ text: 'Connections to ' }, { text: `localhost:${t.listenPort}`, code: true }, { text: ' on this machine reach ' }, { text: target, code: true }, { text: ' as the server sees it.' }];
  }
  if (t.kind === 'remote') {
    return [{ text: `Connections to port ${t.listenPort} on the server reach ` }, { text: target, code: true }, { text: ' on this machine.' }];
  }
  return [{ text: 'Programs set to use the SOCKS5 proxy ' }, { text: `localhost:${t.listenPort}`, code: true }, { text: ' go out through this server.' }];
}

/** The same sentence as plain text, for a tooltip. */
export const tunnelWords = (t: Tunnel) => tunnelSentence(t).map((w) => w.text).join('');

/** The tooltip of a tunnel row: its name, if it has one, then the sentence (guidelines, section 9.15). */
export const tunnelTitle = (t: Tunnel) => (t.name ? `${t.name}: ` : '') + tunnelWords(t);

/** The machine a tunnel listens on: two tunnels on the same machine cannot share a port. */
export const listensHere = (t: Pick<Tunnel, 'kind'>) => t.kind !== 'remote';

/** Two tunnels that would listen on the same port of the same machine. */
export const samePort = (a: Pick<Tunnel, 'kind' | 'listenPort'>, b: Pick<Tunnel, 'kind' | 'listenPort'>) =>
  listensHere(a) === listensHere(b) && a.listenPort === b.listenPort;

/** Plural that agrees with its number: "1 tunnel", "2 tunnels" (guidelines, 12). */
export const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

export interface KeyInfo {
  name: string;
  path: string;
  public: string;
  algorithm: string;
  fingerprint: string;
  comment: string;
  encrypted: boolean;
}

/** The texts of a host that a filter searches (guidelines, 9.3): its name, its address as it is
 *  shown, `deploy@web1.example.com:2222`, which holds its user, `defaultUser` when it has none, and
 *  its port; its group and its tags. */
export const hostTexts = (h: Host, defaultUser: string) => [h.alias, hostAddress(h, defaultUser), h.group, ...h.tags];

/** The address of a host, as it is shown: `deploy@vps.example.net:2222`. Without a user, the
 *  address alone, never an "@" on its own; the port, if it is given and is not 22 (guidelines, 9.21). */
export function addressOf(user: string, hostname: string, port = 22): string {
  return `${user ? `${user}@` : ''}${hostname}${port && port !== 22 ? `:${port}` : ''}`;
}

/** The address of a host of the book as it is shown (guidelines, 9.21): that of `addressOf` for
 *  SSH, `defaultUser` standing for an empty user; for FTP, its protocol first,
 *  `ftps://u123@ftp.example.com`, `ftp://…` in clear, the port only when it is not the usual one. */
export function hostAddress(h: Pick<Host, 'protocol' | 'encryption' | 'auth' | 'user' | 'hostname' | 'port'>, defaultUser: string): string {
  if (h.protocol !== 'ftp') return addressOf(h.user || defaultUser, h.hostname, h.port);
  const usual = usualPort('ftp', h.encryption);
  const user = h.auth === 'anonymous' ? '' : h.user;
  const port = h.port && h.port !== usual ? `:${h.port}` : '';
  return `${h.encryption === 'none' ? 'ftp' : 'ftps'}://${user ? `${user}@` : ''}${h.hostname}${port}`;
}

/** An FTP host: no terminal opens on it (guidelines, 9.21). */
export const isFtp = (h: Pick<Host, 'protocol'> | null | undefined) => h?.protocol === 'ftp';

export const emptyHost = (): Host => ({
  id: '',
  alias: '',
  hostname: '',
  port: 22,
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
});

/** A secret, named by what it belongs to: an account on a server, or a key. */
export type SecretRef =
  | { kind: 'password'; user: string; host: string; port: number }
  /** `tls`: FTPS; a password of plain FTP is kept apart (guidelines, 9.15). */
  | { kind: 'ftpPassword'; user: string; host: string; port: number; tls: boolean }
  | { kind: 'passphrase'; path: string };

// --- Importing and exporting hosts (guidelines, 9.15) -----------------------------------------

/** Where an import of hosts comes from (src-tauri/src/domain/hosts/use_cases/exchange_hosts.rs). */
export type ImportSource = 'ramure' | 'filezilla' | 'putty';

/** A host of a file, and what the import would do with it. */
export interface ImportRow {
  index: number;
  status: 'added' | 'renamed' | 'same' | 'refused';
  alias: string;
  detail: string;
  checked: boolean;
  /** Its key is converted into ~/.ssh. */
  converts: boolean;
}

export interface ImportPreview {
  rows: ImportRow[];
  upToDate: number;
  passwords: number;
  keys: number;
}

/** What an import did. */
export interface Imported {
  added: number;
  passwordsRefused: number;
  keysConverted: number;
  keysFailed: string[];
}

/** What the import of `~/.ssh/config` did. */
export interface ImportReport {
  added: number;
  skipped: number;
}

/** A host, and what the export would change in `~/.ssh/config`. */
export interface ExportRow {
  id: string;
  alias: string;
  status: 'added' | 'modified' | 'current' | 'blocked';
  detail: string;
}

/** What an export wrote; `backup`: where the file it replaced is, `null` when there was none. */
export interface Exported {
  count: number;
  backup: string | null;
  written: string;
}

/** The certificate of a server, FTPS or GitLab, that this machine could not verify
 *  (src-tauri/src/secondary/tls.rs). */
export interface Unverified {
  fingerprint: string;
  reason: 'selfSigned' | 'otherName' | 'expired' | 'notYetValid' | 'unknownIssuer' | 'other';
  names: string[];
  detail: string;
  issuedBy: string;
  /** Seconds since the epoch. */
  validFrom: number | null;
  validUntil: number | null;
  /** The certificate trusted for good before, when this one is another: it changed. */
  previous: string | null;
}
