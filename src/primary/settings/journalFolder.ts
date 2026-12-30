// Where the logs of the terminals go (guidelines, 9.15 and 9.18).

import { ports } from '../app/ports';
import { prefs } from './prefs.svelte';

/** The log folder: the one chosen in the settings, otherwise the default of the Rust core,
 *  `Documents/Ramure/Logs`. */
export async function journalDir(): Promise<string> {
  return prefs.journalDir || (await ports.sessions.journalFolder()) || '';
}
