// The text comparator (guidelines, 9.29): its comparisons, one per tab, each with its two texts,
// their comparison, the current difference, and what the toolbar, the bars of the texts and the
// palette do. The comparison shown has the two editors (`ComparePane.svelte`); the others keep
// their texts as editor states. All of it in memory only: never written to disk.
import type { EditorState, StateEffect } from '@codemirror/state';
import { invoke } from '@tauri-apps/api/core';
import { announcer } from '../ui/announce.svelte';
import { toasts } from '../ui/toasts.svelte';
import type { Comparison, Difference, Options } from '../../domain/compare/model/diff';
import { work, type Answer, type Question, type Sent } from '../../domain/compare/model/work';
import CompareWorker from '../../secondary/worker/compare.worker.ts?worker';
import { formatJson, looksLikeJson, type Formatted } from '../../domain/compare/model/format';
import { formatSql, looksLikeSql } from '../../domain/compare/model/sql';
import { formatXml, looksLikeXml } from '../../domain/compare/model/xml';
import { copyOf, type Copy } from '../../domain/compare/model/copy';
import type { PaneInfo, Side } from './ComparePane.svelte';

/** What the comparator asks of the editor of a text. */
export interface PaneApi {
  text(): string;
  start(): string;
  lines(): string[];
  length(): number;
  lineCount(): number;
  replace(next: string, event: string): void;
  /** Lines `from` to `to` (excluded), from 0. */
  slice(from: number, to: number): string[];
  /** Copies, in one step of its history; `caret`: the caret to the end of the last one. */
  edit(copies: Copy[], caret: boolean): void;
  /** Tints the lines of the difference under the mouse; null: none. */
  hover(span: [number, number] | null): void;
  undo(): boolean;
  focus(at?: number): void;
  setInfo(info: PaneInfo | null): void;
  scroller(): HTMLElement | null;
  topOf(line: number): number;
  swapWith(other: { exchange: (state: EditorState) => EditorState }): void;
  exchange(state: EditorState): EditorState;
  /** A new empty text, with its own history. */
  blank(): EditorState;
  /** Where the text is scrolled, to give back with `restore`. */
  snapshot(): StateEffect<unknown> | null;
  restore(snapshot: StateEffect<unknown> | null): void;
}

/** The two editors, shared by the comparisons: the one shown has them (guidelines, 9.29). */
export const panes: Record<Side, PaneApi | null> = { left: null, right: null };

/** What the core says when the clipboard holds no text (`src-tauri/src/domain/desktop/`). */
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
const OTHER: Record<Side, Side> = { left: 'right', right: 'left' };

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

/** The languages "Format" writes again (guidelines, 9.29), as the bar of a text names them. */
export type Language = 'json' | 'sql' | 'xml';
export const LANGUAGE: Record<Language, string> = { json: 'JSON', sql: 'SQL', xml: 'XML' };
const FORMAT: Record<Language, (text: string) => Formatted> = { json: formatJson, sql: formatSql, xml: formatXml };

/** The language a text reads as, from its start: each starts in its own way, JSON with "{" or
 *  "[", XML with "<", SQL with a word. */
export const languageOf = (start: string): Language | null =>
  looksLikeJson(start) ? 'json' : looksLikeXml(start) ? 'xml' : looksLikeSql(start) ? 'sql' : null;

interface TextState {
  lines: number;
  empty: boolean;
  language: Language | null;
}

// --- The worker, shared by the comparisons ------------------------------------------------

let worker: Worker | null | undefined;
/** The question the worker is on, if any: a newer one stops it. */
let working = 0;
/** The number of the last question asked, of any comparison: an answer says which it answers. */
let asked = 0;
/** Who waits for the answer to each question. */
const waiting = new Map<number, { answer: (answer: Answer) => void; fail: (why: unknown) => void }>();

/** Asks the worker; where none can start, compares at once. A question the worker is still on is
 *  dropped with the worker, which a new one replaces: its promise never settles. */
