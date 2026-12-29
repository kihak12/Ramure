// The settings in use, shared by every open repository. They are changed on the settings page
// (src/primary/settings/) and kept at once; what they are is in src/domain/settings.

import { settingsFrom, type Settings } from '../../domain/settings/model/settings';
import { ports } from '../app/ports';
import { followLook } from '../ui/look';

export const prefs = $state<Settings>(settingsFrom(ports.storage.read('settings')));
followLook(prefs);

/** Saves one or more settings. */
export function savePrefs(next: Partial<Settings>) {
  Object.assign(prefs, next);
  ports.storage.write('settings', prefs);
}
