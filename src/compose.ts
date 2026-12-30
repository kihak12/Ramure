// Connects the three folders: builds the adapters, gives them to the use cases, and gives both to the
// screens. It is the first import of `main.ts`: the settings are read as their module loads, before
// the first paint.
import { Connections } from './domain/files/use_cases/connections';
import { Folders } from './domain/files/use_cases/folders';
import { OpenedFiles } from './domain/files/use_cases/openedFiles';
import { Transfers } from './domain/files/use_cases/transfers';
import { Asking } from './domain/git/use_cases/asking';
import { Changes } from './domain/git/use_cases/changes';
import { Rewriting } from './domain/git/use_cases/rewriting';
import { Undoing } from './domain/git/use_cases/undoing';
import { LocalTerminals } from './domain/sessions/use_cases/localTerminals';
import { Tunnels } from './domain/sessions/use_cases/tunnels';
import { connect } from './primary/app/ports';
import { storage } from './secondary/storage/settings';
import { clock, ids } from './secondary/system/system';
import { desktop } from './secondary/tauri/desktop';
import { files } from './secondary/tauri/files';
import { forge } from './secondary/tauri/forge';
import { git } from './secondary/tauri/git';
import { hosts } from './secondary/tauri/hosts';
import { picker } from './secondary/tauri/picker';
import { sessions } from './secondary/tauri/sessions';
import { appWindow } from './secondary/tauri/window';
import { diff } from './secondary/worker/diffRunner';

connect(
  {
    repository: new Asking(git),
    changes: new Changes(git, clock),
    rewriting: new Rewriting(git),
    undoing: new Undoing(git),
    connections: new Connections(files),
    folders: new Folders(files),
    transfers: new Transfers(files, clock, ids),
    copies: new OpenedFiles(files, desktop, clock, ids),
    tunnels: new Tunnels(sessions, ids),
    terminals: new LocalTerminals(sessions),
  },
  { git, hosts, sessions, files, forge, desktop, picker, window: appWindow, diff, storage },
);
