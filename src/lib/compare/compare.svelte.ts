// The text comparator (guidelines, 9.29): its two texts, their comparison, the current difference,
// and what the toolbar, the bars of the texts and the palette do. The texts live in their editors
// (`ComparePane.svelte`), in memory only: never written to disk.
import type { EditorState } from '@codemirror/state';
import { invoke } from '@tauri-apps/api/core';
import { announcer } from '../ui/announce.svelte';
import { toasts } from '../ui/toasts.svelte';
import type { Comparison, Difference, Options } from './diff';
import { work, type Answer, type Question, type Sent } from './work';
import CompareWorker from './compare.worker.ts?worker';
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

/** Past this size, in all, the texts are not compared (guidelines, 9.29). The sizes count
 *  characters, a million to the MB, as a text in English weighs. */
export const MAX_BYTES = 20_000_000;
/** Up to this size, in all, the texts are compared a moment after each change; past it, once
 *  the typing has stopped for longer (guidelines, 9.29). */
const LIVE_BYTES = 1_000_000;
/** What the toolbar says, and a screen reader hears, when the texts are not compared (9.29). */
export const TOO_LARGE = 'These texts are too large to compare: shorten them to 20 MB in all.';
export const FAILED = 'These texts could not be compared. Change one to try again.';
/** A comparison longer than this says so in the toolbar: "Comparing…" (9.29). */
const SLOW_MS = 300;

const NAME: Record<Side, string> = { left: 'Left', right: 'Right' };

