// The IDEs that a repository opens in (guidelines, 9.7 and 9.18, "IDE"): those found on the
// computer, at launch and on demand, and the programs added by hand; the tab row offers those that
// are on, and a click opens the one used last.
import { ports } from '../app/ports';
import { toasts } from '../ui/toasts.svelte';
import { prefs, savePrefs } from './prefs.svelte';
import type { Ide } from '../../domain/desktop/model/types';

class Ides {
  /** The IDEs found, in the order of the known list; `null` until Ramure has looked. */
  found = $state.raw<Ide[] | null>(null);
  looking = $state(false);

  /** Every IDE: those found, then those added by hand. */
  all = $derived([...(this.found ?? []), ...prefs.ideAdded.filter((added) => !this.found?.some((f) => f.id === added.id))]);
  /** Those the tab row offers. */
  shown = $derived(this.all.filter((ide) => !prefs.ideHidden.includes(ide.id)));
  /** The one a click opens: the one used last, else the first shown. */
  current = $derived(this.shown.find((ide) => ide.id === prefs.ideLast) ?? this.shown[0] ?? null);
  /** The one "Open in the IDE" opens: that of a click, else, with none shown, the one used last
   *  among all, else the first (guidelines, 9.7). */
  preferred = $derived(this.current ?? this.all.find((ide) => ide.id === prefs.ideLast) ?? this.all[0] ?? null);

  /** Looks for the IDEs; returns how many were not there before. */
  async look(): Promise<number> {
    if (this.looking) return 0;
    this.looking = true;
    const before = new Set((this.found ?? []).map((ide) => ide.id));
    try {
      this.found = await ports.desktop.ides();
    } catch {
      this.found ??= [];
    } finally {
      this.looking = false;
    }
    return this.found.filter((ide) => !before.has(ide.id)).length;
  }

  /** Opens `folder` in `ide`, which becomes the one a click opens. */
  async open(ide: Ide, folder: string) {
    try {
      await ports.desktop.openInIde(ide.command, folder);
      if (prefs.ideLast !== ide.id) savePrefs({ ideLast: ide.id });
    } catch (e) {
      // What happened, then what to do, which depends on the cause (guidelines, 9.7 and 12).
      toasts.err(`Could not open ${ide.name}`, typeof e === 'string' ? e : String(e));
    }
  }

  /** Shows or hides an IDE at the right of the tabs. */
  show(ide: Ide, on: boolean) {
    const hidden = prefs.ideHidden.filter((id) => id !== ide.id);
    savePrefs({ ideHidden: on ? hidden : [...hidden, ide.id] });
  }

  /** Adds a program chosen by hand, on; throws the reason when it cannot be run. */
  async add(path: string): Promise<Ide> {
    const ide = await ports.desktop.ideAt(path);
    if (!this.all.some((known) => known.id === ide.id)) savePrefs({ ideAdded: [...prefs.ideAdded, ide] });
    this.show(ide, true);
    return ide;
  }

  /** Removes a program added by hand. */
  remove(ide: Ide) {
    savePrefs({ ideAdded: prefs.ideAdded.filter((added) => added.id !== ide.id), ideHidden: prefs.ideHidden.filter((id) => id !== ide.id) });
  }

  /** Whether `ide` was added by hand. */
  added = (ide: Ide) => prefs.ideAdded.some((added) => added.id === ide.id) && !this.found?.some((f) => f.id === ide.id);
}

export const ides = new Ides();
