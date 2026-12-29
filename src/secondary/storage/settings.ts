// What the interface keeps from one launch to the next, in the storage of the webview. What a
// version of Ramure wrote, the next ones read: the names and the form of the values stay.
import type { Kept, SettingsStorage } from '../../domain/settings/ports/secondary';

/** Kept as plain text; the others, as JSON. */
const TEXT: readonly Kept[] = ['module', 'cloneDir', 'repo'];

const key = (name: Kept) => `ramure.${name}`;

export const storage: SettingsStorage = {
  read(name) {
    try {
      const kept = localStorage.getItem(key(name));
      return kept === null || TEXT.includes(name) ? kept : JSON.parse(kept);
    } catch {
      return null;
    }
  },
  write(name, value) {
    try {
      localStorage.setItem(key(name), TEXT.includes(name) ? String(value) : JSON.stringify(value));
    } catch {
      /* storage unavailable: nothing is remembered for next time */
    }
  },
};
