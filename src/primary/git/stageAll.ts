import { tick } from 'svelte';
import { focusBack, focusLost, usable } from '../ui/focus';
import type { FileChange } from '../../domain/git/model/types';
import { besideList, focusCenter } from './fileLists';
import type { Repo } from './repo.svelte';

/** "Stage all": by its button, its shortcut or the palette. */
export const stageAll = (repo: Repo, files: FileChange[]) => emptyList(repo, 2, () => repo.stage(files));

/** "Unstage all". */
export const unstageAll = (repo: Repo, files: FileChange[]) => emptyList(repo, 3, () => repo.unstage(files));

/**
 * Runs an action that empties the list of the changes at `order`, then gives the keyboard back if
 * that took it away: the button pressed stays disabled, the row it was on is gone. It goes to the
 * list that received the files, or the files in conflict; nothing left changed, to the graph or to
 * the terminal that holds the center in its place (guidelines, 9.6 and 11).
 */
async function emptyList(repo: Repo, order: number, run: () => Promise<unknown>) {
  // The panel in view, not what has the keyboard: WebKit does not focus a button it clicks.
  const panel = usable('[data-file-lists]');
  await run();
  await tick();
  // A button disabled with the keyboard drops it a moment later: it counts as lost already.
  if (!panel || !(focusLost() || document.activeElement?.matches(':disabled'))) return;
  // Git left a file in the list: the keyboard stays there.
  const row = panel.querySelector<HTMLElement>(`ul.files[data-order="${order}"] button.open[tabindex="0"]`) ?? besideList(panel, order);
  if (row) focusBack(row);
  else focusCenter(repo.terminals);
}
