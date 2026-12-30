// The commands of the core for the instances of GitLab (src-tauri/src/primary/tauri/forge.rs).
import { invoke } from '@tauri-apps/api/core';
import type { ForgeCore } from '../../domain/forge/ports/secondary';

export const forge: ForgeCore = {
  instances: () => invoke('forge_instances'),
  tokenPage: (address) => invoke('forge_token_page', { address }),
  connect: (params) => invoke('forge_connect', { params }),
  cancel: () => invoke('forge_cancel'),
  disconnect: (address) => invoke('forge_disconnect', { address }),
};
