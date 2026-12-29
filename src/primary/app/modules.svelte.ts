// The module on screen: Git, SSH, Files or Compare. The settings page takes its place without changing it
// (guidelines, 9.18): leaving the settings brings it back.
import { ports } from './ports';
import { settingsPage } from './settingsPage.svelte';
import { moduleAtLaunch, settingsFrom, type Module } from '../../domain/settings/model/settings';

class Modules {
  view = $state<Module>(moduleAtLaunch(settingsFrom(ports.storage.read('settings')), ports.storage.read('module')));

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