function ask(question: Question): Promise<Answer> {
  if (worker && working) {
    worker.terminate();
    worker = undefined;
    waiting.clear();
  }
  if (worker === undefined) {
    try {
      const started = new CompareWorker();
      started.onmessage = (event: MessageEvent<Answer>) => {
        working = 0;
        const wait = waiting.get(event.data.id);
        waiting.delete(event.data.id);
        wait?.answer(event.data);
      };
      // A comparison that fails gives no answer, and the next question starts a new worker.
      started.onerror = (event) => {
        event.preventDefault();
        started.terminate();
        if (worker === started) worker = undefined;
        const wait = waiting.get(working);
        working = 0;
        waiting.clear();
        wait?.fail(event.message);
      };
      worker = started;
    } catch {
      worker = null;
    }
  }
  const running = worker;
  if (!running) {
    try {
      return Promise.resolve(work(question));
    } catch (e) {
      return Promise.reject(e);
    }
  }
  return new Promise((answer, fail) => {
    waiting.set(question.id, { answer, fail });
    working = question.id;
    // Each text whole: one string is copied to the worker much faster than its lines one by one.
    const sent: Sent = { ...question, left: question.left.join('\n'), right: question.right.join('\n') };
    running.postMessage(sent);
  });
}

// --- A comparison ---------------------------------------------------------------------------

/** One comparison, the content of a tab (guidelines, 9.29). What it does to its texts, it does
 *  while it is shown: only the comparison shown has the editors. */
export class CompareTab {
  readonly id: number;
  /** Its number, in its name by default: "Comparison 2"; 1 is "Comparison". */
  number = $state(1);
  /** The name given by the user; empty: its own, "Comparison 2". */
  name = $state('');
  comparison = $state.raw<Comparison | null>(null);
  /** The difference reached last, by F8, the arrows, the strip or the caret; -1 before one. */
  current = $state(-1);
  texts = $state<Record<Side, TextState>>({ left: { lines: 1, empty: true, language: null }, right: { lines: 1, empty: true, language: null } });
  tooLarge = $state(false);
  /** What does not count as a difference: off in a new comparison, never kept (9.29). */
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
  /** The number of differences of the last comparison, for its tab, kept when the comparison is
   *  let go; null when there is none to say (9.29). */
  found = $state<number | null>(null);
  /** A text changed since the comparison shown: the channel of the copies waits for the next
   *  one, and so does a copy (guidelines, 9.29). */
  edited = $state(false);
  /** The difference under the mouse, its lines tinted and its buttons shown; -1 for none. */
  hovered = $state(-1);
  /** Its texts while it is not shown; null for one never shown. */
  states: Record<Side, EditorState> | null = null;
  /** Where its texts were scrolled when it was left. */
  scroll: Record<Side, StateEffect<unknown> | null> | null = null;
  #timer = 0;
  /** The number of its last question: an older answer is dropped. */
  #asked = 0;
  /** A question is out, or due once the typing stops. */
  #busy = false;
  /** Left while compared, or its comparison let go: compared again when shown. */
  #stale = false;
  /** Its texts carry marks: they go when there is no comparison to show. */
  #marked = false;
  #slow = 0;
  /** A comparison is due once the typing stops. */
  #due = false;
  /** The copies that wait for the comparison of the texts as they are. */
  #ready: (() => void)[] = [];
  /** The changes made to either text, counted: the last copy is undone from anywhere while it is
   *  the last of them (9.29). */
  #edits = 0;
  #lastCopy: { side: Side; edits: number; at: number } | null = null;
  /** The lines of the texts as last compared, and who faces whom. */
  #lines: Record<Side, string[]> = { left: [], right: [] };
  #partners: Record<Side, Int32Array> = { left: new Int32Array(0), right: new Int32Array(0) };

  constructor(id: number, number: number) {
    this.id = id;
    this.number = number;
  }

  /** Its own name, by its number: "Comparison", "Comparison 2". */
  get ownTitle() {
    return this.number === 1 ? 'Comparison' : `Comparison ${this.number}`;
  }

  /** Its name as the tab says it. */
  get title() {
    return this.name || this.ownTitle;
  }

  /** Both texts are empty: nothing would be lost by closing it. */
  get empty() {
    return this.texts.left.empty && this.texts.right.empty;
  }

  /** What its tab says of it, after its name: "7 differences", "the texts are identical". */
  get state() {
    if (this.found === null) return '';
    if (this.found) return `${fmt(this.found)} difference${this.found === 1 ? '' : 's'}`;
    return 'the texts are identical';
  }

