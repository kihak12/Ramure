// The files opened in another program: the copies of those of a server are watched, and their changes
// sent back once asked for (guidelines, 9.24, "Opening a file").

import { tick } from 'svelte';
import { ports, ramure } from '../app/ports';
import { prefs, savePrefs } from '../settings/prefs.svelte';
import { dialogs } from '../ui/dialogs.svelte';
import { errorText } from '../ui/errors';
import { focusBack } from '../ui/focus';
import { toasts } from '../ui/toasts.svelte';
import type { Files } from './files.svelte';
import { exceptionFor, matchFor, withException } from '../../domain/files/model/opening';
import type { Pane } from '../../domain/files/model/pane';
import { isRunning, type Transfer } from '../../domain/files/model/transfer';
import { joinPath, type Entry } from '../../domain/files/model/types';
import { unsentLines, unsentOf, unsentSentence, type Watch } from '../../domain/files/model/watch';

export class OpenedFiles {
  /** Files of a server opened in another program, and watched (guidelines, 9.24). */
  watches = $state<Watch[]>([]);
  /** The rows of a file of a server being downloaded to be opened: `${paneKey}:${path}`. */
  opening = $state<string[]>([]);
  /** The question of each file whose changes wait: its notification. */
  #asked = new Map<number, number>();

  #files: Files;

  constructor(files: Files) {
    this.#files = files;
  }

  /**
   * "Open": a file of this machine, in the program of its exception, else in the text editor if it
   * is text, else in the program of the system (guidelines, 9.24, "Opening a file").
   */
  async open(pane: Pane, entry: Entry, program?: string) {
    try {
      await ramure.copies.open(this.#files, pane, entry, { program, rules: prefs.openWith, editor: prefs.textEditor.trim() || null });
    } catch (e) {
      toasts.err(`Could not open ${entry.name}`, errorText(e));
    }
  }

  /** The watch of a row, if its file is opened in another program. */
  watchOf(pane: Pane, name: string): Watch | undefined {
    const remote = joinPath(pane.path, name);
    return this.watches.find((w) => w.paneKey === pane.key && w.remote === remote);
  }

  /** The question of a file whose changes wait: one per file. */
  ask(w: Watch) {
    if (toasts.shown(this.#asked.get(w.id) ?? null)) return;
    const toast = toasts.ask(`Send the changes to ${w.label}?`, w.remote, {
      label: 'Send changes',
      run: () => {
        const t = this.#files.card.rows.find((x) => x.watch === w.id && x.state === 'waiting');
        if (t) void this.send(t);
      },
    });
    this.#asked.set(w.id, toast);
    // Behind the other program, Ramure asks for attention in the taskbar, without taking the focus.
    if (!document.hasFocus()) ports.window.askAttention();
  }

  #unask(watch: number | undefined) {
    if (watch === undefined) return;
    const toast = this.#asked.get(watch);
    if (toast !== undefined) toasts.dismiss(toast);
    this.#asked.delete(watch);
  }

  /** "Send changes": the copy replaces the file on the server, through the card (guidelines, 9.24). */
  async send(t: Transfer) {
    if (isRunning(t)) return;
    this.#unask(t.watch);
    if (!(await ramure.copies.send(this.#files, t))) await this.backToSend(t);
  }

  /** The button pressed is gone, that of the row while it read or that of the question: the keyboard
   *  goes to the row that still waits, rather than nowhere (guidelines, 11). */
  async backToSend(t: Transfer) {
    await tick();
    if (!document.activeElement || document.activeElement === document.body) focusBack(document.querySelector<HTMLElement>(`[data-send="${t.id}"]`));
  }

  /** "Stop watching": asked first while changes are not sent; the copy stays (guidelines, 9.24). */
  async stop(w: Watch) {
    if (w.pending) {
      const sure = await dialogs.confirm({
        title: `Stop watching ${w.name}?`,
        body: `Your changes were not sent to ${w.label}. Your copy stays at ${w.copy}.`,
        confirmLabel: 'Stop watching',
        danger: true,
      });
      if (!sure) return;
    }
    this.#unwatch([w]);
  }

  #unwatch(watches: Watch[]) {
    for (const w of watches) this.#unask(w.id);
    ramure.copies.stop(this.#files, watches);
  }

  /** Every change not sent, one line each, for "Quit Ramure?" and a restart (guidelines, 9.24). */
  get unsent(): string[] {
    return unsentLines(this.watches);
  }

  /** Before a pane shows another place: asked first while a change waits (guidelines, 9.24). */
  async mayLeave(pane: Pane): Promise<boolean> {
    const unsent = unsentOf(this.watches, pane);
    if (!unsent.length) return true;
    return dialogs.confirm({
      title: `Leave ${this.#files.label(pane)}?`,
      body: unsentSentence(unsent, 'Leaving stops watching'),
      confirmLabel: 'Leave',
      danger: true,
    });
  }

  /** On quitting: the copies with nothing to send are deleted; the others stay (guidelines, 9.24). */
  clean() {
    return ramure.copies.clean(this.#files);
  }

  /** The files a pane opened elsewhere are no longer watched: it closes or shows another place.
   *  Their copies stay (guidelines, 9.24). */
  forget(pane: Pane) {
    this.#unwatch(this.watches.filter((w) => w.paneKey === pane.key));
  }

  stopOf(t: Transfer) {
    const w = this.watches.find((x) => x.id === t.watch);
    return w ? this.stop(w) : this.#files.card.dismiss(t);
  }

  /** "Open with…": a program for this file, and, asked for, for every file of its kind (9.24). */
  async openWith(pane: Pane, entry: Entry) {
    const always = matchFor(entry.name);
    const answers = await dialogs.ask({
      title: `Open ${entry.name} with…`,
      fields: [
        { name: 'program', label: 'Program', type: 'text', mono: true, required: true, value: exceptionFor(entry.name, prefs.openWith) ?? '', hint: 'A program name, such as code, or its path.', browse: () => ports.picker.file({ title: 'Choose a program' }) },
        { name: 'always', label: always.label, type: 'checkbox', value: false },
      ],
      confirmLabel: 'Open',
      check: async (values) => {
        const program = String(values.program).trim();
        return (await ports.desktop.programFound(program)) ? null : `No program named ${program} was found.`;
      },
    });
    if (!answers) return;
    const program = String(answers.program).trim();
    if (answers.always) savePrefs({ openWith: withException(prefs.openWith, always.match, program) });
    await this.open(pane, entry, program);
  }
}
