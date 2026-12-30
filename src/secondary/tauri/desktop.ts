// The commands of the core for the icon, the updates and the other programs
// (src-tauri/src/primary/tauri/desktop.rs), and the folders of this machine.
import { Channel, invoke } from '@tauri-apps/api/core';
import { homeDir, join } from '@tauri-apps/api/path';
import type { DesktopCore } from '../../domain/desktop/ports/secondary';

export const desktop: DesktopCore = {
  openFolder: (path) => invoke('open_folder', { path }),
  openFile: (path, program, editor) => invoke('open_file', { path, program, editor }),
  openWeb: (address) => invoke('open_web', { address }),
  programFound: (program) => invoke('program_found', { program }),
  ides: () => invoke('ide_list'),
  ideAt: (path) => invoke('ide_program', { path }),
  openInIde: (command, folder) => invoke('ide_open', { command, folder }),

  newCopyFolder: () => invoke('open_copy_dir'),
  cleanCopies: (dirs) => invoke('open_copies_clean', { dirs }),
  fileStamp: (path) => invoke('file_stamp', { path }),

  homeFolder: homeDir,
  pathIn: (folder, name) => join(folder, name),
  clipboardText: () => invoke('clipboard_text'),

  icon: () => invoke('app_icon_get'),
  readImage: (path) => invoke('app_icon_read', { path }),
  setIcon: (name, images) => invoke('app_icon_set', { name, images }),
  clearIcon: (keep) => invoke('app_icon_clear', { keep }),
  restoreIcon: () => invoke('app_icon_restore'),

  updateInfo: () => invoke('update_info'),
  checkUpdate: () => invoke('update_check'),
  downloadUpdate: (onprogress) => invoke('update_download', { onProgress: new Channel(onprogress) }),
  cancelUpdate: () => invoke('update_cancel'),
  installUpdate: () => invoke('update_install'),
};
