// The module on screen: Git, SSH, Files or Compare. The settings page takes its place without changing it
// (guidelines, 9.18): leaving the settings brings it back.
import { prefs } from '../settings/prefs.svelte';
import { settingsPage } from '../settings/settings.svelte';

export type Module = 'git' | 'ssh' | 'files' | 'compare';

/** Where the module shown last is kept, for the next launch (guidelines, 9.18, "Startup"). */
const LAST_KEY = 'ramure.module';
const MODULES: readonly Module[] = ['git', 'ssh', 'files', 'compare'];

/** The module to show at launch: the one chosen in the settings, else the one shown last. */
function first(): Module {
  if (prefs.startModule !== 'last') return prefs.startModule;
  try {
    const last = localStorage.getItem(LAST_KEY);
    return MODULES.find((module) => module === last) ?? 'git';
  } catch {
    return 'git';
  }
}

class Modules {
  view = $state<Module>(first());

  /** Shows `module`, and keeps it for the next launch. Every way of showing a module goes through
   *  here, so that "Last used" is the module shown last, whatever showed it (9.18). */
  show(module: Module) {
    this.view = module;
    settingsPage.hide();
    try {
      localStorage.setItem(LAST_KEY, module);
    } catch {
      /* storage unavailable: the next launch opens on the default module */
    }
  }
}

export const modules = new Modules();