  /** A text changed: what it is now, then a comparison a moment after the typing stops. */
  changed(side: Side) {
    const pane = panes[side];
    if (!pane) return;
    this.texts[side] = { lines: pane.lineCount(), empty: pane.length() === 0, language: languageOf(pane.start()) };
    if (this.errors[side]) this.errors[side] = '';
    this.#edits++;
    // The marks follow the typing, the buttons of the copies wait for the next comparison; the
    // tint of the difference under the mouse went with the change (9.29).
    this.edited = true;
    if (this.hovered >= 0) {
      this.hovered = -1;
      // The other text keeps its tint until told, once this change is drawn: an editor takes no
      // new change while it reports one.
      queueMicrotask(() => {
        panes.left?.hover(null);
        panes.right?.hover(null);
      });
    }
    // A change is the new try a failure asks for: its sentence goes at once.
    this.failed = false;
    window.clearTimeout(this.#timer);
    const left = panes.left?.length() ?? 0;
    const right = panes.right?.length() ?? 0;
    const size = left + right;
    // An empty text, or texts past the limit, leave nothing to compare: the toolbar says so at
    // once, never beside a counter that no longer holds (9.29). Once this change is drawn: an
    // editor takes no new change while it reports one.
    if (!left || !right || size > MAX_BYTES) {
      queueMicrotask(() => {
        if (comparisons.active === this) void this.run();
      });
      return;
    }
    // Back under the limit, the refusal goes at once; the comparison comes once the typing stops,
    // or at once for a first one up to 1 MB: nothing of a last one stands meanwhile (9.29).
    this.tooLarge = false;
    if (this.#first(size)) this.comparing = true;
    const wait = size > LIVE_BYTES ? 600 : this.comparison ? 150 : 0;
    this.#busy = true;
    this.#due = true;
    this.#timer = window.setTimeout(() => void this.run(), wait);
  }

  /** Compares the two texts as they are, at once, apart from the interface; resolves once the
   *  answer is drawn, or once the texts need none. A question that a newer one replaces never
   *  resolves: what it would have said is not said (guidelines, 9.29). */
  run(): Promise<void> {
    window.clearTimeout(this.#timer);
    this.#due = false;
    const { left, right } = panes;
    if (!left || !right) return Promise.resolve();
    this.#stale = false;
    const size = left.length() + right.length();
    const wasTooLarge = this.tooLarge;
    this.tooLarge = size > MAX_BYTES;
    this.failed = false;
    if (this.tooLarge || !left.length() || !right.length()) {
      // A question still out has no answer to give any more.
      this.#asked = 0;
      this.#busy = false;
      this.#settle();
      this.#clear();
      // A refusal is heard at once, once, when it begins (11).
      if (this.tooLarge && !wasTooLarge) announcer.say(TOO_LARGE, true);
      return Promise.resolve();
    }
    const lines = { left: left.lines(), right: right.lines() };
    const question: Question = { id: ++asked, left: lines.left, right: lines.right, options: { ...this.options }, size };
    const edits = this.#edits;
    this.#asked = question.id;
    this.#busy = true;
    window.clearTimeout(this.#slow);
    if (this.#first(size)) {
      this.comparing = true;
    } else {
      this.#slow = window.setTimeout(() => {
        if (this.#asked === question.id) this.comparing = true;
      }, SLOW_MS);
    }
    return ask(question).then(
      (answer) => {
        // Dropped: by a newer question, or because the comparison is no longer shown.
        if (answer.id !== this.#asked) return new Promise<void>(() => {});
        this.#busy = false;
        this.#settle();
        this.#lines = lines;
        this.#partners = answer.partners;
        this.onlyDiffers = answer.onlyDiffers;
        this.exact = answer.exact;
        this.comparedWith = question.options;
        this.comparison = answer.comparison;
        this.found = answer.comparison.differences.length;
        if (this.current >= answer.comparison.differences.length) this.current = answer.comparison.differences.length - 1;
        this.#draw();
        // Typed into since the question: the copies wait for the next answer.
        if (this.#edits === edits) this.#fresh();
      },
      (why) => this.#fail(question.id, why),
    );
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
    this.#busy = false;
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

  /** The comparison shown is that of the texts as they are, or there is none: the copies that
   *  waited for it go on. */
  #fresh() {
    this.edited = false;
    const ready = this.#ready;
    this.#ready = [];
    for (const go of ready) go();
  }

  /** Resolves once the comparison shown is that of the texts as they are; one due once the typing
   *  stops is asked at once (guidelines, 9.29). */
  #whenFresh(): Promise<void> {
    if (!this.edited) return Promise.resolve();
    return new Promise((go) => {
      this.#ready.push(go);
      if (this.#due) void this.run();
    });
  }

  /** No comparison to show: the marks go from the texts, and the state from the tab. */
  #clear() {
    this.#fresh();
    this.found = null;
    if (!this.comparison && !this.#marked) return;
    this.comparison = null;
    this.current = -1;
    this.onlyDiffers = null;
    this.exact = false;
    this.#marked = false;
    panes.left?.setInfo(null);
    panes.right?.setInfo(null);
  }

  /** Gives each text what it draws: the lines facing it, its blanks, the current difference. */
  #draw() {
    const c = this.comparison;
    if (!c) return;
    const d = c.differences[this.current];
    const options = this.options;
    this.#marked = true;
    panes.left?.setInfo({ partner: this.#partners.left, other: (i) => this.#lines.right[i] ?? '', blanks: c.left, current: d ? [d.fromA, d.toA] : null, options });
    panes.right?.setInfo({ partner: this.#partners.right, other: (i) => this.#lines.left[i] ?? '', blanks: c.right, current: d ? [d.fromB, d.toB] : null, options });
  }

  /**
   * It is no longer shown: a question out, or due, is dropped, and asked again when it is shown.
   * Past 1 MB, its comparison goes too, which is the weight of its texts again: its texts keep
   * their blanks, so that they are scrolled as they were, and its tab keeps its count (9.29).
   */
  leave() {
    window.clearTimeout(this.#timer);
    if (this.#busy) this.#stale = true;
    this.#asked = 0;
    this.#busy = false;
    this.#settle();
    // A copy waiting for its comparison is not made in the texts of another (9.29).
    this.#ready = [];
    this.hover(-1);
    this.scroll = { left: panes.left?.snapshot() ?? null, right: panes.right?.snapshot() ?? null };
    const c = this.comparison;
    const size = (panes.left?.length() ?? 0) + (panes.right?.length() ?? 0);
    if (!c || size <= LIVE_BYTES) return;
    this.comparison = null;
    this.#lines = { left: [], right: [] };
    this.#partners = { left: new Int32Array(0), right: new Int32Array(0) };
    const none = new Int32Array(0);
    panes.left?.setInfo({ partner: none, other: () => '', blanks: c.left, current: null, options: this.options });
    panes.right?.setInfo({ partner: none, other: () => '', blanks: c.right, current: null, options: this.options });
    this.#stale = true;
  }

  /** It is shown again: where its texts were scrolled, and its comparison if it went. */
  enter() {
    panes.left?.restore(this.scroll?.left ?? null);
    panes.right?.restore(this.scroll?.right ?? null);
    if (this.#stale) void this.run();
  }

  /** Ignores whitespace, or case, or counts it again; the texts are compared again at once, and
   *  what that gives is said (guidelines, 9.29). */
  toggle(option: keyof Options) {
    this.options = { ...this.options, [option]: !this.options[option] };
    void this.run().then(() => {
      const c = this.comparison;
      if (!c) return;
      const n = c.differences.length;
      announcer.say(n ? `${fmt(n)} difference${n === 1 ? '' : 's'}` : this.#identical());
    });
  }

  /** The sentence of texts with no difference left (guidelines, 9.29). */
  #identical() {
    return this.exact ? 'The texts are identical.' : `The texts are identical when ${ignoredWords(this.comparedWith)} ignored.`;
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
    const pane = panes[side];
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

  // --- Copying a difference (guidelines, 9.29) ----------------------------------------------

  /** Makes difference `i` the one under the mouse: its lines tinted on both sides, its buttons
   *  shown; -1 for none. */
  hover(i: number) {
    const d = i >= 0 ? this.comparison?.differences[i] : undefined;
    const at = d ? i : -1;
    if (this.hovered === at) return;
    this.hovered = at;
    panes.left?.hover(d ? [d.fromA, d.toA] : null);
    panes.right?.hover(d ? [d.fromB, d.toB] : null);
  }

  /** Why the current difference cannot be copied, as a fragment of the palette; empty when it can. */
  get copyReason() {
    if (!this.comparison?.differences.length) return 'no difference';
    return this.current < 0 ? 'no current difference' : '';
  }

  /**
   * Copies difference `at`, the current one by default, to side `to`: the lines of the other side,
   * as written, take the place of its own there, in one step of its history. `by` the keyboard,
   * the difference that takes its place comes to the middle of the texts and is said; by the
   * mouse, the keyboard goes to the text changed, its caret at the end of the lines copied.
   */
  async copyDifference(to: Side, by: 'key' | 'mouse', at?: number) {
    await this.#whenFresh();
    if (comparisons.active !== this) return;
    const i = at ?? this.current;
    const d = this.comparison?.differences[i];
    const pane = panes[to];
    const source = panes[OTHER[to]];
    if (!d || !pane || !source) return;
    pane.edit([copyOf(d, to, source.slice)], by === 'mouse');
    this.#lastCopy = { side: to, edits: this.#edits, at: i };
    if (by === 'mouse') pane.focus();
    void this.run().then(() => this.#after(i, by === 'key'));
  }

  /** Copies every difference to side `to`, in one step of its history; the notification offers to
   *  undo it (guidelines, 9.29). */
  async copyAll(to: Side) {
    await this.#whenFresh();
    if (comparisons.active !== this) return;
    const differences = this.comparison?.differences ?? [];
    const pane = panes[to];
    const source = panes[OTHER[to]];
    const n = differences.length;
    if (!n || !pane || !source) return;
    pane.edit(
      differences.map((d) => copyOf(d, to, source.slice)),
      false,
    );
    this.#lastCopy = { side: to, edits: this.#edits, at: -1 };
    const copied = pane.text();
    void this.run();
    toasts.ok(`Copied ${fmt(n)} difference${n === 1 ? '' : 's'} to the ${to}`, '', {
      label: 'Undo',
      run: () => {
        // Its comparison first, if another is shown; only a text still as copied is given back.
        if (!comparisons.bring(this)) return;
        if (pane.text() !== copied) return void this.run();
        this.#lastCopy = null;
        pane.undo();
        void this.run();
      },
    });
  }

  /** After a copy: the difference that takes the place of difference `i` becomes the current one;
   *  `bring`, it comes to the middle of the texts and is said, or that none is left. */
  #after(i: number, bring: boolean) {
    const c = this.comparison;
    if (!c) return;
    const n = c.differences.length;
    if (n && i >= 0) this.goTo(Math.min(i, n - 1), bring);
    else if (!n && bring) announcer.say(this.#identical());
  }

  /** Ctrl + Z, from anywhere in the module, while the last change to either text is a copy: it
   *  undoes the copy, where the text changed is scrolled, and its difference comes back to the
   *  middle (9.29). False when the last change is not a copy. */
  undoCopy(): boolean {
    const last = this.#lastCopy;
    this.#lastCopy = null;
    const pane = last && last.edits === this.#edits ? panes[last.side] : null;
    if (!last || !pane) return false;
    // The history gives back the caret of before the copy: the texts stay where they are.
    const scroll = pane.snapshot();
    if (!pane.undo()) return false;
    pane.restore(scroll);
    void this.run().then(() => {
      if (last.at >= 0) this.goTo(last.at);
    });
    return true;
  }

  // --- The actions of a text --------------------------------------------------------------

  /** Why "Format" cannot run on a text; empty when it can. */
  formatReason(side: Side) {
    const t = this.texts[side];
    if (t.empty) return 'Nothing to format.';
    if (!t.language) return 'Format works on JSON, SQL and XML for now: this text reads as none of them.';
    return '';
  }

  /**
   * Writes a JSON, SQL or XML text again, laid out; says where it is not valid. `text`: what it wrote,
   * null when it was already formatted; `ok`: false when it reads as none of them, or is not valid.
   */
  #format(side: Side): { ok: boolean; text: string | null } {
    const pane = panes[side];
    if (!pane || this.formatReason(side)) return { ok: false, text: null };
    const language = this.texts[side].language!;
    const text = pane.text();
    const done = FORMAT[language](text);
    if (!done.ok) {
      pane.focus(done.offset);
      this.errors[side] = `${NAME[side]} is not valid ${LANGUAGE[language]}: ${done.message}.`;
      return { ok: false, text: null };
    }
    if (done.text === text) return { ok: true, text: null };
    pane.replace(done.text, 'input.format');
    return { ok: true, text: done.text };
  }

  format(side: Side) {
    this.#format(side);
    // The keyboard goes back to the text, where Ctrl + Z undoes it; an error keeps its caret.
    if (!this.errors[side]) panes[side]?.focus();
    void this.run();
  }

  /** Both texts; one notification offers to undo both at once (guidelines, 9.29). */
  formatBoth() {
    const left = this.#format('left');
    const right = this.#format('right');
    void this.run();
    // An error keeps its caret in its text; otherwise the keyboard goes to the left text.
    if (!this.errors.left && !this.errors.right) panes.left?.focus();
    if (!left.ok || !right.ok || (left.text === null && right.text === null)) return;
    toasts.ok('Both sides formatted', '', {
      label: 'Undo',
      run: () => {
        // Its comparison first, if another is shown: the editors hold the texts of the one shown.
        if (!comparisons.bring(this)) return;
        // Only a text formatted, and still as formatted: one typed into since keeps its typing.
        if (left.text !== null && panes.left?.text() === left.text) panes.left.undo();
        if (right.text !== null && panes.right?.text() === right.text) panes.right.undo();
        void this.run();
      },
    });
  }

  async paste(side: Side) {
    const pane = panes[side];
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
    // Another comparison shown meanwhile has the editors: the text is not put in it.
    if (comparisons.active !== this) return;
    pane.replace(text, 'input.paste');
    pane.focus();
    void this.run();
  }

  async copy(side: Side) {
    const pane = panes[side];
    if (!pane) return;
    try {
      await navigator.clipboard.writeText(pane.text());
      toasts.ok(`${NAME[side]} text copied`);
    } catch {
      toasts.err(`Could not copy the ${side} text`, 'The clipboard refused it. Select the text and copy it with Ctrl + C.');
    }
    // The keyboard goes into the text, as after a paste or a clear (guidelines, 9.29).
    if (comparisons.active === this) pane.focus();
  }

  clear(side: Side) {
    const pane = panes[side];
    if (!pane || !pane.length()) return;
    // "Undo" gives the text back where it was shown, with the difference that was current.
    const scroll = pane.snapshot();
    const current = this.current;
    pane.replace('', 'delete.clear');
    pane.focus();
    void this.run();
    toasts.ok(`${NAME[side]} text cleared`, '', {
      label: 'Undo',
      run: () => {
        // Its comparison first, if another is shown (guidelines, 9.29).
        if (!comparisons.bring(this)) return;
        if (pane.length() !== 0) return void this.run();
        pane.undo();
        pane.restore(scroll);
        void this.run().then(() => {
          if (this.current < 0) this.goTo(current, false);
        });
      },
    });
  }

  /** Exchanges the two texts, each with its history (guidelines, 9.29). */
  swap() {
    const { left, right } = panes;
    if (!left || !right) return;
    left.swapWith(right);
    this.errors = { left: '', right: '' };
    this.changed('left');
    this.changed('right');
    void this.run();
  }
}

// --- The comparisons, as tabs ---------------------------------------------------------------

/** At most this many comparisons open at once (guidelines, 9.29). */
export const MAX_TABS = 8;
/** The comparisons closed last that can be brought back. */
const KEEP_CLOSED = 3;
/** Why no comparison can be opened, as the "+" says it and a shortcut (9.29). */
export const FULL = `${MAX_TABS} comparisons are open: close one to open another.`;

class Comparisons {
  tabs = $state<CompareTab[]>([]);
  activeId = $state(0);
  /** The comparisons closed last, with the place they had; the latest last. */
  closed = $state.raw<{ tab: CompareTab; at: number }[]>([]);
  /** The comparison whose name is being typed, if any. */
  renaming = $state<CompareTab | null>(null);
  #next = 1;

  constructor() {
    const first = this.#create();
    this.tabs = [first];
    this.activeId = first.id;
  }

  get active(): CompareTab {
    return this.tabs.find((tab) => tab.id === this.activeId) ?? this.tabs[0];
  }

  get full() {
    return this.tabs.length >= MAX_TABS;
  }

  /** The smallest number that no comparison shows in its name. */
  #free(except?: CompareTab) {
    const used = new Set(this.tabs.filter((tab) => tab !== except && !tab.name).map((tab) => tab.number));
    let n = 1;
    while (used.has(n)) n++;
    return n;
  }

  /** A new comparison, numbered as if `except` were already gone. */
  #create(except?: CompareTab) {
    return new CompareTab(this.#next++, this.#free(except));
  }

  /** Says the warning of the limit, for a shortcut or an "Undo" that cannot open one (9.29). */
  #refuse() {
    toasts.warn(`${MAX_TABS} comparisons are open`, 'Close one to open another.');
  }

  /** Shows comparison `tab`: the editors give their texts to the one shown, and take its own. */
  show(tab: CompareTab) {
    const from = this.active;
    if (!this.tabs.includes(tab) || from === tab) return;
    from.leave();
    const { left, right } = panes;
    if (left && right) {
      from.states = { left: left.exchange(tab.states?.left ?? left.blank()), right: right.exchange(tab.states?.right ?? right.blank()) };
      tab.states = null;
    }
    this.activeId = tab.id;
    tab.enter();
  }

  /** Shows `tab` if it is still open; false when it was closed. */
  bring(tab: CompareTab) {
    if (!this.tabs.includes(tab)) return false;
    this.show(tab);
    return true;
  }

  /** The next comparison (`by = 1`) or the previous one (`by = -1`), around the ends, said (9.29). */
  cycle(by: 1 | -1) {
    const at = this.tabs.indexOf(this.active);
    if (this.tabs.length < 2) return;
    this.show(this.tabs[(at + by + this.tabs.length) % this.tabs.length]);
    this.announce();
  }

  /** The comparison shown and its state, for a screen reader: "Comparison 2, 7 differences". */
  announce() {
    const tab = this.active;
    announcer.say(tab.state ? `${tab.title}, ${tab.state}` : tab.title);
  }

  /** A new comparison after the last, shown, its caret in its left text (guidelines, 9.29). */
  open() {
    if (this.full) {
      this.#refuse();
      return;
    }
    const tab = this.#create();
    this.tabs = [...this.tabs, tab];
    this.show(tab);
    panes.left?.focus();
  }

  /** Closes `tab` at once. One that holds a text can be brought back: "Undo" for 9 s, then
   *  "Reopen closed comparison" (guidelines, 9.29). */
  close(tab: CompareTab) {
    const at = this.tabs.indexOf(tab);
    if (at < 0) return;
    if (this.renaming === tab) this.renaming = null;
    const rest = this.tabs.filter((t) => t !== tab);
    // There is always a comparison: the last one leaves an empty one in its place, "Comparison".
    if (!rest.length) rest.push(this.#create(tab));
    if (tab === this.active) {
      const next = rest[Math.min(at, rest.length - 1)];
      if (!this.tabs.includes(next)) this.tabs = [...this.tabs, next];
      this.show(next);
    }
    this.tabs = rest;
    if (tab.empty) return;
    this.closed = [...this.closed.filter((c) => c.tab !== tab), { tab, at }].slice(-KEEP_CLOSED);
    toasts.ok(`${tab.title} closed`, '', { label: 'Undo', run: () => this.reopen(tab) });
  }

  /** Brings back `tab`, else the comparison closed last, at its place, shown (guidelines, 9.29). */
  reopen(tab = this.closed.at(-1)?.tab) {
    if (!tab || this.tabs.includes(tab)) return;
    if (this.full) {
      this.#refuse();
      return;
    }
    const at = this.closed.find((c) => c.tab === tab)?.at ?? this.tabs.length;
    this.closed = this.closed.filter((c) => c.tab !== tab);
    // The only comparison, empty, gives its place to the one brought back.
    const lone = this.tabs.length === 1 && this.tabs[0].empty ? this.tabs[0] : null;
    if (!tab.name && this.tabs.some((t) => t !== lone && !t.name && t.number === tab.number)) tab.number = this.#free();
    const tabs = [...this.tabs];
    tabs.splice(Math.min(at, tabs.length), 0, tab);
    this.tabs = tabs;
    this.show(tab);
    if (lone) {
      this.tabs = this.tabs.filter((t) => t !== lone);
      if (!tab.name) tab.number = this.#free(tab);
    }
    this.announce();
  }

  /** Shows `tab`, its name turned into a field in its tab (guidelines, 9.29). */
  startRename(tab: CompareTab) {
    this.show(tab);
    this.renaming = tab;
  }

  /** Gives `tab` the name `name`; an empty one gives it back its own (guidelines, 9.29). */
  rename(tab: CompareTab, name: string) {
    // Its own name typed again is no name of its own: it keeps following its number.
    const typed = name.trim();
    const next = typed === tab.ownTitle ? '' : typed;
    if (next === tab.name) return;
    tab.name = next;
    if (!next && this.tabs.some((t) => t !== tab && !t.name && t.number === tab.number)) tab.number = this.#free(tab);
  }
}

export const comparisons = new Comparisons();
