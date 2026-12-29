<script lang="ts" module>
  import { Compartment, RangeSet, StateEffect, StateField, type EditorState, type Extension } from '@codemirror/state';
  import {
    Decoration,
    type DecorationSet,
    EditorView,
    GutterMarker,
    ViewPlugin,
    type ViewUpdate,
    WidgetType,
    gutter,
    gutterLineClass,
  } from '@codemirror/view';
  import { changedWords, type Blank, type Options } from '../../domain/compare/model/diff';
  import { changesOf, type Copy } from '../../domain/compare/model/copy';

  export type Side = 'left' | 'right';

  /** What a text needs to draw the comparison (guidelines, 9.29). */
  export interface PaneInfo {
    /**
     * For each line of this text, from 0: -2 when it is the same as on the other side, -1 when it
     * is in a difference with no line facing it, else the line of the other text that faces it.
     */
    partner: Int32Array;
    /** The text of a line of the other side, from 0. */
    other: (line: number) => string;
    /** The blank rows that keep the two texts level. */
    blanks: Blank[];
    /** Lines `from` to `to` (excluded) of the current difference in this text; null for none. */
    current: [number, number] | null;
    /** What does not count as a difference, nor as a word that changed. */
    options: Options;
  }

  /** The height of a row: the line height of the theme below. */
  export const ROW = 18;

  const infoEffect = StateEffect.define<PaneInfo | null>();
  const infoField = StateField.define<PaneInfo | null>({
    create: () => null,
    update(value, tr) {
      for (const fx of tr.effects) if (fx.is(infoEffect)) return fx.value;
      return value;
    },
  });

  /** Rows with no line, facing lines of the other text: the hatch of the diff (guidelines, 9.14). */
  class Blanks extends WidgetType {
    readonly rows: number;
    constructor(rows: number) {
      super();
      this.rows = rows;
    }
    eq(other: Blanks) {
      return other.rows === this.rows;
    }
    toDOM() {
      const blank = document.createElement('div');
      blank.className = 'cm-blank';
      blank.style.height = `${this.rows * ROW}px`;
      blank.setAttribute('aria-hidden', 'true');
      return blank;
    }
    get estimatedHeight() {
      return this.rows * ROW;
    }
  }

  function blanksOf(state: EditorState, info: PaneInfo | null): DecorationSet {
    if (!info?.blanks.length) return Decoration.none;
    const lines = state.doc.lines;
    return Decoration.set(
      info.blanks.map((b) => {
        const widget = new Blanks(b.rows);
        // Before the line that follows the blanks; past the last line, at the end of the text.
        return b.line < lines
          ? Decoration.widget({ widget, block: true, side: -1 }).range(state.doc.line(b.line + 1).from)
          : Decoration.widget({ widget, block: true, side: 1 }).range(state.doc.length);
      }),
      true,
    );
  }

  /** The blanks are blocks: they belong to the state, which maps them through the typing. */
  const blanksField = StateField.define<DecorationSet>({
    create: () => Decoration.none,
    update(value, tr) {
      for (const fx of tr.effects) if (fx.is(infoEffect)) return blanksOf(tr.state, fx.value);
      return value.map(tr.changes);
    },
    provide: (field) => EditorView.decorations.from(field),
  });

  /** The tints of the lines and of the words that changed, for the lines in view only: a text of
   *  200,000 lines draws a screenful (guidelines, 9.29). */
  function tintsOf(view: EditorView, side: Side): DecorationSet {
    const info = view.state.field(infoField);
    if (!info) return Decoration.none;
    const doc = view.state.doc;
    const line = Decoration.line({ class: side === 'left' ? 'cm-removed' : 'cm-added' });
    const word = Decoration.mark({ class: 'cm-word' });
    const ranges = [];
    for (const { from, to } of view.visibleRanges) {
      for (let pos = from; pos <= to; ) {
        const l = doc.lineAt(pos);
        const partner = info.partner[l.number - 1] ?? -2;
        if (partner !== -2) {
          ranges.push(line.range(l.from));
          if (partner >= 0) {
            const other = info.other(partner);
            const spans = side === 'left' ? changedWords(l.text, other, info.options).a : changedWords(other, l.text, info.options).b;
            for (const s of spans) if (s.to > s.from) ranges.push(word.range(l.from + s.from, l.from + s.to));
          }
        }
        pos = l.to + 1;
      }
    }
    return Decoration.set(ranges, true);
  }

  function tints(side: Side) {
    return ViewPlugin.fromClass(
      class {
        decorations: DecorationSet;
        /** The comparison is that of the text as it is: no typing since. */
        fresh = true;
        constructor(view: EditorView) {
          this.decorations = tintsOf(view, side);
        }
        update(u: ViewUpdate) {
          const told = u.transactions.some((tr) => tr.effects.some((fx) => fx.is(infoEffect)));
          if (told) this.fresh = true;
          else if (u.docChanged) this.fresh = false;
          // Typed into since the last comparison: the tints follow the text until the next one.
          if (this.fresh && (told || u.viewportChanged || u.docChanged)) this.decorations = tintsOf(u.view, side);
          else this.decorations = this.decorations.map(u.changes);
        }
      },
      { decorations: (v) => v.decorations },
    );
  }

  /** Lines `from` to `to` (excluded), from 0, of the difference under the mouse; null for none. */
  const hoverEffect = StateEffect.define<[number, number] | null>();
  const hoverField = StateField.define<[number, number] | null>({
    create: () => null,
    update(value, tr) {
      for (const fx of tr.effects) if (fx.is(hoverEffect)) return fx.value;
      // A text typed into is no longer that of the comparison: the mouse finds it again.
      return tr.docChanged ? null : value;
    },
  });

  /** The difference under the mouse adds --tint-line-hover to the tints of its lines, those in
   *  view only: a difference may hold a whole text (guidelines, 9.29). */
  function hoveredOf(view: EditorView): DecorationSet {
    const span = view.state.field(hoverField);
    if (!span) return Decoration.none;
    const doc = view.state.doc;
    const line = Decoration.line({ class: 'cm-hovered' });
    const ranges = [];
    for (const { from, to } of view.visibleRanges) {
      const first = Math.max(doc.lineAt(from).number, span[0] + 1);
      const last = Math.min(doc.lineAt(to).number, span[1]);
      for (let n = first; n <= last; n++) ranges.push(line.range(doc.line(n).from));
    }
    return Decoration.set(ranges, true);
  }

  const hovered = ViewPlugin.fromClass(
    class {
      decorations: DecorationSet;
      constructor(view: EditorView) {
        this.decorations = hoveredOf(view);
      }
      update(u: ViewUpdate) {
        if (u.viewportChanged || u.startState.field(hoverField) !== u.state.field(hoverField)) this.decorations = hoveredOf(u.view);
      }
    },
    { decorations: (v) => v.decorations },
  );

  /** The sign of a line of a difference, in its own column: not the color alone (guidelines, 11). */
  class Sign extends GutterMarker {
    readonly text: string;
    constructor(text: string) {
      super();
      this.text = text;
    }
    eq(other: Sign) {
      return other.text === this.text;
    }
    toDOM() {
      const sign = document.createElement('span');
      sign.className = 'cm-sign';
      sign.textContent = this.text;
      return sign;
    }
  }
  const minus = new Sign('−');
  const plus = new Sign('+');

  function signs(side: Side) {
    return gutter({
      class: 'cm-signs',
      lineMarker(view, block) {
        const info = view.state.field(infoField);
        if (!info) return null;
        const n = view.state.doc.lineAt(block.from).number;
        return (info.partner[n - 1] ?? -2) === -2 ? null : side === 'left' ? minus : plus;
      },
      lineMarkerChange: (u) => u.transactions.some((tr) => tr.effects.some((fx) => fx.is(infoEffect))),
      initialSpacer: () => plus,
    });
  }

  /** The line numbers of the current difference, in --ink and weight 650 (guidelines, 9.29). */
  class Current extends GutterMarker {
    elementClass = 'cm-current';
  }
  const current = new Current();
  const currentField = StateField.define<RangeSet<GutterMarker>>({
    create: () => RangeSet.empty,
    update(value, tr) {
      for (const fx of tr.effects) {
        if (!fx.is(infoEffect)) continue;
        const span = fx.value?.current;
        if (!span) return RangeSet.empty;
        const ranges = [];
        const last = Math.min(span[1], tr.state.doc.lines);
        for (let n = span[0] + 1; n <= last; n++) ranges.push(current.range(tr.state.doc.line(n).from));
        return RangeSet.of(ranges);
      }
      return value.map(tr.changes);
    },
    provide: (field) => gutterLineClass.from(field),
  });

  // The colors come from the tokens of the application: the light or dark theme follows on its own.
  const theme = EditorView.theme({
    '&': { height: '100%', fontSize: 'var(--fs-code)', backgroundColor: 'var(--bg)', color: 'var(--ink)' },
    '&.cm-focused': { outline: 'none' },
    // No wrapping: the rows of the two texts stay level, and the two scroll sideways together.
    // Both keep the room of their sideways bar, so that they have the same height (9.29).
    '.cm-scroller': { fontFamily: 'var(--f-mono)', lineHeight: `${ROW}px`, overflowX: 'scroll' },
    '.cm-content': { caretColor: 'var(--ink)' },
    '.cm-cursor': { borderLeftColor: 'var(--ink)' },
    // The numbers of the lines are read: --muted, as in a diff (guidelines, 2.3 and 9.14).
    '.cm-gutters': { backgroundColor: 'var(--bg)', color: 'var(--muted)', border: 'none', borderRight: '1px solid var(--line-soft)' },
    '.cm-gutterElement.cm-current': { color: 'var(--ink)', fontWeight: 'var(--fw-strong)' },
    '.cm-signs': { minWidth: '14px' },
    '.cm-signs .cm-gutterElement': { display: 'flex', alignItems: 'center', justifyContent: 'center' },
    '.cm-sign': { fontWeight: 'var(--fw-strong)' },
    '.cm-activeLine': { backgroundColor: 'transparent' },
    '&.cm-focused .cm-activeLine': { backgroundColor: 'color-mix(in srgb, var(--accent) var(--tint-caret-line), transparent)' },
    '.cm-activeLineGutter': { backgroundColor: 'transparent' },
    // The selection, lighter than in the other editors, at --tint-line-pick: drawn under the tints of
    // the lines and of the words, so that the code still reads over a difference (2.4 and 9.29). It
    // stays while the text does not have the keyboard, as in every editor of Ramure.
    '.cm-selectionBackground, &.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground': {
      backgroundColor: 'color-mix(in srgb, var(--accent) var(--tint-line-pick), transparent)',
    },
    // The vocabulary of the diff (guidelines, 9.14): the tints, the hatch of a side with no line.
    '.cm-removed': { backgroundColor: 'color-mix(in srgb, var(--bad) var(--tint-removed), transparent)' },
    '.cm-added': { backgroundColor: 'color-mix(in srgb, var(--ok) var(--tint-added), transparent)' },
    // The line of the caret, in a difference, keeps its tint, the tint of the caret over it (9.29);
    // translucent both, so that the selection drawn under the line shows through.
    '&.cm-focused .cm-activeLine.cm-removed': {
      backgroundColor: 'color-mix(in srgb, var(--accent) var(--tint-caret-line), color-mix(in srgb, var(--bad) var(--tint-removed), transparent))',
    },
    '&.cm-focused .cm-activeLine.cm-added': {
      backgroundColor: 'color-mix(in srgb, var(--accent) var(--tint-caret-line), color-mix(in srgb, var(--ok) var(--tint-added), transparent))',
    },
    // The difference under the mouse: its tints stronger by --tint-line-hover, as a line of a diff
    // hovered to be picked (9.14 and 9.29).
    '.cm-removed.cm-hovered': { backgroundColor: 'color-mix(in srgb, var(--bad) calc(var(--tint-removed) + var(--tint-line-hover)), transparent)' },
    '.cm-added.cm-hovered': { backgroundColor: 'color-mix(in srgb, var(--ok) calc(var(--tint-added) + var(--tint-line-hover)), transparent)' },
    '&.cm-focused .cm-activeLine.cm-removed.cm-hovered': {
      backgroundColor: 'color-mix(in srgb, var(--accent) var(--tint-caret-line), color-mix(in srgb, var(--bad) calc(var(--tint-removed) + var(--tint-line-hover)), transparent))',
    },
    '&.cm-focused .cm-activeLine.cm-added.cm-hovered': {
      backgroundColor: 'color-mix(in srgb, var(--accent) var(--tint-caret-line), color-mix(in srgb, var(--ok) calc(var(--tint-added) + var(--tint-line-hover)), transparent))',
    },
    '.cm-removed .cm-word': { backgroundColor: 'color-mix(in srgb, var(--bad) var(--tint-line-pick), transparent)', borderRadius: 'var(--radius-xs)' },
    '.cm-added .cm-word': { backgroundColor: 'color-mix(in srgb, var(--ok) var(--tint-line-pick), transparent)', borderRadius: 'var(--radius-xs)' },
    '.cm-blank': {
      background: 'repeating-linear-gradient(135deg, transparent 0 6px, color-mix(in srgb, var(--muted) var(--tint-void), transparent) 6px 12px)',
    },
  });

  /**
   * What belongs to the pane and not to the text: the sign and the tints of its side, its name,
   * and the listener that tells it of changes. A swap gives a pane the state of the other one: the
   * compartment, the same for both panes, is set again to the pane's own (9.29).
   */
  const paneConf = new Compartment();

  function sideOf(side: Side): Extension {
    return [
      signs(side),
      tints(side),
      // The left text is the main control of the module: shown from the keyboard, it takes it (11).
      EditorView.contentAttributes.of(side === 'left' ? { 'aria-label': 'Left text', 'data-main': '' } : { 'aria-label': 'Right text' }),
      EditorView.theme({ '.cm-sign': { color: side === 'left' ? 'var(--bad)' : 'var(--ok)' } }),
    ];
  }
