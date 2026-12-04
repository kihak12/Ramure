// The text comparator (guidelines, 9.29): its two texts, their comparison, the current difference,
// and what the toolbar, the bars of the texts and the palette do. The texts live in their editors
// (`ComparePane.svelte`), in memory only: never written to disk.
import type { EditorState } from '@codemirror/state';
import { invoke } from '@tauri-apps/api/core';
import { announcer } from '../ui/announce.svelte';
import { toasts } from '../ui/toasts.svelte';
import { compare, type Comparison, type Difference, type Options } from './diff';
import { formatJson, looksLikeJson } from './format';
import type { PaneInfo, Side } from './ComparePane.svelte';

/** What the comparator asks of the editor of a text. */
export interface PaneApi {
  text(): string;
  start(): string;
  lines(): string[];
  length(): number;
  lineCount(): number;
  replace(next: string, event: string): void;
  undo(): boolean;
  focus(at?: number): void;
  setInfo(info: PaneInfo | null): void;
  scroller(): HTMLElement | null;
  topOf(line: number): number;
  swapWith(other: { exchange: (state: EditorState) => EditorState }): void;
  exchange(state: EditorState): EditorState;
}

/** What the core says when the clipboard holds no text (`src-tauri/src/system.rs`). */
const EMPTY_CLIPBOARD = 'The clipboard holds no text.';

/** Past this size, in all, the texts are not compared (guidelines, 9.29). */
export const MAX_BYTES = 10_000_000;

const NAME: Record<Side, string> = { left: 'Left', right: 'Right' };

/** "whitespace is", "case is", "whitespace and case are": what is ignored, in a sentence. */
export const ignoredWords = (o: Options) => (o.whitespace && o.case ? 'whitespace and case are' : o.whitespace ? 'whitespace is' : 'case is');
const fmt = (n: number) => n.toLocaleString('en-US');

/** "lines 12 to 14 on the left", "line 3 on the right", "no line on the left". */
function where(from: number, to: number, side: Side) {
  const on = `on the ${side}`;
  if (to <= from) return `no line ${on}`;
  return to - from === 1 ? `line ${fmt(from + 1)} ${on}` : `lines ${fmt(from + 1)} to ${fmt(to)} ${on}`;
}
export const placeOf = (d: Difference) => `${where(d.fromA, d.toA, 'left')}, ${where(d.fromB, d.toB, 'right')}`;

interface TextState {
  lines: number;
  empty: boolean;
  json: boolean;
}

class Comparer {
  panes: Record<Side, PaneApi | null> = { left: null, right: null };
  comparison = $state.raw<Comparison | null>(null);
  /** The difference reached last, by F8, the arrows, the strip or the caret; -1 before one. */
  current = $state(-1);
  texts = $state<Record<Side, TextState>>({ left: { lines: 1, empty: true, json: false }, right: { lines: 1, empty: true, json: false } });
  tooLarge = $state(false);
  /** What does not count as a difference: off when the module opens, never kept (9.29). */
  options = $state<Options>({ whitespace: false, case: false });
  /** What alone differs, when ignoring it would leave nothing: said in the toolbar (9.29). */
  onlyDiffers = $state<'whitespace' | 'case' | 'both' | null>(null);
  /** No difference, and the same characters too: nothing was ignored to find them alike. */
  exact = $state(false);
  /** Why a text could not be formatted; gone as soon as it changes (guidelines, 9.29). */
  errors = $state<Record<Side, string>>({ left: '', right: '' });
  #timer = 0;
  /** The lines of the texts as last compared, and who faces whom. */
  #lines: Record<Side, string[]> = { left: [], right: [] };
  #partners: Record<Side, Int32Array> = { left: new Int32Array(0), right: new Int32Array(0) };

