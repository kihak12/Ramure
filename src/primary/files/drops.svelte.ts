// What is dragged over the panes, from one of them or from the system, and what a drop does; the menus
// and the keyboard do the same (guidelines, 9.24).

import { ports, ramure } from '../app/ports';
import { errorText } from '../ui/errors';
import { toasts } from '../ui/toasts.svelte';
import { countOnWindows, fromSystem } from './drop';
import type { Files } from './files.svelte';
import { count } from '../../domain/hosts/model/types';
import { moves, neighbor, refusal, SYSTEM, whyNotNext, type Dragged, type Pane } from '../../domain/files/model/pane';
import { nameOf } from '../../domain/files/model/types';

export class Drops {
  drag = $state.raw<Dragged | null>(null);
  /** The paths of the drag from the system over the window, on Linux: null until they are known,
   *  and once it is dropped or gone. */
  outside = $state.raw<string[] | null>(null);

  #files: Files;

  constructor(files: Files) {
    this.#files = files;
  }

  /** A drag from the system, as a pane receives it: its names on Linux, its number on Windows.
   *  Null when it brings no file of this machine, or before its names are known; except at the
   *  drop, which reads its paths beside the page whatever the names said (`drop.ts`). */
  fromSystem(e: DragEvent, dropping = false): Dragged | null {
    if (!fromSystem(e)) return null;
    const counted = countOnWindows(e);
    if (counted !== null) return counted ? { paneKey: SYSTEM, names: [], count: counted } : null;
    if (this.outside?.length) return { paneKey: SYSTEM, names: this.outside.map(nameOf) };
    return dropping ? { paneKey: SYSTEM, names: [] } : null;
  }

  /** Why a drop of `dragged` into `dest` of `target` cannot be made; empty when it can. */
  refusal(dragged: Dragged, target: Pane, dest: string): string {
    return refusal(this.#files, dragged, target, dest);
  }

  /** What a drop would do: "Copy 3 items here", "Move 2 items into releases". */
  verb(dragged: Dragged, target: Pane, into: string | null, copy: boolean): string {
    const what = dragged.names.length === 1 ? dragged.names[0] : count(dragged.count ?? dragged.names.length, 'item');
    return `${moves(this.#files, dragged, target, copy) ? 'Move' : 'Copy'} ${what} ${into ? `into ${into}` : 'here'}`;
  }

  /** A drop, or "Copy to…" and "Move to…" of the menu of a row. */
  async drop(dragged: Dragged, target: Pane, dest: string, copy = false) {
    const source = this.#files.pane(dragged.paneKey);
    if (!source || refusal(this.#files, dragged, target, dest)) return;
    if (!moves(this.#files, dragged, target, copy)) return this.#files.card.start(() => ramure.transfers.copy(this.#files, source, target, dragged.names, dest));
    try {
      const left = await ramure.transfers.move(this.#files, source, dragged.names, dest);
      if (!left.length) return;
      const one = left.length === 1;
      toasts.warn(`${count(left.length, 'item')} ${one ? 'was' : 'were'} not moved`, `${left.join(', ')} already ${one ? 'exists' : 'exist'} in ${dest}.`);
    } catch (e) {
      toasts.err('The items could not be moved', errorText(e));
    }
  }

  /** Files dropped from the system onto the pane of a host: copied there (guidelines, 9.24). */
  async upload(paths: Promise<string[]>, target: Pane, dest: string) {
    // The window comes to the front, over the program the files came from.
    void ports.window.focus().catch(() => {});
    const sources = await paths;
    if (!sources.length) {
      toasts.err('Nothing was copied', 'Ramure could not read where the dropped files are. Drop them again, or copy them from a pane of this machine.');
      return;
    }
    await this.#files.card.start(async () => {
      const twice = await ramure.transfers.upload(this.#files, target, sources, dest);
      if (twice !== null) toasts.err('Nothing was copied', `Two items are called ${twice}. Drop them separately.`);
    });
  }

  /**
   * A double-click on a file, or Enter: a copy into the folder shown by the pane next to it, as a
   * drag does, after asking about a name already there. Never a move, even between two folders of
   * the same place.
   */
  send(pane: Pane, names: string[]) {
    const target = neighbor(this.#files.panes, pane);
    if (!target || !names.length) return;
    const dragged = { paneKey: pane.key, names };
    const why = whyNotNext(this.#files, dragged, target);
    if (why) {
      toasts.warn(names.length === 1 ? `${names[0]} was not copied` : `${count(names.length, 'item')} were not copied`, why);
      return;
    }
    void this.drop(dragged, target, target.path, true);
  }
}
