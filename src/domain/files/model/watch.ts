// A file of a server opened in another program, from a copy of this machine that Ramure watches
// (guidelines, 9.24, "Opening a file").
import type { Pane } from './pane';

/** `stamp`: the copy as it was last sent or downloaded; `seen`: as last read; `asked`: as it was when
 *  the question was last asked. */
export interface Watch {
  id: number;
  paneKey: number;
  /** The host, as the pane names it: "staging". */
  label: string;
  /** The file on the server, and its folder there. */
  remote: string;
  dir: string;
  name: string;
  /** The copy of this machine. */
  copy: string;
  stamp: string;
  seen: string;
  changedAt: number;
  asked: string;
  /** The file on the server as it was downloaded or last sent, "size:seconds", `UNREAD` when it
   *  could not be read, null when it was not there: a send asks first when it changed meanwhile
   *  (guidelines, 9.24). */
  remoteStamp: string | null;
  /** Changes not sent: the row of the card, and the question. */
  pending: boolean;
}

/** A save is over once its copy has been quiet that long (guidelines, 9.24). */
export const QUIET = 1000;
/** The stamp of a file of a server that could not be read: a send asks first (guidelines, 9.24). */
export const UNREAD = '?';

/** The copy was read, at `now`. True when a save has just ended, that was not asked about yet. */
export function saveEnded(watch: Watch, stamp: string | null, now: number): boolean {
  // Missing: between the two steps of a save that writes a new file and renames it.
  if (stamp === null) return false;
  if (stamp !== watch.seen) {
    watch.seen = stamp;
    watch.changedAt = now;
    return false;
  }
  return watch.seen !== watch.stamp && watch.seen !== watch.asked && now - watch.changedAt >= QUIET;
}

/** The file of the server changed after it was opened, or could not be read: replacing it may lose
 *  something. `when`: its date, in seconds since the epoch; null when it is not known. */
export interface ChangedThere {
  watch: Watch;
  unread: boolean;
  when: number | null;
}

/** What a send has to ask first, `now` being the stamp of the file of the server; null when nothing: a
 *  file gone from the server is sent with no question. */
export function changedThere(watch: Watch, now: string | null): ChangedThere | null {
  const unread = now === UNREAD || watch.remoteStamp === UNREAD;
  if (now === null || (!unread && now === watch.remoteStamp)) return null;
  return { watch, unread, when: unread ? null : Number(now.split(':')[1] ?? 0) || null };
}

/** The changes not sent of the files a pane opened elsewhere. */
export const unsentOf = (watches: Watch[], pane: Pane) => watches.filter((w) => w.paneKey === pane.key && w.pending);

/** Every change not sent, one line each, for "Quit Ramure?" and a restart (guidelines, 9.24). */
export const unsentLines = (watches: Watch[]) =>
  watches.filter((w) => w.pending).map((w) => `Changes to ${w.name} were not sent to ${w.label}. Your copy stays at ${w.copy}.`);

/** "nginx.conf was changed and not sent to staging. Closing the pane stops watching it; your copy
 *  stays at …". Of several files, one line per copy (guidelines, 9.24). */
export function unsentSentence(unsent: Watch[], how: string): string {
  if (!unsent.length) return '';
  if (unsent.length === 1) {
    const w = unsent[0];
    return `${w.name} was changed and not sent to ${w.label}. ${how} it; your copy stays at ${w.copy}.`;
  }
  const intro = `${unsent.length} files were changed and not sent to ${unsent[0].label}. ${how} them; your copies stay at:`;
  return [intro, ...unsent.map((w) => w.copy)].join('\n');
}
