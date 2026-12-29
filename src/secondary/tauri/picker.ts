// The file pickers of the system.
import { open, save } from '@tauri-apps/plugin-dialog';
import type { FilePicker } from '../../domain/desktop/ports/secondary';

export const picker: FilePicker = {
  file: ({ title, kind, startIn }) => open({ title, multiple: false, directory: false, defaultPath: startIn, filters: kind && [kind] }),
  folder: ({ title, startIn }) => open({ title, multiple: false, directory: true, defaultPath: startIn }),
  save: ({ title, name, kind }) => save({ title, defaultPath: name, filters: [kind] }),
};