</script>

<script lang="ts">
  import { defaultKeymap, history, historyKeymap, isolateHistory, undo as undoCommand } from '@codemirror/commands';
  import { EditorState as State, EditorSelection } from '@codemirror/state';
  import { drawSelection, highlightActiveLine, highlightActiveLineGutter, keymap, lineNumbers } from '@codemirror/view';
  import { onMount } from 'svelte';

  let {
    side,
    empty,
    onchange,
    oncaret,
  }: {
    side: Side;
    /** What the empty text says, in its middle. */
    empty: string;
    /** The text changed: by typing, a paste, a format (a swap is told by whoever asks it). */
    onchange: () => void;
    /** The caret moved to line `line`, from 0. */
    oncaret?: (line: number) => void;
  } = $props();

  let host = $state<HTMLDivElement>();
  let view: EditorView | undefined;
  let isEmpty = $state(true);

  /** The pane's own extensions: those of its side, and its listener. */
  function own(): Extension {
    return [
      sideOf(side),
      EditorView.updateListener.of((update) => {
        if (update.docChanged) {
          isEmpty = update.state.doc.length === 0;
          onchange();
        }
        if (update.selectionSet && update.view.hasFocus) oncaret?.(update.state.doc.lineAt(update.state.selection.main.head).number - 1);
      }),
    ];
  }

  function makeState(text = '') {
    return State.create({
      doc: text,
      extensions: [
        lineNumbers(),
        paneConf.of(own()),
        currentField,
        drawSelection(),
        history(),
        highlightActiveLine(),
        highlightActiveLineGutter(),
        keymap.of([...defaultKeymap, ...historyKeymap]),
        infoField,
        blanksField,
        hoverField,
        hovered,
        theme,
        // A stop of the order of Tab, as a field: WebKitGTK leaves an editable area out of it.
        EditorView.contentAttributes.of({ tabindex: '0' }),
      ],
    });
  }

  onMount(() => {
    view = new EditorView({ state: makeState(), parent: host! });
    return () => view?.destroy();
  });

  /** The text, its lines split at the line breaks, CRLF or LF alike (guidelines, 9.29). */
  export const text = () => view?.state.doc.toString() ?? '';
  export const lines = () => view?.state.doc.toJSON() ?? [''];
  export const length = () => view?.state.doc.length ?? 0;
  /** The start of the text: enough to tell whether it reads as JSON, SQL or XML, a header of
   *  comments before a query included. */
  export const start = () => view?.state.sliceDoc(0, 2048) ?? '';
  export const lineCount = () => view?.state.doc.lines ?? 1;

  /** Replaces the whole text in one step of its history: Ctrl + Z brings the old one back. */
  export function replace(next: string, event: string) {
    if (!view) return;
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: next }, selection: EditorSelection.cursor(0), userEvent: event, scrollIntoView: true });
  }

  /** Lines `from` to `to` (excluded), from 0. */
  export function slice(from: number, to: number): string[] {
    if (!view) return [];
    const doc = view.state.doc;
    const lines = [];
    for (let n = from + 1; n <= Math.min(to, doc.lines); n++) lines.push(doc.line(n).text);
    return lines;
  }

  /** Makes `copies`, in the order of the text, in one step of its history, kept apart from the
   *  typing before and after it: Ctrl + Z undoes them alone. `caret`: the caret goes to the end
   *  of the last one (guidelines, 9.29). */
  export function edit(copies: Copy[], caret: boolean) {
    if (!view) return;
    const done = changesOf(view.state.doc, copies);
    if (!done.changes.length) return;
    view.dispatch({
      changes: done.changes,
      selection: caret ? EditorSelection.cursor(done.caret) : undefined,
      userEvent: 'input.copy',
      annotations: isolateHistory.of('full'),
      scrollIntoView: caret,
    });
  }

  /** Tints lines `from` to `to` of the difference under the mouse; null: none. */
  export function hover(span: [number, number] | null) {
    const now = view?.state.field(hoverField);
    if (!view || now === span || (now && span && now[0] === span[0] && now[1] === span[1])) return;
    view.dispatch({ effects: hoverEffect.of(span) });
  }

  /** Undoes the last step of its history; false when there is none. */
  export const undo = () => (view ? undoCommand(view) : false);

  export function focus(at?: number) {
    if (!view) return;
    if (at !== undefined) {
      const pos = Math.max(0, Math.min(at, view.state.doc.length));
      view.dispatch({ selection: EditorSelection.cursor(pos), scrollIntoView: true });
    }
    view.focus();
  }

  /** The comparison as this text draws it; null when there is none. */
  export function setInfo(info: PaneInfo | null) {
    view?.dispatch({ effects: infoEffect.of(info) });
  }

  export const scroller = () => view?.scrollDOM ?? null;

  /** The top of line `line`, from 0, in the height of the text, blanks included; past the end, the
   *  height of the whole text. */
  export function topOf(line: number) {
    if (!view) return 0;
    if (line >= view.state.doc.lines) return view.contentDOM.offsetHeight;
    return view.lineBlockAt(view.state.doc.line(line + 1).from).top;
  }

  /** Exchanges the texts of two panes, each with its history; each keeps its side. */
  export function swapWith(other: { exchange: (state: EditorState) => EditorState }) {
    if (!view) return;
    const mine = view.state;
    const theirs = other.exchange(mine);
    view.setState(theirs);
    view.dispatch({ effects: paneConf.reconfigure(own()) });
    isEmpty = view.state.doc.length === 0;
  }
  /** Takes `state` and gives back its own; the side of each stays that of its pane. */
  export function exchange(state: EditorState): EditorState {
    if (!view) return state;
    const mine = view.state;
    view.setState(state);
    view.dispatch({ effects: paneConf.reconfigure(own()) });
    isEmpty = view.state.doc.length === 0;
    return mine;
  }

  /** A new empty text, with its own history: that of a new comparison (guidelines, 9.29). */
  export const blank = () => makeState();
  /** Where the text is scrolled, as an effect that brings it back there. */
  export const snapshot = () => view?.scrollSnapshot() ?? null;
  export function restore(snapshot: StateEffect<unknown> | null) {
    if (view && snapshot) view.dispatch({ effects: snapshot });
  }
</script>

<div class="pane" bind:this={host}>
  {#if isEmpty}<p class="empty" aria-hidden="true">{empty}</p>{/if}
</div>

<style>
  .pane {
    position: relative;
    height: 100%;
    min-height: 0;
    overflow: hidden;
  }
  /* The layers of the editor stay inside it. */
  .pane :global(.cm-editor) {
    isolation: isolate;
  }
  /* In the middle of an empty text, in --muted (guidelines, 9.29); the text under it still takes
     the clicks and the keyboard. */
  .empty {
    position: absolute;
    inset: 0;
    z-index: 1;
    display: grid;
    place-items: center;
    margin: 0;
    padding: 0 24px;
    color: var(--muted);
    text-align: center;
    pointer-events: none;
  }
</style>