  /** A text changed: what it is now, then a comparison a moment after the typing stops. */
  changed(side: Side) {
    const pane = this.panes[side];
    if (!pane) return;
    this.texts[side] = { lines: pane.lineCount(), empty: pane.length() === 0, json: looksLikeJson(pane.start()) };
    if (this.errors[side]) this.errors[side] = '';
    window.clearTimeout(this.#timer);
    const size = (this.panes.left?.length() ?? 0) + (this.panes.right?.length() ?? 0);
    this.#timer = window.setTimeout(() => this.run(), size > 1_000_000 ? 400 : 150);
  }

  /** Compares the two texts as they are, at once. */
  run() {
    window.clearTimeout(this.#timer);
    const { left, right } = this.panes;
    if (!left || !right) return;
    this.tooLarge = left.length() + right.length() > MAX_BYTES;
    if (this.tooLarge || !left.length() || !right.length()) {
      this.comparison = null;
      this.current = -1;
      this.onlyDiffers = null;
      this.exact = false;
      left.setInfo(null);
      right.setInfo(null);
      return;
    }
    this.#lines = { left: left.lines(), right: right.lines() };
    const options = this.options;
    const comparison = compare(this.#lines.left, this.#lines.right, options);
    // Whitespace or case alone, which would show lines that look alike: said in the toolbar. Not
    // past 2 MB, where it would take as long again as the comparison.
    this.onlyDiffers = null;
    if (comparison.differences.length && left.length() + right.length() <= 2_000_000) {
      const none = (o: Options) => !compare(this.#lines.left, this.#lines.right, o).differences.length;
      if (!options.whitespace && none({ ...options, whitespace: true })) this.onlyDiffers = 'whitespace';
      else if (!options.case && none({ ...options, case: true })) this.onlyDiffers = 'case';
      else if (!options.whitespace && !options.case && none({ whitespace: true, case: true })) this.onlyDiffers = 'both';
    }
    this.exact = !comparison.differences.length && (!(options.whitespace || options.case) || left.text() === right.text());
    const partners = { left: new Int32Array(this.#lines.left.length).fill(-2), right: new Int32Array(this.#lines.right.length).fill(-2) };
    for (const d of comparison.differences) {
      for (const r of d.rows) {
        if (r.a !== null) partners.left[r.a] = r.b ?? -1;
        if (r.b !== null) partners.right[r.b] = r.a ?? -1;
      }
    }
    this.#partners = partners;
    this.comparison = comparison;
    if (this.current >= comparison.differences.length) this.current = comparison.differences.length - 1;
    this.#draw();
  }

  /** Gives each text what it draws: the lines facing it, its blanks, the current difference. */
  #draw() {
    const c = this.comparison;
    if (!c) return;
    const d = c.differences[this.current];
    const options = this.options;
    this.panes.left?.setInfo({ partner: this.#partners.left, other: (i) => this.#lines.right[i] ?? '', blanks: c.left, current: d ? [d.fromA, d.toA] : null, options });
    this.panes.right?.setInfo({ partner: this.#partners.right, other: (i) => this.#lines.left[i] ?? '', blanks: c.right, current: d ? [d.fromB, d.toB] : null, options });
  }

  /** Ignores whitespace, or case, or counts it again; the texts are compared again at once, and
   *  what that gives is said (guidelines, 9.29). */
  toggle(option: keyof Options) {
    this.options = { ...this.options, [option]: !this.options[option] };
    this.run();
    const c = this.comparison;
    if (!c) return;
    const n = c.differences.length;
    announcer.say(n ? `${fmt(n)} difference${n === 1 ? '' : 's'}` : this.exact ? 'The texts are identical.' : `The texts are identical when ${ignoredWords(this.options)} ignored.`);
  }

  /** Makes difference `i` the current one; `bring`: to the middle of the texts, and said. */
  goTo(i: number, bring = true) {
    const c = this.comparison;
    if (!c || i < 0 || i >= c.differences.length) return;
    if (this.current !== i) {
      this.current = i;
      this.#draw();
    }
    if (!bring) return;
    const d = c.differences[i];
    // The text that has lines in the difference says where it is; the other follows its scroll.
    const side: Side = d.toA > d.fromA ? 'left' : 'right';
    const pane = this.panes[side];
    const box = pane?.scroller();
    if (pane && box) {
      const top = pane.topOf(side === 'left' ? d.fromA : d.fromB);
      const bottom = pane.topOf(side === 'left' ? d.toA : d.toB);
      box.scrollTop = Math.max(0, (top + bottom) / 2 - box.clientHeight / 2);
    }
    announcer.say(`Difference ${fmt(i + 1)} of ${fmt(c.differences.length)}, ${placeOf(d)}`);
  }

  /** The next difference, or the previous one, around the ends (guidelines, 9.29). */
  step(by: 1 | -1) {
    const n = this.comparison?.differences.length ?? 0;
    if (!n) return;
    const at = this.current < 0 ? (by > 0 ? 0 : n - 1) : (this.current + by + n) % n;
    this.goTo(at);
  }

  /** The caret came to line `line` of a text: the difference it is in becomes the current one. */
  reached(side: Side, line: number) {
    const c = this.comparison;
    if (!c) return;
    const i = c.differences.findIndex((d) => (side === 'left' ? line >= d.fromA && line < d.toA : line >= d.fromB && line < d.toB));
    if (i >= 0) this.goTo(i, false);
  }

  // --- The actions of a text --------------------------------------------------------------

  /** Why "Format" cannot run on a text; empty when it can. */
  formatReason(side: Side) {
    const t = this.texts[side];
    if (t.empty) return 'Nothing to format.';
    if (!t.json) return 'Format works on JSON for now: this text does not start with “{” or “[”.';
    return '';
  }

  /**
   * Writes a JSON text again, indented; says where it is not valid. `text`: what it wrote, null
   * when it was already formatted; `ok`: false when it is not JSON, or not valid.
   */
  #format(side: Side): { ok: boolean; text: string | null } {
    const pane = this.panes[side];
    if (!pane || this.formatReason(side)) return { ok: false, text: null };
    const text = pane.text();
    const done = formatJson(text);
    if (!done.ok) {
      pane.focus(done.offset);
      this.errors[side] = `${NAME[side]} is not valid JSON: ${done.message}.`;
      return { ok: false, text: null };
    }
    if (done.text === text) return { ok: true, text: null };
    pane.replace(done.text, 'input.format');
    return { ok: true, text: done.text };
  }

  format(side: Side) {
    this.#format(side);
    // The keyboard goes back to the text, where Ctrl + Z undoes it; an error keeps its caret.
    if (!this.errors[side]) this.panes[side]?.focus();
    this.run();
  }

  /** Both texts; one notification offers to undo both at once (guidelines, 9.29). */
  formatBoth() {
    const left = this.#format('left');
    const right = this.#format('right');
    this.run();
    // An error keeps its caret in its text; otherwise the keyboard goes to the left text.
    if (!this.errors.left && !this.errors.right) this.panes.left?.focus();
    if (!left.ok || !right.ok || (left.text === null && right.text === null)) return;
    toasts.ok('Both sides formatted', '', {
      label: 'Undo',
      run: () => {
        // Only a text formatted, and still as formatted: one typed into since keeps its typing.
        if (left.text !== null && this.panes.left?.text() === left.text) this.panes.left.undo();
        if (right.text !== null && this.panes.right?.text() === right.text) this.panes.right.undo();
        this.run();
      },
    });
  }

  async paste(side: Side) {
    const pane = this.panes[side];
    if (!pane) return;
    let text: string;
    try {
      // From the core: the webview of Linux does not let a page read the clipboard.
      text = await invoke<string>('clipboard_text');
    } catch (e) {
      const why = typeof e === 'string' ? e : String(e);
      // Nothing to paste is not a failure to read: Ctrl + V would not help either.
      if (why === EMPTY_CLIPBOARD) toasts.err('Nothing to paste', 'The clipboard holds no text: copy one first.');
      else toasts.err('Could not read the clipboard', `${why} Paste with Ctrl + V in the text.`);
      pane.focus();
      return;
    }
    pane.replace(text, 'input.paste');
    pane.focus();
    this.run();
  }

  async copy(side: Side) {
    const pane = this.panes[side];
    if (!pane) return;
    try {
      await navigator.clipboard.writeText(pane.text());
      toasts.ok(`${NAME[side]} text copied`);
    } catch {
      toasts.err(`Could not copy the ${side} text`, 'The clipboard refused it. Select the text and copy it with Ctrl + C.');
    }
    // The keyboard goes into the text, as after a paste or a clear (guidelines, 9.29).
    pane.focus();
  }

  clear(side: Side) {
    const pane = this.panes[side];
    if (!pane || !pane.length()) return;
    pane.replace('', 'delete.clear');
    pane.focus();
    this.run();
    toasts.ok(`${NAME[side]} text cleared`, '', {
      label: 'Undo',
      run: () => {
        if (pane.length() === 0) pane.undo();
        this.run();
      },
    });
  }

  /** Exchanges the two texts, each with its history (guidelines, 9.29). */
  swap() {
    const { left, right } = this.panes;
    if (!left || !right) return;
    left.swapWith(right);
    this.errors = { left: '', right: '' };
    this.changed('left');
    this.changed('right');
    this.run();
  }
}

export const comparer = new Comparer();
