<script lang="ts">
  // The conflict editor: side 1, the result and side 2 in three columns, aligned and scrolling as
  // one; a side of a conflict is kept with its arrow toward the result (guidelines, 9.26).
  import { tick, untrack } from 'svelte';
  import { fly } from 'svelte/transition';
  import CodeEditor, { type Mark } from '../ui/CodeEditor.svelte';
  import { dialogs } from '../ui/dialogs.svelte';
  import Icon from '../ui/Icon.svelte';
  import { menu } from '../ui/menu.svelte';
  import { focusBack, focusLost } from '../ui/focus';
  import ConflictResult, { type OverviewMark, type RegionInfo, type ResultSnapshot } from './ConflictResult.svelte';
  import type { EditorSnapshot } from './conflictWindow';
  import ConflictSide, { type SideConflict } from './ConflictSide.svelte';
  import {
    choose,
    emptyPick,
    isDecided,
    keepSide,
    lineBreak,
    locate,
    parseConflicts,
    resolved,
    setAside,
    sideStatus,
    splitLines,
    type Choice,
    type ConflictBlock,
    type Pick,
    type Side,
  } from '../../domain/git/model/conflicts';
  import type { Repo } from './repo.svelte';
  import { align, ancestorSpans, mergedChanges } from '../../domain/git/model/threeway';
  import type { ConflictFile, FileChange } from '../../domain/git/model/types';
  import { motion } from '../ui/motion';
  import { isNotch } from '../ui/wheel';

  let {
    repo,
    file,
    place = 'main',
    restore = null,
    onmove,
    onclose,
    onmodified,
  }: {
    repo: Repo;
    file: FileChange;
    /** Where the editor is: the main window, or its own (guidelines, 9.26, "Its own window"). */
    place?: 'main' | 'window';
    /** What was not saved of the file, carried from the other window. */
    restore?: EditorSnapshot | null;
    /** "Open in window" in the main window, "Back to main window" in its own. */
    onmove?: () => void;
    /** Closing, once nothing is to be lost: the editor leaves its place. */
    onclose?: () => void;
    /** Whether the editor holds choices not saved. */
    onmodified?: (modified: boolean) => void;
  } = $props();

  /** What was carried from the other window and is used already: it opens one conflict, once. */
  let used: EditorSnapshot | null = null;
  /** The result carried from the other window, read once by the result as it opens. */
  let resultRestore = $state.raw<ResultSnapshot | null>(null);

  let data = $state.raw<ConflictFile | null>(null);
  let error = $state('');
  /** Text of the result, kept up to date by the result. */
  let text = $state('');
  let index = $state(0);
  /** The next change of the current conflict brings it to the middle of the columns: the toolbar and
   *  F8 do, a click on the conflict itself does not (guidelines, 9.26). */
  let reveal = true;
  let showBase = $state(false);
  /** What a screen reader is told of a choice undone (guidelines, 9.26). */
  let said = $state('');

  /** The conflicts of the file as it opened, and what is kept of each. */
  let blocks = $state.raw<ConflictBlock[]>([]);
  let picks = $state.raw<Pick[]>([]);
  let edited = $state.raw<boolean[]>([]);
  /** What each choice changed, to undo it: the state of each conflict before it, and how deep the
   *  history of the typing was then. Typing since a choice is undone before it (9.26). */
  let undo: EditorSnapshot['undo'] = [];

  let result = $state<ReturnType<typeof ConflictResult>>();
  let oursView = $state<ReturnType<typeof ConflictSide>>();
  let theirsView = $state<ReturnType<typeof ConflictSide>>();

  // During a rebase, git swaps the roles: "ours" is upstream, "theirs" the commit being replayed.
  const rebase = $derived(repo.status?.operation === 'rebase');
  const names = $derived(
    rebase
      ? { ours: 'Upstream', theirs: 'Your commit', keepOurs: 'Keep upstream', keepTheirs: 'Keep your commit' }
      : { ours: 'Your version', theirs: 'The incoming version', keepOurs: 'Keep your version', keepTheirs: 'Keep the incoming version' },
  );

  // Side 1, on the left, is the user's in every operation: in a rebase, the commit being replayed,
  // which git calls "theirs" (guidelines, 9.26). Its chip, its color and the order of "Keep both"
  // follow its place.
  const first = $derived<Side>(rebase ? 'theirs' : 'ours');
  const second = $derived<Side>(rebase ? 'ours' : 'theirs');
  const keepName = (side: Side) => (side === 'ours' ? names.keepOurs : names.keepTheirs);

  const separator = $derived(lineBreak(data?.merged));
  // Each version is cut at its own line ending: the sides and the ancestor may be in LF while the
  // file is in CRLF (core.autocrlf), and would otherwise be read as one line.
  const oursBreak = $derived(lineBreak(data?.ours));
  const theirsBreak = $derived(lineBreak(data?.theirs));
  const baseBreak = $derived(lineBreak(data?.base));
  const editable = $derived(!!data && !data.binary && data.merged !== null && data.ours !== null && data.theirs !== null);
  const modified = $derived(!!data && text !== (data.merged ?? ''));
  /** Markers still in the file: a conflict still to decide. Saving waits for none. */
  const markersLeft = $derived(parseConflicts(splitLines(text, separator)).length);
  const open = $derived(blocks.filter((_, i) => !edited[i] && !isDecided(picks[i])).length);
  const current = $derived<ConflictBlock | null>(blocks[Math.min(index, blocks.length - 1)] ?? null);

  // Where each conflict is in each side, and in the common ancestor.
  const oursLines = $derived(splitLines(data?.ours ?? '', oursBreak));
  const theirsLines = $derived(splitLines(data?.theirs ?? '', theirsBreak));
  const baseLines = $derived(splitLines(data?.base ?? '', baseBreak));
  const oursAt = $derived(blocks.map((b) => (b.ours.length ? locate(oursLines, b.ours, b.start) : -1)));
  const theirsAt = $derived(blocks.map((b) => (b.theirs.length ? locate(theirsLines, b.theirs, b.start) : -1)));
  const baseAt = $derived(blocks.map((b) => (b.base?.length ? locate(baseLines, b.base, b.start) : -1)));

  // The changes that do not conflict, which git has already merged into the result: tinted in the
  // sides, with their chip in the result (guidelines, 9.26).
  const changes = $derived.by(() => {
    if (!data || !editable) return null;
    const span = (at: number, count: number) => ({ from: at, to: at + count });
    // The conflicts of a side, or null when one of them is not found there.
    const spans = (side: Side, at: number[]) =>
      blocks.some((b, i) => b[side].length && at[i] < 0) ? null : blocks.flatMap((b, i) => (at[i] >= 0 ? [span(at[i], b[side].length)] : []));
    return mergedChanges(
      data.base === null ? null : baseLines,
      oursLines,
      theirsLines,
      splitLines(data.merged ?? '', separator),
      spans('ours', oursAt),
      spans('theirs', theirsAt),
      blocks.map((b) => span(b.start, b.end - b.start + 1)),
    );
  });

  const sideOf = (side: Side): SideConflict[] =>
    blocks.map((b, i) => ({
      index: i,
      at: (side === 'ours' ? oursAt : theirsAt)[i],
      count: b[side].length,
      status: picks[i] ? sideStatus(picks[i], side) : 'open',
      edited: !!edited[i],
    }));
  const oursConflicts = $derived(sideOf('ours'));
  const theirsConflicts = $derived(sideOf('theirs'));

  const lineCount = (n: number) => (n === 0 ? 'no line' : `${n} line${n === 1 ? '' : 's'}`);
  /** What the band of a conflict says once it is decided (guidelines, 9.26). */
  function decision(b: ConflictBlock, pick: Pick): string {
    const lines = resolved(b, pick).length;
    if (!pick.kept.length) return 'no line kept';
    if (pick.kept.length === 2) return `kept from both · ${lineCount(lines)}`;
    // In the middle of a sentence, a side is named in lower case (guidelines, 12).
    return `kept from ${names[pick.kept[0]].toLowerCase()} · ${lineCount(lines)}`;
  }
  const info = $derived<RegionInfo[]>(
    blocks.map((b, i) => {
      const state = edited[i] ? 'edited' : isDecided(picks[i]) ? 'kept' : 'open';
      const name = `Conflict ${i + 1} of ${blocks.length}`;
      return {
        id: i,
        state,
        origins: resolved(b, picks[i]).map((r) => r.side),
        band: state === 'open' ? name : `${name} · ${state === 'edited' ? 'edited by hand' : decision(b, picks[i])}`,
        current: i === Math.min(index, blocks.length - 1),
      };
    }),
  );
  // The common ancestor shows the current conflict, with 3 lines around it, and follows it. Its
  // place comes from the diffs of the ancestor against each side; the ancestor written between the
  // markers (diff3) is the way left when neither side gives it (guidelines, 9.26).
  const CONTEXT = 3;
  const ancestor = $derived.by(() => {
    if (!data || data.base === null) return [];
    const spans = ancestorSpans(
      baseLines,
      oursLines,
      theirsLines,
      blocks.map((b, i) => ({
        ours: oursAt[i] >= 0 ? { from: oursAt[i], to: oursAt[i] + b.ours.length } : null,
        theirs: theirsAt[i] >= 0 ? { from: theirsAt[i], to: theirsAt[i] + b.theirs.length } : null,
      })),
    );
    return spans.map((span, i) => span ?? (baseAt[i] >= 0 ? { from: baseAt[i], to: baseAt[i] + (blocks[i].base?.length ?? 0) } : null));
  });
  /** What the panel of the ancestor shows: a part of it, numbered as in the file, or all of it. */
  // Its caption says which conflict and which lines: the tint does not say it alone (11).
  const baseShown = $derived.by(() => {
    const n = Math.min(index, blocks.length - 1) + 1;
    const span = current ? ancestor[n - 1] : null;
    if (!span) {
      const caption = current ? `Before both changes. Conflict ${n} was not found in it.` : 'Before both changes.';
      return { text: data?.base ?? '', first: 1, marks: [] as Mark[], caption };
    }
    const from = Math.max(0, span.from - CONTEXT);
    const to = Math.min(baseLines.length, span.to + CONTEXT);
    const empty = span.to <= span.from;
    const lines = span.to - span.from === 1 ? `line ${span.to}` : `lines ${span.from + 1} to ${span.to}`;
    const place = span.from === 0 ? 'at the start' : `after line ${span.from}`;
    return {
      text: baseLines.slice(from, to).join(baseBreak),
      first: from + 1,
      marks: empty ? [] : [{ from: span.from - from + 1, to: span.to - from, kind: 'focus' as const }],
      caption: empty
        ? `Before both changes: conflict ${n} had no line here, both sides added theirs ${place}.`
        : `Before both changes: conflict ${n}, ${lines}.`,
    };
  });

  // The editor takes the keyboard as it opens, from a click as from a key: side 1 on its first
  // conflict to decide, otherwise the result, otherwise its Close button (guidelines, 9.26).
  let sectionEl = $state<HTMLElement>();
  let placed = false;
  $effect(() => {
    if ((!data && !error) || placed) return;
    placed = true;
    void tick().then(takeKeyboard);
  });
  export function takeKeyboard() {
    const left = first === 'ours' ? oursView : theirsView;
    if (left?.focus()) return;
    if (result) return result.focus();
    focusBack(sectionEl?.querySelector<HTMLElement>('header [data-close]'));
  }

  // Loading the versions of the file, and the conflicts as it opens.
  $effect(() => {
    const target = file;
    data = null;
    error = '';
    // Another file in the same editor, in its window: it is an opening, the editor takes the keyboard.
    placed = false;
    // Read once per conflict: the history read again (a commit, a fetch) must not read the file
    // again and lose the choices made. Another commit that stops on it is another `file` (9.26).
    untrack(() => repo.editor.read(target))
      .then((loaded) => {
        if (target !== file) return;
        const parsed = parseConflicts(splitLines(loaded.merged ?? '', lineBreak(loaded.merged)));
        // Carried from the other window: the choices of this file, if the file is the same.
        const carried = untrack(() => (restore === used ? null : restore));
        used = carried ?? used;
        const same = carried?.versions === loaded.versions;
        const kept = carried && carried.path === target.path && same && carried.picks.length === parsed.length ? carried : null;
        if (carried?.modified && carried.path === target.path && !same) repo.editor.sayLost(target.path);
        blocks = parsed;
        picks = kept ? kept.picks : parsed.map(() => emptyPick());
        edited = kept ? kept.edited : parsed.map(() => false);
        undo = kept ? kept.undo : [];
        text = kept ? kept.text : (loaded.merged ?? '');
        reveal = !kept;
        index = kept ? kept.index : 0;
        if (kept) showBase = kept.showBase;
        resultRestore = kept?.result ?? null;
        changeAt = -1;
        data = loaded;
      })
      .catch((e: unknown) => {
        if (target === file) error = e instanceof Error ? e.message : String(e);
      });
  });

  // The current conflict, when it changes: the ring of the sides follows it, and, reached from the
  // toolbar or F8, it comes to the middle of the columns. Never while typing, nor on a click on it.
  $effect(() => {
    void index;
    void data;
    untrack(() => {
      const i = Math.min(index, blocks.length - 1);
      const show = reveal;
      reveal = false;
      if (i < 0) return;
      queueMicrotask(() => {
        // The sides follow the result: the three columns scroll as one.
        if (show) result?.scrollToRegion(i);
        oursView?.follow(i);
        theirsView?.follow(i);
      });
    });
  });

  // --- The three columns, aligned and scrolling as one (guidelines, 9.26) ----------------------

  /** Lines up the rows of the three columns: blanks where a column has fewer rows for a change. */
  function realign() {
    const [left, right] = first === 'ours' ? [oursView, theirsView] : [theirsView, oursView];
    if (!result || !left || !right) return;
    const out = align(left.rows(), result.rows(), right.rows());
    left.setSpacers(out.left);
    result.setSpacers(out.result);
    right.setSpacers(out.right);
    // The marks of the strip, once the blanks are laid out.
    requestAnimationFrame(() => {
      if (result) overview = result.overview();
    });
  }

  // --- The overview strip, beside the scrollbar of the result (guidelines, 9.26) -------------

  /** The marks, and the height of the result they are placed in. */
  let overview = $state.raw<{ marks: OverviewMark[]; height: number; bar: number }>({ marks: [], height: 0, bar: 0 });
  /** The changes merged by git, the marks of the strip that are not conflicts. */
  const merges = $derived(overview.marks.filter((m) => m.kind === 'change'));
  /** The last change reached, by the toolbar, F7 or the strip; -1 before any. */
  let changeAt = $state(-1);
  /** The line under the path: what is left, then what git did on its own (guidelines, 9.26). */
  const summary = $derived(
    [
      open
        ? `${open} conflict${open === 1 ? '' : 's'} to decide`
        : markersLeft
          ? `${markersLeft} conflict${markersLeft === 1 ? '' : 's'} still ${markersLeft === 1 ? 'has' : 'have'} the markers of git`
          : 'No conflict left: the file can be saved',
      merges.length ? `${merges.length} change${merges.length === 1 ? '' : 's'} merged by git` : '',
    ]
      .filter(Boolean)
      .join(' · '),
  );

  /** The tooltip of a mark: what it is, and where. */
  function markTitle(m: OverviewMark): string {
    const where = m.lines ? (m.lines[0] === m.lines[1] ? ` · line ${m.lines[0]}` : ` · lines ${m.lines[0]} to ${m.lines[1]}`) : '';
    if (m.kind === 'change') return `Change merged by git from ${names[m.n === 1 ? first : second]}${where}`;
    const state = m.state === 'open' ? 'to decide' : m.state === 'edited' ? 'edited by hand' : 'decided';
    return `Conflict ${m.id + 1}${where} · ${state}`;
  }

  /**
   * A click on the strip: the nearest mark within 12 px, a conflict becoming the current one, or
   * else the place clicked, comes to the middle of the three columns, at once.
   */
  function onStrip(e: MouseEvent) {
    if (!result || !overview.height) return;
    // The marks stand on the track of the vertical scrollbar, the sideways bar left out.
    const track = (e.currentTarget as HTMLElement).querySelector('.track');
    if (!track) return;
    const box = track.getBoundingClientRect();
    const scale = box.height / overview.height;
    const y = e.clientY - box.top;
    let best: OverviewMark | null = null;
    let distance = 13;
    for (const m of overview.marks) {
      const top = m.top * scale;
      const bottom = Math.max(m.bottom * scale, top + (m.kind === 'conflict' ? 4 : 2));
      const d = y < top ? top - y : y > bottom ? y - bottom : 0;
      if (d < distance) {
        distance = d;
        best = m;
      }
    }
    result.scrollToY(best ? (best.top + best.bottom) / 2 : y / scale);
    if (best?.kind === 'conflict') index = best.id;
    else if (best) changeAt = merges.indexOf(best);
  }

  /** Previous or next change merged by git: to the middle of the three columns, at once (9.26). */
  function stepChange(by: number) {
    if (!merges.length || !result) return;
    const from = Math.min(changeAt, merges.length - 1);
    const at = from < 0 ? (by > 0 ? 0 : merges.length - 1) : (from + by + merges.length) % merges.length;
    changeAt = at;
    result.scrollToY((merges[at].top + merges[at].bottom) / 2);
  }

  // Again after each change of the result, a pick or typing, once the panes have drawn it.
  let alignFrame = 0;
  $effect(() => {
    void text;
    void info;
    void oursConflicts;
    void theirsConflicts;
    if (!result || !oursView || !theirsView) return;
    cancelAnimationFrame(alignFrame);
    alignFrame = requestAnimationFrame(realign);
    return () => cancelAnimationFrame(alignFrame);
  });

  // A scroll of one column moves the three. The others' scrolls that this sets are not followed in
  // turn: the column that leads keeps the lead until the next frame.
  $effect(() => {
    const panes = [oursView?.scroller(), result?.scroller(), theirsView?.scroller()];
    if (panes.some((p) => !p)) return;
    const scrollers = panes as HTMLElement[];
    let leader: HTMLElement | null = null;
    let release = 0;
    const lead = (pane: HTMLElement) => {
      leader = pane;
      cancelAnimationFrame(release);
      release = requestAnimationFrame(() => (leader = null));
    };
    // The glide of the notches of a mouse wheel (8, 9.26). Each notch glides on its own, in
    // `--t-fast` on `--ease`, from the moment it came; the columns are where the notches under way
    // have brought them so far. A notch that comes during a glide adds its own, and nothing starts
    // again: a quick turn speeds up evenly, with no frame standing still.
    let glide = 0;
    // Where the columns were before the notches under way, the notches, and where the last frame put
    // the columns, before the engine rounds it.
    let base = 0;
    let notches: { at: number; delta: number }[] = [];
    let placed: number | null = null;
    const stopGlide = () => {
      cancelAnimationFrame(glide);
      glide = 0;
      notches = [];
      placed = null;
    };
    const place = (pane: HTMLElement, top: number) => {
      lead(pane);
      for (const each of scrollers) each.scrollTop = top;
    };
    const glideBy = (pane: HTMLElement, delta: number) => {
      const bottom = Math.max(0, pane.scrollHeight - pane.clientHeight);
      const duration = motion.fast;
      // Less animation asked for: the tokens drop to 1 ms, and the notch moves at once.
      if (duration <= 1) {
        stopGlide();
        return place(pane, Math.max(0, Math.min(pane.scrollTop + delta, bottom)));
      }
      if (!glide) base = pane.scrollTop;
      // Where the notches go stays within the text: a notch past an end is cut to it, so that a
      // notch back moves at once.
      const goal = notches.reduce((top, n) => top + n.delta, base);
      notches.push({ at: performance.now(), delta: Math.max(0, Math.min(goal + delta, bottom)) - goal });
      if (glide) return;
      const ease = motion.ease;
      // The time of each frame is read when it is drawn: the time a frame is given can be before
      // the notch came, and that frame would not move.
      const frame = () => {
        const now = performance.now();
        let top = base;
        for (const n of notches) top += n.delta * ease((now - n.at) / duration);
        // A notch done joins where the columns were.
        for (const n of notches) if (now - n.at >= duration) base += n.delta;
        notches = notches.filter((n) => now - n.at < duration);
        placed = top;
        place(pane, top);
        if (notches.length) glide = requestAnimationFrame(frame);
        else stopGlide();
      };
      glide = requestAnimationFrame(frame);
    };
    const offs = scrollers.map((pane) => {
      const onScroll = () => {
        // A scroll from anywhere else, the bar, the keyboard, the overview, stops the glide where
        // it is: the glide does not fight it.
        if (glide && placed !== null && Math.abs(pane.scrollTop - placed) > 2) stopGlide();
        if (leader && leader !== pane) return;
        lead(pane);
        for (const other of scrollers) if (other !== pane && other.scrollTop !== pane.scrollTop) other.scrollTop = pane.scrollTop;
      };
      // The wheel moves the three together, in the same frame. Left to the engine, the column
      // under the pointer scrolls first, smoothly or off the main thread, and the two others follow
      // it a frame or more behind. A notch of a mouse wheel glides, as the engine would have; the
      // small steps of a touchpad move at once, as they already glide. A wheel turned sideways
      // stays with the engine: a column scrolls sideways on its own. A wheel mostly vertical is
      // taken whole, its sideways drift dropped.
      const onWheel = (e: WheelEvent) => {
        if (!e.cancelable || e.ctrlKey || e.shiftKey || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
        e.preventDefault();
        // The delta comes in pixels, or else in lines or in pages.
        const unit =
          e.deltaMode === WheelEvent.DOM_DELTA_LINE
            ? parseFloat(getComputedStyle(pane).lineHeight) || 1
            : e.deltaMode === WheelEvent.DOM_DELTA_PAGE
              ? pane.clientHeight
              : 1;
        if (isNotch(e)) return glideBy(pane, e.deltaY * unit);
        stopGlide();
        place(pane, Math.max(0, Math.min(pane.scrollTop + e.deltaY * unit, pane.scrollHeight - pane.clientHeight)));
      };
      pane.addEventListener('scroll', onScroll, { passive: true });
      pane.addEventListener('wheel', onWheel, { passive: false });
      return () => {
        pane.removeEventListener('scroll', onScroll);
        pane.removeEventListener('wheel', onWheel);
      };
    });
    return () => {
      cancelAnimationFrame(release);
      stopGlide();
      for (const off of offs) off();
    };
  });

  /** The text a conflict takes in the result: the lines kept, or, still to decide, its markers. */
  function regionOf(i: number, pick: Pick): { text: string; empty: boolean } {
    const brk = separator;
    if (!isDecided(pick)) return { text: splitLines(data?.merged ?? '', brk).slice(blocks[i].start, blocks[i].end + 1).join(brk), empty: false };
    const lines = resolved(blocks[i], pick).map((r) => r.line);
    return { text: lines.join(brk), empty: lines.length === 0 };
  }

  /** Whether the conflict a question was about is still the one open. Another opened under it: the
   *  answer does nothing (9.26), and what had the keyboard went with the conflict before. */
  function stillAbout(asked: ConflictFile | null): boolean {
    if (data === asked) return true;
    void tick().then(() => focusLost() && takeKeyboard());
    return false;
  }

  /**
   * Applies new picks to some conflicts, as one choice to undo. A conflict typed in by hand asks
   * first: its lines give way to those kept, and Ctrl + Z brings them back.
   */
  async function apply(changes: { block: number; pick: Pick }[]) {
    if (!result || !changes.length) return;
    const typed = changes.filter((c) => edited[c.block]);
    if (typed.length) {
      const asked = data;
      const which = typed.length === 1 ? `conflict ${typed[0].block + 1}` : `${typed.length} conflicts`;
      const sure = await dialogs.confirm({
        title: 'Replace your edits?',
        body: `The lines typed in ${which} give way to the lines kept. Ctrl + Z brings them back.`,
        confirmLabel: 'Replace edits',
      });
      if (!stillAbout(asked) || !sure) return;
    }
    const before = changes.map((c) => ({ block: c.block, pick: picks[c.block], edited: edited[c.block], text: result!.regionText(c.block) }));
    const nextPicks = [...picks];
    const nextEdited = [...edited];
    for (const c of changes) {
      nextPicks[c.block] = c.pick;
      nextEdited[c.block] = false;
      const region = regionOf(c.block, c.pick);
      result.setRegionText(c.block, region.text, region.empty);
    }
    picks = nextPicks;
    edited = nextEdited;
    undo.push({ depth: result.historyDepth(), items: before });
  }

  /**
   * Ctrl + Z, in the order the choices and the typing were made: the typing done since the last
   * choice goes first, through the history of the result; then that choice (guidelines, 9.26).
   * False when it leaves the typing to the result.
   */
  function undoPick(): boolean {
    const last = undo.at(-1);
    if (!last || !result || result.typedSince(last.depth)) return false;
    undo.pop();
    const nextPicks = [...picks];
    const nextEdited = [...edited];
    for (const item of last.items) {
      nextPicks[item.block] = item.pick;
      nextEdited[item.block] = item.edited;
      // A conflict typed in by hand gets its typing back; any other, the text of its picks.
      if (item.edited) result.setRegionText(item.block, item.text, item.text === '');
      else {
        const region = regionOf(item.block, item.pick);
        result.setRegionText(item.block, region.text, region.empty);
      }
    }
    picks = nextPicks;
    edited = nextEdited;
    // It shows what it undid, the focus staying where it is: the conflict becomes the current one,
    // comes into view if it is not, and what it becomes is said (9.26).
    const block = last.items[0].block;
    index = block;
    result.scrollToRegion(block, 'nearest');
    // Emptied first: the same sentence twice is still said twice.
    const sentence =
      last.items.length === 1
        ? `Choice undone, conflict ${block + 1}, ${stateOf(block)}`
        : `Choice undone, ${last.items.length} conflicts back as they were`;
    said = '';
    void tick().then(() => (said = sentence));
    return true;
  }

  /** What conflict `i` is, as a screen reader is told: "to decide", "kept from both, 2 lines"… */
  function stateOf(i: number): string {
    if (edited[i]) return 'edited by hand';
    if (!isDecided(picks[i])) return 'to decide';
    return decision(blocks[i], picks[i]).replaceAll(' · ', ', ');
  }

  /** The arrow of a side, in the header of a conflict: the side kept whole, after one already kept. */
  function keep(side: Side, block: number) {
    void apply([{ block, pick: keepSide(picks[block], side) }]);
    index = block;
  }

  /** The cross of a side: its lines go; both set aside, the conflict is decided with no line. */
  function aside(side: Side, block: number) {
    void apply([{ block, pick: setAside(picks[block], side) }]);
    index = block;
  }

  /** A button of the band of a conflict, or an item of its menu "More". */
  function take(choice: Choice, block: number) {
    index = block;
    return apply([{ block, pick: choose(choice, first) }]);
  }

  /** "Start over", on the band of a conflict decided: the conflict as it opened, its markers back. */
  function startOver(block: number) {
    index = block;
    void apply([{ block, pick: emptyPick() }]);
  }

  /** A choice of the menu "More": its band gives way to the band of the conflict decided, and the
   *  keyboard goes to the result, in that conflict, where the eye is (guidelines, 9.26). */
  function takeFromMenu(choice: Choice, block: number) {
    void take(choice, block).then(() => setTimeout(() => result?.focusIn(block)));
  }

  /** "More", on the band of a conflict: the other choices, in a menu under the button (9.9). */
  function moreChoices(block: number, anchor: HTMLElement) {
    index = block;
    const one = names[first];
    const two = names[second];
    menu.openUnder(anchor, () => [
      { label: 'Keep both', hint: `${one}, then ${two.toLowerCase()}`, run: () => takeFromMenu('both', block) },
      { label: 'Keep both, reversed', hint: `${two}, then ${one.toLowerCase()}`, run: () => takeFromMenu('both-reversed', block) },
      { label: 'Keep neither', hint: 'Keep no line of this conflict', run: () => takeFromMenu('neither', block) },
    ]);
  }

  /** "Keep all": a side in every conflict left to decide. */
  async function keepAll(side: Side, pressed: HTMLButtonElement) {
    const had = document.activeElement === pressed;
    await apply(blocks.flatMap((_, i) => (!edited[i] && !isDecided(picks[i]) ? [{ block: i, pick: choose(side, first) }] : [])));
    // Every conflict decided, "Keep all" is disabled and drops the keyboard, a moment later in
    // WebKit: it goes to the next step, "Save and mark resolved", or the first button of the header
    // (guidelines, 9.26 and 11).
    await tick();
    if (!(pressed.disabled && had) && !focusLost()) return;
    const save = sectionEl?.querySelector<HTMLButtonElement>('[data-save]');
    focusBack(save && !save.disabled ? save : sectionEl?.querySelector<HTMLElement>('header .btn'));
  }

  /** Typing in a conflict: edited by hand from now on. */
  function onEdit(ids: number[]) {
    const next = [...edited];
    for (const id of ids) next[id] = true;
    edited = next;
  }

  const step = (by: number) => {
    if (!blocks.length) return;
    reveal = true;
    index = (Math.min(index, blocks.length - 1) + by + blocks.length) % blocks.length;
  };

  async function close() {
    if (modified) {
      const asked = data;
      const sure = await dialogs.confirm({
        title: 'Close without saving?',
        body: 'The choices and corrections made in this editor will be lost for good. The file keeps its conflict markers.',
        confirmLabel: 'Close without saving',
        danger: true,
      });
      if (!stillAbout(asked) || !sure) return;
    }
    if (onclose) onclose();
    else repo.editor.file = null;
  }

  // The place of the editor is told whether choices are not saved: what would lose them says so (9.26, "Choices not saved").
  $effect(() => {
    onmodified?.(modified);
  });

  /** Escape and Ctrl + S from elsewhere in its window, the list of the files (9.26). */
  export function requestClose() {
    void close();
  }
  export function requestSave() {
    save();
  }

  /** The editor as it is, to carry it to the other window. */
  export function snapshot(): EditorSnapshot {
    return { path: file.path, versions: data?.versions ?? '', modified, picks, edited, undo, index, showBase, text, result: result?.snapshot() ?? null };
  }

  const canSave = $derived(editable && markersLeft === 0 && !repo.locked);
  const save = () => {
    if (canSave && data) void repo.editor.save(file, result?.getText() ?? text, data.versions);
  };

  /** The keys of the editor, wherever the focus is in it (guidelines, 9.26). */
  function onKey(e: KeyboardEvent) {
    if (document.querySelector('dialog[open]')) return;
    if (e.key === 'F8') {
      e.preventDefault();
      step(e.shiftKey ? -1 : 1);
    } else if (e.key === 'F7') {
      e.preventDefault();
      stepChange(e.shiftKey ? -1 : 1);
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
      e.preventDefault();
      save();
    } else if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === 'z' && !(e.target instanceof Element && e.target.closest('.result'))) {
      // In the result, the editor itself asks first whether a choice comes before the typing.
      // Elsewhere, the same order: the typing since the last choice, then that choice (9.26).
      if (undoPick() || result?.undoTyping()) e.preventDefault();
    } else if (e.key === 'Escape' && !e.defaultPrevented) {
      e.preventDefault();
      void close();
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section
  class="conflict"
  data-conflict-editor
  bind:this={sectionEl}
  aria-label="Conflict editor: {file.path}"
  onkeydown={onKey}
  in:fly={{ y: 10, duration: motion.med }}
  out:fly={{ y: 10, duration: motion.fast }}
>
  <p class="spoken" aria-live="polite">{said}</p>
  <header>
    <span class="glyph"><Icon name="merge" size={18} /></span>
    <div class="names">
      <b class="mono">{file.path}</b>
      <small>
        {#if !data && !error}
          Reading the versions…
        {:else if editable}
          {summary}
        {/if}
      </small>
    </div>
    {#if onmove}
      <button
        class="btn ghost small"
        type="button"
        onclick={onmove}
        title={place === 'main' ? 'Open the editor in its own window (Ctrl + Shift + W)' : 'Return the editor to the main window (Ctrl + Shift + W)'}
      >
        <Icon name="window" size={14} />
        {place === 'main' ? 'Open in window' : 'Return to main window'}
      </button>
    {/if}
    <button class="btn small" type="button" data-close onclick={close} title="Close (Escape)"><Icon name="x" size={14} /> Close</button>
    <button
      class="btn primary small"
      type="button"
      data-save
      disabled={!canSave}
      onclick={save}
      title={canSave
        ? 'Write the file and mark it as resolved (Ctrl + S)'
        : !editable
          ? 'Write the file and mark it as resolved'
          : markersLeft
            ? 'Decide every conflict first.'
            : 'Git is working: wait for it to finish.'}
    >
      <Icon name="check" size={14} /> Save and mark resolved
    </button>
  </header>

  {#if error}
    <p class="note err" role="alert">{error}</p>
  {:else if !data}
    <p class="note">Reading the versions of the file…</p>
  {:else if !editable}
    <div class="note">
      <p>
        {#if data.binary}
          This file is not text, or it is too large for the editor.
        {:else}
          One of the two sides deleted this file: there are not two versions to merge.
        {/if}
        Resolve it by keeping one side.
      </p>
      <div class="pick">
        <button class="btn" type="button" disabled={repo.locked} onclick={() => void repo.resolve(file, first)}>{keepName(first)}</button>
        <button class="btn" type="button" disabled={repo.locked} onclick={() => void repo.resolve(file, second)}>{keepName(second)}</button>
      </div>
    </div>
  {:else}
    <!-- The toolbar: from conflict to conflict, from change to change; the ancestor (guidelines, 9.26). -->
    <div class="toolbar">
      {#if current}
        <div class="nav">
          <button class="btn small square" type="button" aria-label="Previous conflict" title="Previous conflict (Shift + F8)" disabled={blocks.length < 2} onclick={() => step(-1)}><Icon name="up" size={14} /></button>
          <span class="count">Conflict <b>{Math.min(index, blocks.length - 1) + 1}</b> of {blocks.length}</span>
          <button class="btn small square" type="button" aria-label="Next conflict" title="Next conflict (F8)" disabled={blocks.length < 2} onclick={() => step(1)}><Icon name="down" size={14} /></button>
        </div>
      {/if}
      <div class="nav">
        <button class="btn small square" type="button" aria-label="Previous change merged by git" title="Previous change merged by git (Shift + F7)" disabled={!merges.length} onclick={() => stepChange(-1)}><Icon name="up" size={14} /></button>
        <span class="count">
          {#if !merges.length}
            No change merged by git
          {:else if changeAt < 0}
            {merges.length} change{merges.length === 1 ? '' : 's'}
          {:else}
            Change <b>{Math.min(changeAt, merges.length - 1) + 1}</b> of {merges.length}
          {/if}
        </span>
        <button class="btn small square" type="button" aria-label="Next change merged by git" title="Next change merged by git (F7)" disabled={!merges.length} onclick={() => stepChange(1)}><Icon name="down" size={14} /></button>
      </div>
      {#if data.base !== null}
        <button class="btn ghost small toggle" type="button" aria-pressed={showBase} onclick={() => (showBase = !showBase)} title={showBase ? 'Hide the common ancestor' : 'Show the common ancestor, under the columns'}>
          <Icon name="panel-bottom" size={14} /> Common ancestor
        </button>
      {/if}
    </div>

    <!-- Side 1, the result, side 2: three columns, aligned row by row, that scroll as one. -->
    <div class="columns">
      {@render column(first, 1)}
      <div class="side result">
        <div class="bar">
          <b>Result</b>
          <small title="Keep a side of each conflict with its arrow or on its band; it stays editable.">Keep a side of each conflict with its arrow or on its band; it stays editable.</small>
        </div>
        <div class="result-body">
          <ConflictResult
            bind:this={result}
            value={data.merged ?? ''}
            restore={resultRestore}
            regions={blocks.map((b, i) => ({ id: i, start: b.start, end: b.end }))}
            merged={changes?.result ?? []}
            {first}
            {info}
            lineSeparator={separator}
            label="Result of the resolution"
            onchange={(next) => (text = next)}
            onedit={onEdit}
            onundo={undoPick}
            oncaret={(id) => (index = id)}
            onkeep={(id, n) => void take(n === 1 ? first : second, id)}
            onmore={moreChoices}
            onstartover={startOver}
            keepLabel={(n) => keepName(n === 1 ? first : second)}
          />
          <!-- Where the conflicts and the changes are, in the whole file: a click goes there. The
               counter and F8 say the same from the keyboard (guidelines, 9.26). -->
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <div class="strip" aria-hidden="true" onclick={onStrip}>
            {#if overview.height}
              <div class="track" style:bottom="{overview.bar}px">
                {#each overview.marks as m, i (i)}
                  <span
                    class="mark {m.kind} {m.kind === 'conflict' ? m.state : ''}"
                    class:one={m.kind === 'change' && m.n === 1}
                    class:two={m.kind === 'change' && m.n === 2}
                    class:current={m.kind === 'conflict' && m.id === Math.min(index, blocks.length - 1)}
                    style:top="{(m.top / overview.height) * 100}%"
                    style:height="max({m.kind === 'conflict' ? 4 : 2}px, {((m.bottom - m.top) / overview.height) * 100}%)"
                    title={markTitle(m)}
                  ></span>
                {/each}
              </div>
            {/if}
          </div>
        </div>
      </div>
      {@render column(second, 2)}
    </div>

    {#if showBase && data.base !== null}
      <div class="side base">
        <div class="bar"><b>Common ancestor</b><small>{baseShown.caption}</small></div>
        <CodeEditor
          value={baseShown.text}
          firstLine={baseShown.first}
          readonly
          marks={baseShown.marks}
          lineSeparator={baseBreak}
          label="Common ancestor around the current conflict, read-only"
        />
      </div>
    {/if}
  {/if}
</section>

<!-- A side, in its column: its number is its place, 1 on the left, and takes its color. -->
{#snippet column(side: Side, n: 1 | 2)}
  {@const commit = (side === 'ours' ? current?.oursLabel : current?.theirsLabel) ?? ''}
  <div class="side" class:first={n === 1} class:second={n === 2}>
    <div class="bar">
      <span class="side-chip" aria-hidden="true">{n}</span>
      <b>{names[side]}</b>
      <small class="mono" title={commit}>{commit}</small>
      <button class="btn small" type="button" disabled={!open} onclick={(e) => void keepAll(side, e.currentTarget)} title="Keep this side in every conflict left" aria-label="Keep all of {names[side].toLowerCase()}">Keep all</button>
    </div>
    {#if side === 'ours'}
      <ConflictSide
        bind:this={oursView}
        value={data?.ours ?? ''}
        lineSeparator={oursBreak}
        label={names.ours}
        place={n === 1 ? 'left' : 'right'}
        changes={changes?.ours ?? []}
        conflicts={oursConflicts}
        current={index}
        onkeep={(block) => keep('ours', block)}
        onaside={(block) => aside('ours', block)}
        onreach={(block) => (index = block)}
      />
    {:else}
      <ConflictSide
        bind:this={theirsView}
        value={data?.theirs ?? ''}
        lineSeparator={theirsBreak}
        label={names.theirs}
        place={n === 1 ? 'left' : 'right'}
        changes={changes?.theirs ?? []}
        conflicts={theirsConflicts}
        current={index}
        onkeep={(block) => keep('theirs', block)}
        onaside={(block) => aside('theirs', block)}
        onreach={(block) => (index = block)}
      />
    {/if}
  </div>
{/snippet}

<style>
  /* One card, in place of the three of the view. */
  .conflict {
    position: absolute;
    inset: 0 8px 8px;
    z-index: 6;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    border-radius: var(--radius-card);
    background: var(--panel);
    min-height: 0;
  }
  header {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--line-soft);
    min-width: 0;
  }
  .glyph {
    display: grid;
    color: var(--warn);
  }
  .names {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .names b,
  .names small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .names small {
    color: var(--muted);
    font-size: var(--fs-small);
    font-variant-numeric: tabular-nums;
  }
  .note {
    margin: 0;
    padding: 20px;
    color: var(--muted);
  }
  .note p {
    margin: 0 0 12px;
    max-width: 70ch;
  }
  .note.err {
    color: var(--bad);
    white-space: pre-wrap;
  }
  .pick {
    display: flex;
    gap: 8px;
  }

  /* Side 1, the result, side 2: the result is the widest, it is what is saved. Below 240 px a
     column no longer shrinks, and the card scrolls sideways (guidelines, 9.26). */
  .columns {
    flex: 1 1 0;
    display: grid;
    grid-template-columns: minmax(240px, 1fr) minmax(240px, 1.25fr) minmax(240px, 1fr);
    min-height: 0;
    overflow-x: auto;
  }
  /* The result, then its overview strip, at its right, beside its scrollbar. */
  .result-body {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 12px;
    min-height: 0;
  }
  .strip {
    position: relative;
    background: var(--panel);
    border-left: 1px solid var(--line-soft);
    cursor: pointer;
  }
  /* A conflict across the strip, --warn to decide, --ok decided, dashed edited by hand; a change
     merged by git in the half of its side, in its color. The current conflict is ringed in --accent. */
  /* As high as the track of the vertical scrollbar of the result, the sideways bar left out. */
  .track {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
  }
  .mark {
    position: absolute;
    left: 1px;
    right: 1px;
    border-radius: var(--radius-xs);
  }
  .mark.conflict.open {
    background: var(--warn);
  }
  .mark.conflict.kept,
  .mark.conflict.edited {
    background: var(--ok);
  }
  .mark.conflict.edited {
    background: var(--ok-soft);
    border: 1px dashed var(--ok);
  }
  .mark.current {
    outline: 1.5px solid var(--accent);
    outline-offset: 1px;
  }
  /* A change is a thin line, 2 px at least: square, too small to round. */
  .mark.change {
    border-radius: 0;
  }
  .mark.change.one {
    right: 50%;
    background: var(--l0);
  }
  .mark.change.two {
    left: 50%;
    background: var(--l1);
  }
  /* The common ancestor, under the three columns, across their width: the current conflict and the
     lines around it (guidelines, 9.26). */
  .base {
    flex: 0 0 180px;
    /* A small window keeps most of its height for the columns. */
    max-height: 40%;
    border-top: 1px solid var(--line-soft);
  }
  .side {
    display: grid;
    /* One column of the width given: the content does not widen it. */
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr);
    min-width: 0;
    min-height: 0;
    --c: var(--muted);
  }
  .side + .side {
    border-left: 1px solid var(--line-soft);
  }
  /* Side 1, on the left, and side 2 take the first two colors of the graph (guidelines, 2.2 and
     9.26), whichever version of git each is. */
  .first {
    --c: var(--l0);
  }
  .second {
    --c: var(--l1);
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 8px;
    /* As high in the three columns, the result's included, which has no button: their rows start
       at the same height (guidelines, 9.26). A small button, 24 px, and the padding and the line. */
    min-height: 33px;
    padding: 4px 10px;
    border-bottom: 1px solid var(--line-soft);
    background: color-mix(in srgb, var(--c) var(--tint-side), var(--panel));
    min-width: 0;
  }
  .result .bar,
  .base .bar {
    background: var(--panel);
  }
  .bar small {
    flex: 1;
    min-width: 0;
    color: var(--muted);
    font-size: var(--fs-small);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bar b {
    white-space: nowrap;
  }
  /* The number of a side: the letter of a file state, on the tint of its side (guidelines, 9.6). */
  .side-chip {
    flex: none;
    display: grid;
    place-items: center;
    width: 16px;
    height: 16px;
    border-radius: var(--radius-xs);
    background: color-mix(in srgb, var(--c) var(--tint-side-chip), var(--panel));
    font-family: var(--f-mono);
    font-size: var(--fs-micro);
    font-weight: var(--fw-strong);
  }

  /* The toolbar, one line between the header and the columns (guidelines, 9.26). */
  .toolbar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 6px 12px;
    border-bottom: 1px solid var(--line-soft);
    min-width: 0;
  }
  .nav {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .btn.square {
    min-width: 24px;
    padding: 2px 4px;
  }
  .count {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  /* The toggle of the common ancestor, at the right; its pressed look is shared (app.css, 9.1). */
  .toggle {
    margin-left: auto;
  }
</style>
