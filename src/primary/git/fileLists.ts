// The lists of files of the changes panel, in conflict, unstaged and staged, are numbered in the
// order of the screen (`data-order` on each `ul.files`, inside the `[data-file-lists]` panel).
// A list draws only the rows in view, with the current row and the row whose diff is open
// (`FileList.svelte`): `data-count` on the list says how many rows it has, `data-at` on each row
// its place among them.

import { tick } from 'svelte';
import { focusBack, usable } from '../ui/focus';
import type { RepoTerminals } from './terminals.svelte';

/** The area that scrolls a list: its nearest parent that scrolls, or none when the page does. */
export function scroller(list: Element): HTMLElement | null {
  for (let at = list.parentElement; at; at = at.parentElement) {
    const overflow = getComputedStyle(at).overflowY;
    if (overflow === 'auto' || overflow === 'scroll') return at;
  }
  return null;
}

/** The place of the row of `element` among all the rows of its list, drawn or not; -1 outside one. */
export function placeOf(element: Element | null | undefined): number {
  const row = element?.closest<HTMLElement>('ul.files > li[data-at]');
  return row ? Number(row.dataset.at) : -1;
}

/** The button of the row at `at` in a list of files, the last row when the list has fewer: the
 *  row that took the place of one that left. Null when that row is not drawn. */
export function rowAt(list: Element | null | undefined, at: number): HTMLElement | null {
  if (!(list instanceof HTMLElement) || !list.matches('ul.files') || at < 0) return null;
  const count = Number(list.dataset.count ?? 0);
  if (!count) return null;
  return list.querySelector<HTMLElement>(`:scope > li[data-at="${Math.min(at, count - 1)}"] > button.open`);
}

/**
 * Where the keyboard goes when a list of files is left empty (guidelines, 9.6): the current row of
 * the next list of the changes, otherwise of the previous one. The lists are read again, after the
 * change: a list the change filled is one of them. Null when nothing is left changed: the panel goes
 * then, its commit message with it, and `focusCenter` says where the keyboard goes.
 */
export function besideList(scope: Element | null | undefined, order: number): HTMLElement | null {
  if (!scope) return null;
  const at = (list: HTMLElement) => Number(list.dataset.order);
  const lists = [...scope.querySelectorAll<HTMLElement>('ul.files[data-order]')].filter((list) => list.querySelector('button.open'));
  const next = lists.filter((list) => at(list) > order).sort((a, b) => at(a) - at(b))[0];
  const previous = lists.filter((list) => at(list) < order).sort((a, b) => at(b) - at(a))[0];
  return (next ?? previous)?.querySelector<HTMLElement>('button.open[tabindex="0"]') ?? null;
}

/**
 * Gives the keyboard to the graph, or to the terminal that holds the center in its place: nothing is
 * left changed, and the panel of the changes goes (guidelines, 9.6, 9.17 and 11).
 */
export function focusCenter(terminals: RepoTerminals) {
  const graph = usable('[role="listbox"][aria-label="Commit history"]');
  if (graph) focusBack(graph);
  else if (terminals.shown && terminals.alone) terminals.focusAsk++;
}

/** The event `bringRow` sends to a list: `FileList.svelte` answers it. */
export const BRING_ROW = 'ramure-bring-row';
export type BringRow = CustomEvent<{ path: string | null; found: boolean }>;

/**
 * Makes the row of the file at `path`, or the first row when `path` is null, the current row of
 * `list`, unfolding its folders: drawn wherever it is, it is the row with `tabindex="0"` once the
 * list is drawn again (after a `tick`). False when the list has no such file.
 */
export function bringRow(list: Element, path: string | null): boolean {
  const ask: BringRow = new CustomEvent(BRING_ROW, { detail: { path, found: false } });
  list.dispatchEvent(ask);
  return ask.detail.found;
}

/**
 * Gives the keyboard to the changes once the editor of a conflict closes: to the row of the file at
 * `path`, otherwise to the first row of the changes, otherwise to the graph, or to the terminal that
 * holds the center in its place (guidelines, 9.26). Never to the commit message, which goes with the
 * panel when nothing is left changed.
 */
export async function focusChanges(path: string | null, terminals: RepoTerminals) {
  // The lists that can be reached: not those of the other tabs, nor the one that leaves with its
  // last file, still on the page while it slides away.
  const lists = [...document.querySelectorAll<HTMLElement>('[data-file-lists] ul.files')].filter((l) => !l.closest('[inert], [hidden]'));
  // A list draws only the rows in view: the row asked for is drawn first, wherever it is.
  const list = (path !== null && lists.find((l) => bringRow(l, path))) || lists.find((l) => bringRow(l, null));
  await tick();
  const row = list?.querySelector<HTMLElement>(':scope > li > button.open[tabindex="0"]');
  // In view: a focus given while the window comes back to the front does not scroll to it.
  row?.scrollIntoView({ block: 'nearest' });
  if (row) focusBack(row);
  else focusCenter(terminals);
}
