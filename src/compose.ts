// Connects the three folders: builds the adapters and gives them to the screens. It is the first
// import of `main.ts`: the settings are read as their module loads, before the first paint.
import { connect } from './primary/app/ports';
import { storage } from './secondary/storage/settings';
import { desktop } from './secondary/tauri/desktop';
import { files } from './secondary/tauri/files';
import { git } from './secondary/tauri/git';
import { hosts } from './secondary/tauri/hosts';
import { picker } from './secondary/tauri/picker';
import { sessions } from './secondary/tauri/sessions';
import { appWindow } from './secondary/tauri/window';
import { diff } from './secondary/worker/diffRunner';

connect({ git, hosts, sessions, files, desktop, picker, window: appWindow, diff, storage });
