// The commands and the events of the core for the files and the copies
// (src-tauri/src/primary/tauri/files.rs and dropped.rs).
import { Channel, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { FilesCore } from '../../domain/files/ports/secondary';

export const files: FilesCore = {
  connectSftp: (params) => invoke('sftp_connect', { params }),
  connectFtp: (params) => invoke('ftp_connect', { params }),
  testFtp: (params, folder) => invoke('ftp_test', { params, folder }),
  disconnect: (id) => invoke('sftp_close', { id }),
  onClosed: (run) => listen<{ id: number }>('sftp-closed', (event) => run(event.payload.id)),

  home: (place) => invoke('files_home', { place }),
  list: (place, path) => invoke('files_list', { place, path }),
  existing: (place, dir, names) => invoke('files_existing', { place, dir, names }),
  stamp: (place, path) => invoke('files_stamp', { place, path }),
  createFolder: (place, dir, name) => invoke('files_mkdir', { place, dir, name }),
  createFile: (place, dir, name) => invoke('files_create', { place, dir, name }),
  rename: (place, path, name) => invoke('files_rename', { place, path, name }),
  move: (place, sources, dest) => invoke('files_move', { place, sources, dest }),
  remove: (place, paths) => invoke('files_remove', { place, paths }),

  transfer: (params, onprogress) => invoke('transfer_start', { params, onProgress: new Channel(onprogress) }),
  cancelTransfer: (id) => invoke('transfer_cancel', { id }),

  dragged: () => invoke('files_dragged'),
  onDragged: (run) => listen<string[]>('files-dragged', (event) => run(event.payload)),
  onDropped: (run) => listen<string[]>('files-dropped', (event) => run(event.payload)),
};
