// The icon of the application in use, shared by the settings, which change it, and the start page,
// which shows it in the place of the Ramure icon (guidelines, 13.7).
import type { InUse } from '../../domain/desktop/model/types';
import { iconInUse } from './appIcon';

/** `inUse`: the image chosen by the user, `null` for the Ramure icon. `read`: once the core said. */
export const appIcon = $state<{ inUse: InUse | null; read: boolean }>({ inUse: null, read: false });

/** Reads the icon in use from the core: for the start page, and when the settings open. */
export function readAppIcon(): Promise<void> {
  return iconInUse()
    .then((inUse) => {
      appIcon.inUse = inUse;
    })
    .catch(() => {})
    .finally(() => {
      appIcon.read = true;
    });
}
