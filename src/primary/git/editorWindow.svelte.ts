// The conflict editor in its own window, seen from the main window (guidelines, 9.26, "Its own
// window"): opening the window, sending it a file, and hearing it come back, close or write.

import { tick } from 'svelte';
import { ports } from '../app/ports';
import { focusBack } from '../ui/focus';
import { bringRow } from './fileLists';
import { toasts } from '../ui/toasts.svelte';
import { EVENT, labelOf, urlOf, type EditorSnapshot, type Moved } from './conflictWindow';
import type { Repo } from './repo.svelte';
import type { FileChange } from '../../domain/git/model/types';

/** What the window is told first, once it listens. */
const pending = new Map<string, Moved>();

/**
 * Moves the editor of `repo` to its window, or sends the window another file: the same file only
 * brings it forward; another one, the window opens it, after its question if choices are not saved.
 */
export async function openInWindow(repo: Repo, file: FileChange, snapshot: EditorSnapshot | null) {
  const label = labelOf(repo.path);
  // Once in its window, the other files of the operation open there too (9.26).
  repo.editor.preferWindow = true;
  repo.editor.file = null;
  const existing = await ports.window.find(label);
  if (existing) {
    await ports.window.tell(label, EVENT.open, { label, file, snapshot });
    await existing.bringForward();
    return;
  }
  pending.set(label, { file, snapshot });
  repo.editor.window = { label, file: file.path, modified: !!snapshot };
  const asked = { label, url: urlOf(repo.path, file.path), title: 'Conflict editor', width: 1440, height: 880, minWidth: 1000, minHeight: 600 };
  ports.window.open(asked, (why) => {
    // The window could not open: the editor stays in the main window, with its choices.
    pending.delete(label);
    repo.editor.window = null;
    repo.editor.preferWindow = false;
    repo.editor.restore = snapshot;
    repo.editor.file = file;
    toasts.err('Could not open the window', `The editor stays in the main window. ${why}`);
  });
}

/** Asks the window to give the editor back to the main window, with its choices. */
export function recallEditor(repo: Repo) {
  if (repo.editor.window) void ports.window.tell(repo.editor.window.label, EVENT.recall, { label: repo.editor.window.label });
}

/** Brings the window of the editor forward. */
export async function showEditorWindow(repo: Repo) {
  if (!repo.editor.window) return;
  const window = await ports.window.find(repo.editor.window.label);
  await window?.bringForward();
}

/** Closes the windows of the editors at once: the main window closes, or a repository tab. */
export async function closeEditorWindows(repos: Repo[]) {
  for (const repo of repos) {
    if (!repo.editor.window) continue;
    const window = await ports.window.find(repo.editor.window.label);
    repo.editor.window = null;
    await window?.close();
  }
}

/** The operation is over in the main window: the window closes, or warns if choices are not saved. */
export function operationEnded(repo: Repo) {
  repo.editor.preferWindow = false;
  if (repo.editor.window) void ports.window.tell(repo.editor.window.label, EVENT.ended, { label: repo.editor.window.label });
}

/** Gives the keyboard back to the main window, on the row of `path` in the list of the conflicts. */
async function backToRow(path: string | null) {
  await ports.window.focus();
  await tick();
  // The lists of the tab shown: those of the other tabs are inert.
  const lists = [...document.querySelectorAll<HTMLElement>('[data-file-lists] ul.files')].filter((l) => !l.closest('[inert], [hidden]'));
  // The row of the file, otherwise the first row of the changes, otherwise the graph (9.26). A
  // list draws only the rows in view: the row asked for is drawn first, wherever it is.
  const list = (path !== null && lists.find((l) => bringRow(l, path))) || lists.find((l) => bringRow(l, null));
  await tick();
  const graph = document.querySelector<HTMLElement>('[data-repo-view]:not([inert]) .center [role="listbox"]');
  const row = list?.querySelector<HTMLElement>(':scope > li > button.open[tabindex="0"]');
  // In view: the focus given while the window comes back to the front does not scroll to it.
  row?.scrollIntoView({ block: 'nearest' });
  focusBack(row ?? graph);
}

/** Listens to the windows of the editors, for the repositories of `repos`. Returns how to stop. */
export function listenEditorWindows(repos: () => Repo[]): () => void {
  const repoOf = (label: string) => repos().find((repo) => repo.editor.window?.label === label || labelOf(repo.path) === label);
  const stops = [
    ports.window.hear<{ label: string }>(EVENT.ready, ({ label }) => {
      const moved = pending.get(label);
      pending.delete(label);
      if (moved) void ports.window.tell(label, EVENT.open, { label, ...moved });
    }),
    ports.window.hear<{ label: string; file: FileChange; snapshot: EditorSnapshot | null }>(EVENT.back, ({ label, file, snapshot }) => {
      const repo = repoOf(label);
      if (!repo) return;
      repo.editor.window = null;
      repo.editor.preferWindow = false;
      repo.editor.restore = snapshot;
      repo.editor.file = file;
      void ports.window.focus();
    }),
    ports.window.hear<{ label: string; path: string | null }>(EVENT.closed, ({ label, path }) => {
      const repo = repoOf(label);
      if (!repo) return;
      repo.editor.window = null;
      void repo.refreshStatus().then(() => backToRow(path));
    }),
    ports.window.hear<{ label: string; path: string | null; modified: boolean }>(EVENT.state, ({ label, path, modified }) => {
      const repo = repoOf(label);
      if (repo?.editor.window) repo.editor.window = { ...repo.editor.window, file: path, modified };
    }),
    ports.window.hear<{ label: string }>(EVENT.changed, ({ label }) => {
      const repo = repoOf(label);
      if (!repo) return;
      void repo.refreshStatus();
      void repo.refreshRefs();
    }),
  ];
  return () => stops.forEach((stop) => void stop.then((off) => off()));
}
