// What the screens ask outside the window: the secondary ports of the domain, which `compose.ts`
// gives as the application starts. No screen imports an adapter.
import type { DiffRunner } from '../../domain/compare/ports/secondary';
import type { AppWindow, DesktopCore, FilePicker } from '../../domain/desktop/ports/secondary';
import type { FilesCore } from '../../domain/files/ports/secondary';
import type { GitCore } from '../../domain/git/ports/secondary';
import type { HostsCore } from '../../domain/hosts/ports/secondary';
import type { SessionsCore } from '../../domain/sessions/ports/secondary';
import type { SettingsStorage } from '../../domain/settings/ports/secondary';

export interface Ports {
  git: GitCore;
  hosts: HostsCore;
  sessions: SessionsCore;
  files: FilesCore;
  desktop: DesktopCore;
  picker: FilePicker;
  window: AppWindow;
  diff: DiffRunner;
  storage: SettingsStorage;
}

export const ports = {} as Ports;

/** Called once, by `compose.ts`, before any screen loads. */
export function connect(given: Ports) {
  Object.assign(ports, given);
}
