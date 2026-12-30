// What the screens may ask, by its types only: `compose.ts` gives it as the application starts. No
// screen names a use case, nor an adapter.
import type { DiffRunner } from '../../domain/compare/ports/secondary';
import type { AppWindow, DesktopCore, FilePicker } from '../../domain/desktop/ports/secondary';
import type { BrowseFiles, ConnectToHost, OpenFiles, TransferFiles } from '../../domain/files/ports/primary';
import type { FilesCore } from '../../domain/files/ports/secondary';
import type { ForgeCore } from '../../domain/forge/ports/secondary';
import type { AskRepository, ChangeRepository, RewriteHistory, UndoActions } from '../../domain/git/ports/primary';
import type { GitCore } from '../../domain/git/ports/secondary';
import type { HostsCore } from '../../domain/hosts/ports/secondary';
import type { RunLocalTerminals, RunTunnels } from '../../domain/sessions/ports/primary';
import type { SessionsCore } from '../../domain/sessions/ports/secondary';
import type { SettingsStorage } from '../../domain/settings/ports/secondary';

/** What can be asked of Ramure: the primary ports, where the rules are. */
export interface Ramure {
  repository: AskRepository;
  changes: ChangeRepository;
  rewriting: RewriteHistory;
  undoing: UndoActions;
  connections: ConnectToHost;
  folders: BrowseFiles;
  transfers: TransferFiles;
  copies: OpenFiles;
  tunnels: RunTunnels;
  terminals: RunLocalTerminals;
}

/** What is outside the window: the secondary ports. A screen asks them for what no rule is about: to
 *  read a list, to open a picker, to keep a size. */
export interface Ports {
  git: GitCore;
  hosts: HostsCore;
  sessions: SessionsCore;
  files: FilesCore;
  forge: ForgeCore;
  desktop: DesktopCore;
  picker: FilePicker;
  window: AppWindow;
  diff: DiffRunner;
  storage: SettingsStorage;
}

export const ramure = {} as Ramure;
export const ports = {} as Ports;

/** Called once, by `compose.ts`, before any screen loads. */
export function connect(asked: Ramure, outside: Ports) {
  Object.assign(ramure, asked);
  Object.assign(ports, outside);
}
