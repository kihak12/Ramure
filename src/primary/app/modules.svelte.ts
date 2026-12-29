// The module on screen: Git, SSH, Files or Compare. The settings page takes its place without changing it
// (guidelines, 9.18): leaving the settings brings it back.
import { ports } from './ports';
import { prefs } from '../settings/prefs.svelte';
import { settingsPage } from '../settings/settings.svelte';

export type Module = 'git' | 'ssh' | 'files' | 'compare';

const MODULES: readonly Module[] = ['git', 'ssh', 'files', 'compare'];

/** The module to show at launch: the one chosen in the settings, else the one shown last. */
function first(): Module {
  if (prefs.startModule !== 'last') return prefs.startModule;
  const last = ports.storage.read('module');
  return MODULES.find((module) => module === last) ?? 'git';
}

class Modules {
  view = $state<Module>(first());

  /** Shows `module`, and keeps it for the next launch. Every way of showing a module goes through
   *  here, so that "Last used" is the module shown last, whatever showed it (9.18). */
  show(module: Module) {
    this.view = module;
    settingsPage.hide();
    // For the next launch (guidelines, 9.18, "Startup").
    ports.storage.write('module', module);
  }
}

export const modules = new Modules();
