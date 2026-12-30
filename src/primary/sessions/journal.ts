// The log of a terminal session: its folder, and what the terminal already shows (guidelines, 9.15,
// "The log of a session"). The Rust core writes what is shown.

import { ports } from '../app/ports';
import { fileName, header } from '../../domain/sessions/model/log';
import type { JournalOpen } from '../../domain/sessions/model/types';
import type { Terminal } from '@xterm/xterm';
import { prefs } from '../settings/prefs.svelte';

/** The log folder: the one chosen in the settings, otherwise the default of the Rust core,
 *  `Documents/Ramure/Logs`. */
export async function journalDir(): Promise<string> {
  return prefs.journalDir || (await ports.sessions.journalFolder()) || '';
}

/** A new log: `stem` names the file, `title` starts its first line. */
export async function newJournal(stem: string, title: string): Promise<JournalOpen> {
  const now = new Date();
  return { path: await ports.desktop.pathIn(await journalDir(), fileName(stem, now)), header: header(title, now) };
}

/** What the terminal already shows, as text, its wrapped lines joined again. The line of the
 *  cursor stops at the cursor, space included: what is typed next continues it (a prompt). */
export function shown(term: Terminal): string {
  const buffer = term.buffer.active;
  const cursor = buffer.baseY + buffer.cursorY;
  const lines: string[] = [];
  for (let i = 0; i <= cursor && i < buffer.length; i++) {
    const line = buffer.getLine(i);
    if (!line) continue;
    const text = i === cursor ? line.translateToString(false, 0, buffer.cursorX) : line.translateToString(true);
    if (line.isWrapped && lines.length) lines[lines.length - 1] += text;
    else lines.push(text);
  }
  return lines.map((l, i) => (i === lines.length - 1 ? l : l.trimEnd())).join('\n');
}
