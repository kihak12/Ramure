// Mirror of the structures of the Files module (src-tauri/src/domain/files/model).

import { date, dateTime, fullDateTime } from '../../../primary/ui/dates';
// The sizes, in their own module so that `npm test` reads them (scripts/speed.test.mjs).
export { size, sizeOf } from './sizes.ts';

/** Where a command acts: this machine, or an SFTP connection. */
export type Place = { kind: 'local' } | { kind: 'remote'; id: number };

export interface Entry {
  name: string;
  kind: 'dir' | 'file' | 'link' | 'other';
  /** A folder, or a link that leads to one: it opens like a folder. */
  dir: boolean;
  size: number;
  /** Seconds since the epoch. */
  modified: number | null;
  mode: number | null;
  hidden: boolean;
}

/** A name already in the folder a copy goes into (`files_existing`). */
export interface Existing {
  name: string;
  dir: boolean;
  size: number;
  /** Seconds since the epoch. */
  modified: number | null;
}

export interface Listing {
  path: string;
  parent: string | null;
  entries: Entry[];
}

export type FsError = { kind: 'lost' } | { kind: 'canceled' } | { kind: 'other'; message: string };

/** A certificate of an FTPS server that this machine could not verify (src-tauri/src/secondary/ftp.rs). */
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

/** Why an FTP connection could not open (`ftp_connect`). */
export type FtpError =
  | { kind: 'needPassword'; refused: boolean }
  | { kind: 'auth'; message: string }
  | ({ kind: 'certificate' } & Unverified)
  | { kind: 'other'; message: string };

/** Why a certificate could not be verified, in one sentence (guidelines, 9.24). */
export function certificateReason(c: Unverified, host: string): string {
  switch (c.reason) {
    case 'selfSigned':
      return 'It is self-signed.';
    case 'otherName':
      return `It is issued for ${c.names.length ? c.names.join(', ') : 'another name'}, not for ${host}.`;
    case 'expired':
      return c.validUntil ? `It expired on ${date(c.validUntil * 1000)}.` : 'It has expired.';
    case 'notYetValid':
      return c.validFrom ? `It is valid only from ${date(c.validFrom * 1000)}.` : 'It is not valid yet.';
    case 'unknownIssuer':
      return c.issuedBy ? `It is issued by ${c.issuedBy}, an authority this machine does not trust.` : 'It is issued by an authority this machine does not trust.';
    default:
      return `It could not be verified: ${c.detail}`;
  }
}

export interface SftpOpened {
  id: number;
  home: string;
  knownHost: boolean;
  learnFailed?: string | null;
  authMethod: string;
  connectMs: number;
  keepFailed?: string | null;
}

export interface Progress {
  counting: boolean;
  filesTotal: number;
  filesDone: number;
  bytesTotal: number;
  bytesDone: number;
  current: string;
}

export interface Summary {
  files: number;
  folders: number;
  bytes: number;
  skipped: string[];
  /** Copied under another name, the folder having it: [name, new name]. */
  renamed: [string, string][];
  links: string[];
  failed: { path: string; reason: string }[];
}

/** What a copy does with a name the folder it goes into already has (src-tauri/src/domain/files/model/transfer.rs). */
export type Taken = 'skip' | 'replace' | 'keepBoth';

/**
 * `name` with the number `n`, as "Keep both" names a copy: "report (1).pdf", the number before the
 * extension of a file, after the whole name of a folder or of a file whose only dot leads (the
 * core, `numbered`, finds the first free one; guidelines, 9.24).
 */
export function numbered(name: string, isDir: boolean, n = 1): string {
  const dot = name.lastIndexOf('.');
  const [stem, ext] = !isDir && dot > 0 ? [name.slice(0, dot), name.slice(dot)] : [name, ''];
  return `${stem} (${n})${ext}`;
}

/** The sentence of an error of the core. */
export function fsMessage(e: unknown): string {
  if (e && typeof e === 'object' && 'kind' in e) {
    const error = e as FsError;
    if (error.kind === 'other') return error.message;
    if (error.kind === 'lost') return 'The connection to the host was lost.';
    return 'Canceled.';
  }
  return typeof e === 'string' ? e : e instanceof Error ? e.message : String(e);
}

export const isLost = (e: unknown) => !!e && typeof e === 'object' && 'kind' in e && (e as FsError).kind === 'lost';

/**
 * "Nov 9, 2026, 11:35 PM", and its tooltip "Monday, November 9, 2026 at 11:35:12 PM": two versions
 * of the same day are told apart (guidelines, 9.24 and 12).
 */
export const shortDate = (seconds: number | null) => (seconds === null ? '' : dateTime(seconds * 1000));
export const fullDate = (seconds: number | null) => (seconds === null ? '' : fullDateTime(seconds * 1000));

/** The separator of a path: "/" on a server and on Linux, "\" on Windows. */
const separator = (path: string) => (path.includes('\\') && !path.includes('/') ? '\\' : '/');

export function joinPath(dir: string, name: string): string {
  const sep = separator(dir);
  return dir.endsWith(sep) ? `${dir}${name}` : `${dir}${sep}${name}`;
}

/** The folder above `path`; null at the root ("/", "C:\"). */
export function parentPath(path: string): string | null {
  const sep = separator(path);
  const trimmed = path.length > 1 ? path.replace(/[\\/]+$/, '') : path;
  if (trimmed === '/' || trimmed === '' || /^[A-Za-z]:$/.test(trimmed)) return null;
  const at = trimmed.lastIndexOf(sep);
  if (at < 0) return null;
  if (at === 0) return '/';
  const parent = trimmed.slice(0, at);
  return /^[A-Za-z]:$/.test(parent) ? `${parent}\\` : parent;
}

/** The segments of a path, each with the folder it opens: "/", "var", "www". */
export function segments(path: string): { name: string; path: string }[] {
  const out: { name: string; path: string }[] = [];
  let current: string | null = path;
  while (current) {
    const parent = parentPath(current);
    const name = parent === null ? current : current.slice(parent.length).replace(/^[\\/]/, '');
    out.unshift({ name, path: current });
    current = parent;
  }
  return out;
}

/** The last part of a path. */
export function nameOf(path: string): string {
  const parent = parentPath(path);
  return parent === null ? path : path.slice(parent.length).replace(/^[\\/]/, '');
}