/** "whitespace is", "case is", "whitespace and case are": what is ignored, in a sentence. */
export const ignoredWords = (o: Options) => (o.whitespace && o.case ? 'whitespace and case are' : o.whitespace ? 'whitespace is' : 'case is');
/** One formatter for every count: making one per number is slow, past a thousand marks. */
const numbers = new Intl.NumberFormat('en-US');
export const fmt = (n: number) => numbers.format(n);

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
  /** The options of the comparison shown: what its sentence says was ignored. */
  comparedWith = $state<Options>({ whitespace: false, case: false });
  /** A comparison has been running for more than 300 ms, or a first one is due on texts past
   *  1 MB, with nothing of a last one to keep: the toolbar says so (9.29). */
  comparing = $state(false);
  /** The last comparison failed: the toolbar says so until a text or an option changes (9.29). */
  failed = $state(false);
  /** Why a text could not be formatted; gone as soon as it changes (guidelines, 9.29). */
  errors = $state<Record<Side, string>>({ left: '', right: '' });
  #timer = 0;
  /** The number of the last question asked: an older answer is dropped. */
  #asked = 0;
  /** The question the worker is on, if any: a newer one stops it. */
  #working = 0;
  #worker: Worker | null | undefined;
  /** Who waits for the answer to each question; null: it failed. */
  #answers = new Map<number, (answer: Answer | null) => void>();
  #slow = 0;
  /** The lines of the texts as last compared, and who faces whom. */
  #lines: Record<Side, string[]> = { left: [], right: [] };
  #partners: Record<Side, Int32Array> = { left: new Int32Array(0), right: new Int32Array(0) };

  /** A text changed: what it is now, then a comparison a moment after the typing stops. */
  changed(side: Side) {
    const pane = this.panes[side];
    if (!pane) return;
    this.texts[side] = { lines: pane.lineCount(), empty: pane.length() === 0, json: looksLikeJson(pane.start()) };
    if (this.errors[side]) this.errors[side] = '';
    // A change is the new try a failure asks for: its sentence goes at once.
    this.failed = false;
    window.clearTimeout(this.#timer);
    const left = this.panes.left?.length() ?? 0;
    const right = this.panes.right?.length() ?? 0;
    const size = left + right;
    // An empty text, or texts past the limit, leave nothing to compare: the toolbar says so at
    // once, never beside a counter that no longer holds (9.29). Once this change is drawn: an
    // editor takes no new change while it reports one.
    if (!left || !right || size > MAX_BYTES) {
      queueMicrotask(() => void this.run());
      return;
    }
    // Back under the limit, the refusal goes at once; the comparison comes once the typing stops,
    // or at once for a first one up to 1 MB: nothing of a last one stands meanwhile (9.29).
    this.tooLarge = false;
    if (this.#first(size)) this.comparing = true;
    const wait = size > LIVE_BYTES ? 600 : this.comparison ? 150 : 0;
    this.#timer = window.setTimeout(() => void this.run(), wait);
  }

  /** Compares the two texts as they are, at once, apart from the interface; resolves once the
   *  answer is drawn, or once the texts need none. A question that a newer one replaces never
   *  resolves: what it would have said is not said (guidelines, 9.29). */
  run(): Promise<void> {
    window.clearTimeout(this.#timer);
    const { left, right } = this.panes;
    if (!left || !right) return Promise.resolve();
    const size = left.length() + right.length();
    const wasTooLarge = this.tooLarge;
    this.tooLarge = size > MAX_BYTES;
    this.failed = false;
    if (this.tooLarge || !left.length() || !right.length()) {
      // A question still out has no answer to give any more.
      this.#asked++;
      this.#settle();
      this.#clear();
      // A refusal is heard at once, once, when it begins (11).
      if (this.tooLarge && !wasTooLarge) announcer.say(TOO_LARGE, true);
      return Promise.resolve();
    }
    const lines = { left: left.lines(), right: right.lines() };
    const question: Question = { id: ++this.#asked, left: lines.left, right: lines.right, options: { ...this.options }, size };
    window.clearTimeout(this.#slow);
    if (this.#first(size)) {
      this.comparing = true;
    } else {
      this.#slow = window.setTimeout(() => {
        if (this.#asked === question.id) this.comparing = true;
      }, SLOW_MS);
    }
    return this.#ask(question).then((answer) => {
      if (!answer || answer.id !== this.#asked) return;
      this.#settle();
      this.#lines = lines;
      this.#partners = answer.partners;
      this.onlyDiffers = answer.onlyDiffers;
      this.exact = answer.exact;
      this.comparedWith = question.options;
      this.comparison = answer.comparison;
      if (this.current >= answer.comparison.differences.length) this.current = answer.comparison.differences.length - 1;
      this.#draw();
    });
  }

  /** No comparison to keep in the toolbar meanwhile, and one that takes time: past 1 MB, the
   *  first comparison of two texts says so at once, rather than leave the toolbar empty (9.29). */
  #first(size: number) {
    return !this.comparison && size > LIVE_BYTES;
  }

  /** The comparison of question `id` failed. If it is the last asked, the marks of the last one
   *  go, since they no longer match the texts, and the toolbar says so (guidelines, 9.29). */
  #fail(id: number, why: unknown) {
    console.error('The comparison failed:', why);
    if (id !== this.#asked) return;
    this.#settle();
    this.#clear();
    this.failed = true;
    announcer.say(FAILED, true);
  }

  /** No comparison is running any more: "Comparing…" goes. */
  #settle() {
    window.clearTimeout(this.#slow);
    this.comparing = false;
  }

  /** No comparison to show: the marks go from the texts. */
  #clear() {
    if (!this.comparison) return;
    this.comparison = null;
    this.current = -1;
    this.onlyDiffers = null;
    this.exact = false;
    this.panes.left?.setInfo(null);
    this.panes.right?.setInfo(null);
  }

  /** Asks the worker; where none can start, compares at once. A question the worker is still on
   *  is dropped with the worker, which a new one replaces. */
  #ask(question: Question): Promise<Answer | null> {
    if (this.#worker && this.#working) {
      this.#worker.terminate();
      this.#worker = undefined;
      this.#answers.clear();
    }
    if (this.#worker === undefined) {
      try {
        const worker = new CompareWorker();
        worker.onmessage = (event: MessageEvent<Answer>) => {
          this.#working = 0;
          this.#answers.get(event.data.id)?.(event.data);
          this.#answers.delete(event.data.id);
        };
        // A comparison that fails gives no answer, and the next question starts a new worker.
        worker.onerror = (event) => {
          event.preventDefault();
          worker.terminate();
          if (this.#worker === worker) this.#worker = undefined;
          const failed = this.#working;
          this.#working = 0;
          const waiting = this.#answers.get(failed);
          this.#answers.clear();
          this.#fail(failed, event.message);
          waiting?.(null);
        };
        this.#worker = worker;
      } catch {
        this.#worker = null;
      }
    }
    const worker = this.#worker;
    if (!worker) {
      try {
        return Promise.resolve(work(question));
      } catch (e) {
        this.#fail(question.id, e);
        return Promise.resolve(null);
      }
    }
    return new Promise((resolve) => {
      this.#answers.set(question.id, resolve);
      this.#working = question.id;
      // Each text whole: one string is copied to the worker much faster than its lines one by one.
      const sent: Sent = { ...question, left: question.left.join('\n'), right: question.right.join('\n') };
      worker.postMessage(sent);
    });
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
    void this.run().then(() => {
      const c = this.comparison;
      if (!c) return;
      const n = c.differences.length;
      announcer.say(n ? `${fmt(n)} difference${n === 1 ? '' : 's'}` : this.exact ? 'The texts are identical.' : `The texts are identical when ${ignoredWords(this.options)} ignored.`);
    });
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
    void this.run();
  }

  /** Both texts; one notification offers to undo both at once (guidelines, 9.29). */
  formatBoth() {
    const left = this.#format('left');
    const right = this.#format('right');
    void this.run();
    // An error keeps its caret in its text; otherwise the keyboard goes to the left text.
    if (!this.errors.left && !this.errors.right) this.panes.left?.focus();
    if (!left.ok || !right.ok || (left.text === null && right.text === null)) return;
    toasts.ok('Both sides formatted', '', {
      label: 'Undo',
      run: () => {
        // Only a text formatted, and still as formatted: one typed into since keeps its typing.
        if (left.text !== null && this.panes.left?.text() === left.text) this.panes.left.undo();
        if (right.text !== null && this.panes.right?.text() === right.text) this.panes.right.undo();
        void this.run();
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
    void this.run();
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
    void this.run();
    toasts.ok(`${NAME[side]} text cleared`, '', {
      label: 'Undo',
      run: () => {
        if (pane.length() === 0) pane.undo();
        void this.run();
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
    void this.run();
  }
}

export const comparer = new Comparer();
