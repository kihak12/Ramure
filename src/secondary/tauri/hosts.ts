// The commands of the core for the host book, the keys and the secrets
// (src-tauri/src/primary/tauri/hosts.rs).
import { invoke } from '@tauri-apps/api/core';
import type { HostsCore } from '../../domain/hosts/ports/secondary';

export const hosts: HostsCore = {
  list: () => invoke('hosts_list'),
  save: (host) => invoke('host_save', { host }),
  delete: (id) => invoke('host_delete', { id }),
  defaultUser: async () => (await invoke<{ user: string }>('ssh_defaults')).user,

  importConfig: () => invoke('hosts_import'),
  previewImport: (source, path) => invoke('hosts_import_preview', { source, path }),
  applyImport: (chosen, rememberPasswords) => invoke('hosts_import_apply', { chosen, rememberPasswords }),
  exportFile: (ids, path) => invoke('hosts_file_export', { ids, path }),
  previewExport: (ids) => invoke('ssh_config_preview', { ids }),
  exportConfig: (ids) => invoke('ssh_config_export', { ids }),
  undoExport: ({ written, backup }) => invoke('ssh_config_undo', { written, hadBackup: backup !== null }),

  keys: () => invoke('ssh_keys_list'),
  generateKey: (name, passphrase, comment) => invoke('ssh_key_generate', { name, passphrase, comment }),
  importKey: (path) => invoke('ssh_key_import', { path }),

  keyringAvailable: () => invoke('secrets_available'),
  secretsHeld: (secrets) => invoke('secrets_held', { secrets }),
  forgetSecret: (secret) => invoke('secret_forget', { secret }),
  certificateTrusted: (host, port) => invoke('certificate_trusted', { host, port }),
  forgetCertificate: (host, port) => invoke('certificate_forget', { host, port }),
};
