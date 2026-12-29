// The commands and the events of the core for the terminals, their logs and the tunnels
// (src-tauri/src/primary/tauri/sessions.rs).
import { Channel, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Closed, TunnelState } from '../../domain/sessions/model/types';
import type { OpenTerminals, SessionsCore } from '../../domain/sessions/ports/secondary';

/** What a terminal writes comes as raw bytes, or as a list of numbers when there are few. */
const bytes = (ondata: (chunk: Uint8Array) => void) => new Channel<ArrayBuffer | number[]>((chunk) => ondata(new Uint8Array(chunk)));

const local: OpenTerminals = {
  write: (id, data) => invoke('local_write', { id, data }),
  resize: (id, cols, rows) => invoke('local_resize', { id, cols, rows }),
  close: (id) => invoke('local_close', { id }),
  onClosed: (run) => listen<Closed>('local-closed', (event) => run(event.payload)),
};

const remote: OpenTerminals = {
  write: (id, data) => invoke('ssh_write', { id, data }),
  resize: (id, cols, rows) => invoke('ssh_resize', { id, cols, rows }),
  close: (id) => invoke('ssh_close', { id }),
  onClosed: (run) => listen<Closed>('ssh-closed', (event) => run(event.payload)),
};

export const sessions: SessionsCore = {
  local,
  remote,
  connect: (params, ondata) => invoke('ssh_connect', { params, onData: bytes(ondata) }),
  test: (params) => invoke('ssh_test', { params }),
  openLocal: ({ cols, rows, cwd, journal }, ondata) => invoke('local_open', { cols, rows, cwd, journal, onData: bytes(ondata) }),
  busy: (ids) => invoke('local_busy', { ids }),

  journalFolder: () => invoke('journal_default_dir'),
  openJournalFolder: (path) => invoke('journal_open_dir', { path }),
  startJournal: (key, open) => invoke('journal_start', { key, open }),
  stopJournal: (key) => invoke('journal_stop', { key }),

  startTunnel: (group, owner, tunnel) => invoke('tunnel_start', { group, owner, tunnel }),
  stopTunnel: (group, id) => invoke('tunnel_stop', { group, id }),
  closeTunnels: (group) => invoke('tunnels_close', { group }),
  onTunnel: (run) => listen<TunnelState>('tunnel-state', (event) => run(event.payload)),
};
