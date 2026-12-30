<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity';
  import { fly } from 'svelte/transition';
  import { tick, untrack } from 'svelte';
  import Choice from '../ui/Choice.svelte';
  import { focusBack, focusLost } from '../ui/focus';
  import Icon from '../ui/Icon.svelte';
  import { prefs, savePrefs } from '../settings/prefs.svelte';
  import type { DiffMode } from '../../domain/settings/model/settings';
  import type { Diff } from '../../domain/git/model/types';
  import { motion } from '../ui/motion';
  import { announcer } from '../ui/announce.svelte';

  let {
    title,
    subtitle = '',
    diff,
    loading = false,
    error = '',
    selectable = null,
    busy = false,
    onapply,
    onpick,
    onclose,
  }: {
    title: string;
    subtitle?: string;
    diff: Diff | null;
    loading?: boolean;
    error?: string;
    /** Partial staging: the changed lines can be selected to be staged or unstaged. */
    selectable?: 'stage' | 'unstage' | null;
    busy?: boolean;
    /** Receives the indices of the picked lines, in `diff.text.split('\n')`. */
    onapply?: (lines: number[]) => void;
    /** Told of the lines picked whenever they change, the same indices: the commit box says when
     *  they are not staged (guidelines, 9.14). */
    onpick?: (lines: number[]) => void;
    onclose: () => void;
  } = $props();

  const MAX_LINES = 5000;
  /** Lines of the file header that name the file again, or give the SHAs of its two versions. */
  const NAMES_THE_FILE = /^(diff --git |index |--- |\+\+\+ )/;

  interface Line {
    /** Position in the text of the diff: it is what the Rust core expects. */
    index: number;
    type: 'add' | 'del' | 'ctx' | 'hunk' | 'meta';
    old: number | null;
    new: number | null;
    text: string;
    /** Number of the hunk the line belongs to. */
    hunk: number;
  }

  function parse(text: string): { lines: Line[]; cut: boolean; added: number; removed: number } {
    const lines: Line[] = [];
    let oldNo = 0;
    let newNo = 0;
    let inHunk = false;
    let hunk = -1;
    let added = 0;
    let removed = 0;
    const raw = text.split('\n');
    if (raw.at(-1) === '') raw.pop();
    for (const [index, line] of raw.entries()) {
      if (lines.length >= MAX_LINES) return { lines, cut: true, added, removed };
      const header = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/.exec(line);
      if (header) {
        oldNo = Number(header[1]);
        newNo = Number(header[2]);
        inHunk = true;
        hunk++;
        lines.push({ index, type: 'hunk', old: null, new: null, text: line, hunk });
      } else if (!inHunk || line.startsWith('diff --git ')) {
        // File header. The lines that name the file again, or give its SHAs, are left out
        // (guidelines, 9.14); those that say more stay: new or deleted file, mode, rename, binary.
        inHunk = false;
        if (!NAMES_THE_FILE.test(line)) lines.push({ index, type: 'meta', old: null, new: null, text: line, hunk });
      } else if (line.startsWith('+')) {
        added++;
        lines.push({ index, type: 'add', old: null, new: newNo++, text: line.slice(1), hunk });
      } else if (line.startsWith('-')) {
        removed++;
        lines.push({ index, type: 'del', old: oldNo++, new: null, text: line.slice(1), hunk });
      } else if (line.startsWith('\\')) {
        // “\ No newline at end of file”
        lines.push({ index, type: 'meta', old: null, new: null, text: line, hunk });
      } else {
        lines.push({ index, type: 'ctx', old: oldNo++, new: newNo++, text: line.slice(1), hunk });
      }
    }
    return { lines, cut: false, added, removed };
  }

  const parsed = $derived(diff ? parse(diff.text) : null);
  // A cut diff cannot give a reliable patch.
  const canSelect = $derived(!!selectable && !!parsed && !parsed.cut && !diff?.truncated);
  const changes = $derived(parsed?.lines.filter((l) => l.type === 'add' || l.type === 'del') ?? []);
  const verb = $derived(selectable === 'unstage' ? 'Unstage' : 'Stage');
  const SIGN = { add: '+', del: '−', ctx: '', hunk: '', meta: '' } as const;

  const selected = new SvelteSet<number>();
  let anchor = -1;

  // A new diff resets the selection and the cursor.
  $effect(() => {
    void diff;
    selected.clear();
    anchor = -1;
    cursor = -1;
  });
  // The keyboard was in the diff, on "Stage hunk" or "Stage 3 lines" for instance: the diff read
  // again has no such button, and the keyboard goes to its lines (guidelines, 9.14 and 11).
  let holding = false;
  $effect(() => {
    void diff;
    if (!holding) return;
    void tick().then(() => {
      if (focusLost() && linesEl?.isConnected) focusBack(linesEl);
    });
  });
  // The lines picked are known outside the diff, and forgotten when it closes (9.14). Told when they
  // change here, not when they are forgotten there: the lines just staged.
  $effect(() => {
    const lines = canSelect ? [...selected] : [];
    untrack(() => onpick?.(lines));
  });
  $effect(() => () => onpick?.([]));

  function toggle(line: Line, event: MouseEvent) {
    if (!canSelect || (line.type !== 'add' && line.type !== 'del')) return;
    if (event.shiftKey && anchor >= 0) {
      // Shift + click: the whole range from the last line clicked.
      const [from, to] = [Math.min(anchor, line.index), Math.max(anchor, line.index)];
      for (const change of changes) if (change.index >= from && change.index <= to) selected.add(change.index);
    } else if (selected.has(line.index)) {
      selected.delete(line.index);
    } else {
      selected.add(line.index);
    }
    anchor = line.index;
    cursor = line.index;
  }

  // --- Keyboard -------------------------------------------------------------------------------

  /** Changed line that carries the keyboard cursor, by its position in the text of the diff. */
  let cursor = $state(-1);
  let linesEl = $state<HTMLDivElement>();

  /** Moves the cursor from one changed line to another; `extend` picks the lines it crosses. */
  function move(to: number, extend: boolean) {
    if (!changes.length) return;
    const from = changes.findIndex((l) => l.index === cursor);
    const next = Math.max(0, Math.min(changes.length - 1, to));
    if (extend) {
      if (from >= 0) selected.add(changes[from].index);
      selected.add(changes[next].index);
    }
    cursor = changes[next].index;
    anchor = cursor;
    // Once the line is marked, bring it into view.
    requestAnimationFrame(() => linesEl?.querySelector('.cursor')?.scrollIntoView({ block: 'nearest' }));
  }

  // The area of the lines keeps the focus and handles the keys itself, like the other lists.
  function onKey(event: KeyboardEvent) {
    if (!canSelect || event.target !== linesEl) return;
    const at = changes.findIndex((l) => l.index === cursor);
    const line = at >= 0 ? changes[at] : null;
    switch (event.key) {
      case 'ArrowDown':
        move(at < 0 ? 0 : at + 1, event.shiftKey);
        break;
      case 'ArrowUp':
        move(at < 0 ? changes.length - 1 : at - 1, event.shiftKey);
        break;
      case 'Home':
        move(0, event.shiftKey);
        break;
      case 'End':
        move(changes.length - 1, event.shiftKey);
        break;
      case ' ':
        if (!line) return;
        if (selected.has(line.index)) selected.delete(line.index);
        else selected.add(line.index);
        break;
      case 'Enter':
        if (busy) return;
        if (selected.size) applySelection();
        else if (line) applyHunk(line.hunk);
        else return;
        break;
      default:
        return;
    }
    event.preventDefault();
  }

  // On taking the focus without a cursor, it goes to the first changed line.
  function onFocus() {
    if (canSelect && cursor < 0 && changes.length) cursor = changes[0].index;
  }

  // --- Side-by-side layout -----------------------------------------------------------------

  /** A row of the two-column table: old on the left, new on the right. */
  interface Pair {
    key: number;
    /** File or hunk header, across the whole width. */
    full: Line | null;
    left: Line | null;
    right: Line | null;
    /** Part really changed on each side, when the two lines look alike. */
    inline: { pre: string; old: string; new: string; post: string } | null;
  }

  /** What changes between two lines: their common start and end frame the difference. */
  function inlineChange(before: string, after: string): Pair['inline'] {
    let pre = 0;
    const max = Math.min(before.length, after.length);
    while (pre < max && before[pre] === after[pre]) pre++;
    let post = 0;
    while (post < max - pre && before[before.length - 1 - post] === after[after.length - 1 - post]) post++;
    // Too little in common: highlighting nearly the whole line would tell nothing.
    if (pre + post < Math.min(before.length, after.length) * 0.3) return null;
    return {
      pre: before.slice(0, pre),
      old: before.slice(pre, before.length - post),
      new: after.slice(pre, after.length - post),
      post: before.slice(before.length - post),
    };
  }

  /** Lines up the removals and additions of one change on the same rows of the table. */
  function pairUp(lines: Line[]): Pair[] {
    const out: Pair[] = [];
    let removed: Line[] = [];
    let added: Line[] = [];
    const flush = () => {
      const count = Math.max(removed.length, added.length);
      for (let k = 0; k < count; k++) {
        const left = removed[k] ?? null;
        const right = added[k] ?? null;
        out.push({
          key: (left ?? right)!.index,
          full: null,
          left,
          right,
          inline: left && right ? inlineChange(left.text, right.text) : null,
        });
      }
      removed = [];
      added = [];
    };
    for (const line of lines) {
      if (line.type === 'del') {
        // A removal after additions starts a new change.
        if (added.length) flush();
        removed.push(line);
      } else if (line.type === 'add') {
        added.push(line);
      } else {
        flush();
        if (line.type === 'ctx') out.push({ key: line.index, full: null, left: line, right: line, inline: null });
        else out.push({ key: line.index, full: line, left: null, right: null, inline: null });
      }
    }
    flush();
    return out;
  }

  const split = $derived(prefs.diffMode === 'split');
  const allPairs = $derived(parsed ? pairUp(parsed.lines) : []);
  const pairs = $derived(split ? allPairs : []);

  // A modified line is a removal and an addition that go together. Picking only one half leaves
  // the old version next to the new one, or removes the line without replacing it. Only the pairs
  // whose two lines look alike count: the others are two separate changes that chance placed side
  // by side.
  const halves = $derived.by(() => {
    const missing: number[] = [];
    if (!canSelect || !selected.size) return missing;
    for (const pair of allPairs) {
      if (!pair.inline || !pair.left || !pair.right) continue;
      const old = selected.has(pair.left.index);
      if (old !== selected.has(pair.right.index)) missing.push(old ? pair.right.index : pair.left.index);
    }
    return missing;
  });
  let root = $state<HTMLElement>();
  const pickHalves = () => {
    for (const index of halves) selected.add(index);
    // The button goes away with the warning: the focus goes back to the lines.
    root?.querySelector<HTMLElement>('.lines')?.focus();
  };
  const setMode = (mode: DiffMode) => savePrefs({ diffMode: mode });
  const MODES = [
    { value: 'unified', label: 'Unified' },
    { value: 'split', label: 'Side by side' },
  ] as const satisfies readonly { value: DiffMode; label: string }[];
  // The radio buttons of each diff are a group of their own: a hidden tab keeps its diff.
  const uid = $props.id();

  const applySelection = () => onapply?.([...selected]);
  const applyHunk = (hunk: number) => onapply?.(changes.filter((l) => l.hunk === hunk).map((l) => l.index));

  // The half warning, said as it comes or changes, not at each pick (11).
  let halvesSaid = 0;
  $effect(() => {
    const n = halves.length;
    if (n && n !== halvesSaid) announcer.say(`You picked only one half of ${n === 1 ? 'a modified line' : `${n} modified lines`}.`);
    halvesSaid = n;
  });

  // The line of the keyboard cursor, and whether it is picked, said as it moves (guidelines, 9.14
  // and 11): the area keeps the focus, and the line itself cannot take it.
  const keysId = `diff-keys-${uid}`;
  $effect(() => {
    if (cursor < 0 || !parsed) return;
    const line = parsed.lines.find((l) => l.index === cursor);
    if (!line || (line.type !== 'add' && line.type !== 'del')) return;
    const where = line.type === 'add' ? `Added line ${line.new}` : `Removed line ${line.old}`;
    announcer.say(`${where}${selected.has(line.index) ? ', picked' : ''}: ${line.text.trim() || 'empty'}`);
  });
</script>

<section
  class="diff"
  bind:this={root}
  onfocusin={() => (holding = true)}
  onfocusout={(e) => {
    // Gone to another part of the window: a button that leaves takes the keyboard nowhere, it does not count.
    if (e.relatedTarget && !root?.contains(e.relatedTarget as Node)) holding = false;
  }} aria-label="Diff of {title}" in:fly={{ y: 14, duration: motion.med }} out:fly={{ y: 10, duration: motion.fast }}>
  <header>
    <div class="names">
      <b class="mono" {title}>{title}</b>
      {#if subtitle}<small>{subtitle}</small>{/if}
    </div>
    {#if canSelect && selected.size}
      <button
        class="btn small"
        type="button"
        onclick={() => {
          // The button goes with the selection: the keyboard goes to the lines.
          selected.clear();
          void tick().then(() => focusLost() && linesEl && focusBack(linesEl));
        }}>Clear selection</button
      >
      <button class="btn primary small" type="button" disabled={busy} onclick={applySelection} title="Enter, in the list of lines">
        {verb} {selected.size.toLocaleString('en-US')} line{selected.size === 1 ? '' : 's'}
      </button>
    {:else if canSelect}
      <small class="hint" title="From the keyboard: ↑ and ↓ to move from one line to the next, Home and End to go to the ends, Space to pick a line or let go of it, Shift to extend, Enter to confirm">Click lines to {selectable === 'unstage' ? 'unstage' : 'stage'} only some of them</small>
    {/if}
    {#if parsed && (parsed.added || parsed.removed)}
      <span class="count mono"><span class="plus">+{parsed.added}</span> <span class="minus">−{parsed.removed}</span></span>
    {/if}
    <!-- The layout, a choice in compact segments (9.19), as high as the small buttons of the header:
         one stop, on the layout shown; the arrows change it. -->
    <div class="modes">
      <Choice name="diff-mode-{uid}" layout="segments" compact label="Diff layout" value={split ? 'split' : 'unified'} options={MODES} onchange={setMode} />
    </div>
    <!-- An action of the card in its header: a small standard button (9.1). -->
    <button class="btn small" type="button" onclick={onclose} title="Close the diff (Escape)"><Icon name="x" size={14} /> Close</button>
  </header>
  {#if canSelect}
    <p class="spoken" id={keysId}>↑ and ↓ move from one changed line to the next, Home and End go to the ends, Space picks a line or lets go of it, Shift extends, Enter stages what is picked.</p>
  {/if}

  {#if error}
    <p class="note err" role="alert">{error}</p>
  {:else if loading && !parsed}
    <p class="note">Loading the diff…</p>
  {:else if parsed && parsed.lines.length === 0}
    <p class="note">No content changes to show: the file is empty, or only its mode changed.</p>
  {:else if parsed && split}
    <!-- The area keeps the focus and handles the keys, like the lists of the application. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_static_element_interactions, a11y_no_noninteractive_element_interactions -->
    <div
      class="lines mono"
      class:selectable={canSelect}
      class:has-cursor={cursor >= 0}
      tabindex="0"
      role="region"
      aria-label="Lines of {title}"
      aria-describedby={canSelect ? keysId : undefined}
      bind:this={linesEl}
      onkeydown={onKey}
      onfocus={onFocus}
    >
      <table class="split">
        <colgroup><col class="c-no" /><col class="c-sign" /><col /><col class="c-no" /><col class="c-sign" /><col /></colgroup>
        <tbody>
          {#each pairs as pair (pair.key)}
            {#if pair.full}
              <tr class="t-{pair.full.type}">
                <td class="code" colspan="6">
                  <!-- The header of a hunk: a band of its own height, its text and its button centered in it (9.14). -->
                  {#if pair.full.type === 'hunk'}<span class="head"
                      >{pair.full.text}{#if canSelect}<button
                          class="btn small hunk-btn"
                          type="button"
                          disabled={busy}
                          aria-label="{verb} hunk {pair.full.hunk + 1}"
                          onclick={() => applyHunk(pair.full!.hunk)}
                          >{verb} hunk</button
                        >{/if}</span
                    >{:else}{pair.full.text}{/if}
                </td>
              </tr>
            {:else}
              {@const left = pair.left}
              {@const right = pair.right}
              {@const leftPick = canSelect && left?.type === 'del'}
              {@const rightPick = canSelect && right?.type === 'add'}
              <tr>
                <td class="no">{left?.old ?? ''}</td>
                <!-- svelte-ignore a11y_click_events_have_key_events -->
                <td
                  class="half"
                  colspan="2"
                  class:c-del={left?.type === 'del'}
                  class:c-void={!left}
                  class:pickable={leftPick}
                  class:cursor={leftPick && left?.index === cursor}
                  class:picked={left ? selected.has(left.index) : false}
                  onclick={(e) => left && toggle(left, e)}
                >
                  <span class="sign">{#if left?.type === 'del'}−{/if}</span>{#if left}{#if pair.inline && left.type === 'del'}{pair.inline.pre}<mark>{pair.inline.old}</mark>{pair.inline.post}{:else}{left.text}{/if}{/if}
                </td>
                <td class="no">{right?.new ?? ''}</td>
                <!-- svelte-ignore a11y_click_events_have_key_events -->
                <td
                  class="half"
                  colspan="2"
                  class:c-add={right?.type === 'add'}
                  class:c-void={!right}
                  class:pickable={rightPick}
                  class:cursor={rightPick && right?.index === cursor}
                  class:picked={right ? selected.has(right.index) : false}
                  onclick={(e) => right && toggle(right, e)}
                >
                  <span class="sign">{#if right?.type === 'add'}+{/if}</span>{#if right}{#if pair.inline && right.type === 'add'}{pair.inline.pre}<mark>{pair.inline.new}</mark>{pair.inline.post}{:else}{right.text}{/if}{/if}
                </td>
              </tr>
            {/if}
          {/each}
        </tbody>
      </table>
      {#if parsed.cut || diff?.truncated}
        <p class="note">This diff is too long: only its beginning is shown.</p>
      {/if}
    </div>
  {:else if parsed}
    <!-- The area keeps the focus and handles the keys, like the lists of the application. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_static_element_interactions, a11y_no_noninteractive_element_interactions -->
    <div
      class="lines mono"
      class:selectable={canSelect}
      class:has-cursor={cursor >= 0}
      tabindex="0"
      role="region"
      aria-label="Lines of {title}"
      aria-describedby={canSelect ? keysId : undefined}
      bind:this={linesEl}
      onkeydown={onKey}
      onfocus={onFocus}
    >
      <table>
        <tbody>
          {#each parsed.lines as line (line.index)}
            {@const pickable = canSelect && (line.type === 'add' || line.type === 'del')}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <tr
              class="t-{line.type}"
              class:pickable
              class:cursor={pickable && line.index === cursor}
              class:picked={selected.has(line.index)}
              aria-selected={pickable ? selected.has(line.index) : undefined}
              onclick={(e) => toggle(line, e)}
            >
              <td class="no">{line.old ?? ''}</td>
              <td class="no">{line.new ?? ''}</td>
              <td class="sign">{SIGN[line.type]}</td>
              <td class="code">
                {#if line.type === 'hunk'}<span class="head"
                    >{line.text}{#if canSelect}<button
                        class="btn small hunk-btn"
                        type="button"
                        disabled={busy}
                        aria-label="{verb} hunk {line.hunk + 1}"
                        onclick={() => applyHunk(line.hunk)}
                        >{verb} hunk</button
                      >{/if}</span
                  >{:else}{line.text}{/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if parsed.cut || diff?.truncated}
        <p class="note">This diff is too long: only its beginning is shown.</p>
      {/if}
    </div>
  {/if}

  <!-- Under the lines, so as not to move them under the pointer while they are being picked. -->
  {#if halves.length}
    <p class="lonely">
      <Icon name="warning" size={14} />
      <span>
        You picked only one half of {halves.length === 1 ? 'a modified line' : `${halves.length} modified lines`}: the old version and
        the new one will not be {selectable === 'unstage' ? 'unstaged' : 'staged'} together.
      </span>
      <button class="btn small" type="button" onclick={pickHalves}>Pick the other half</button>
    </p>
  {/if}
</section>

<style>
  .diff > .lonely {
    grid-row: 3;
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 8px 12px;
    padding: 6px 8px;
    border-radius: var(--radius-s);
    background: var(--warn-soft);
    font-size: var(--fs-small);
  }
  .lonely :global(svg) {
    flex: none;
    color: var(--warn);
  }
  .lonely span {
    flex: 1;
    min-width: 0;
  }
  .diff {
    position: absolute;
    inset: 0;
    z-index: 3;
    display: grid;
    /* The header, the lines, which take the room, then the warning when there is one. */
    grid-template-rows: auto minmax(0, 1fr) auto;
    background: var(--panel);
  }
  .diff > :global(*) {
    grid-row: 2;
  }
  .diff > header {
    grid-row: 1;
  }
  /* At the narrowest, the header wraps rather than cut "Close" (9.14). */
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    padding: 6px 10px 6px 12px;
    border-bottom: 1px solid var(--line-soft);
    min-width: 0;
  }
  /* The name of the file keeps a place of its own: the hint and the counts give way before it. */
  .names {
    flex: 1 0 80px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    line-height: 1.3;
  }
  .names b,
  .names small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .names b {
    font-size: var(--fs-body);
  }
  .names small,
  .hint {
    color: var(--muted);
    font-size: var(--fs-small);
  }
  .hint {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .count {
    font-size: var(--fs-label);
    white-space: nowrap;
  }
  /* The layout: segments, which never shrink; the hint gives way first (9.14). */
  .modes {
    flex: none;
  }
  .plus {
    color: var(--ok);
  }
  .minus {
    color: var(--bad);
  }
  .note {
    margin: 0;
    padding: 16px;
    color: var(--muted);
  }
  .note.err {
    color: var(--bad);
    white-space: pre-wrap;
  }
  .lines {
    overflow: auto;
    font-size: var(--fs-code);
    line-height: 18px;
    min-height: 0;
  }
  .lines:focus-visible {
    outline-offset: -2px;
  }
  /* The keyboard cursor shows on its line, as an inner ring: no frame around the list
     (guidelines, section 9.6). Without a cursor, the frame stays, so that the focus always shows. */
  .lines.selectable.has-cursor:focus-visible {
    outline: none;
  }
  .lines:focus-visible .cursor {
    outline: 1.5px solid var(--accent);
    outline-offset: -1.5px;
  }
  table {
    border-collapse: collapse;
    min-width: 100%;
  }
  td {
    padding: 0;
    white-space: pre;
    vertical-align: top;
  }
  .no {
    width: 1%;
    min-width: 44px;
    padding: 0 8px;
    text-align: right;
    color: var(--muted);
    user-select: none;
    opacity: 0.75;
  }
  .sign {
    width: 16px;
    text-align: center;
    user-select: none;
  }
  .code {
    padding-right: 16px;
  }
  .t-add {
    background: color-mix(in srgb, var(--ok) var(--tint-added), transparent);
  }
  .t-add .sign {
    color: var(--ok);
  }
  .t-del {
    background: color-mix(in srgb, var(--bad) var(--tint-removed), transparent);
  }
  .t-del .sign {
    color: var(--bad);
  }
  .t-hunk {
    background: var(--bg);
    color: var(--muted);
  }
  .t-meta {
    color: var(--muted);
  }
  .t-hunk .code,
  .t-meta .code {
    padding-left: 4px;
  }
  /* Side by side: two halves of equal width, long lines wrap. */
  .split {
    width: 100%;
    table-layout: fixed;
  }
  .split .c-no {
    width: 46px;
  }
  .split .c-sign {
    width: 18px;
  }
  .split .half {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    padding-right: 10px;
    border-right: 1px solid var(--line-soft);
  }
  /* The edge of the card closes the new side. A border there would stick out of the table by half
     its width, as borders do in a collapsed table, and scroll the lines sideways by a pixel. */
  .split .half:last-child {
    border-right: 0;
  }
  .split .half .sign {
    display: inline-block;
    width: 18px;
    text-align: center;
  }
  .split .no {
    width: auto;
    min-width: 0;
    padding: 0 6px;
  }
  .c-del {
    background: color-mix(in srgb, var(--bad) var(--tint-removed), transparent);
  }
  .c-del .sign {
    color: var(--bad);
  }
  .c-add {
    background: color-mix(in srgb, var(--ok) var(--tint-added), transparent);
  }
  .c-add .sign {
    color: var(--ok);
  }
  /* A side with no line facing a line of the other: a hatch, which says "nothing here" (9.14). */
  .c-void {
    background: repeating-linear-gradient(135deg, transparent 0 6px, color-mix(in srgb, var(--muted) var(--tint-void), transparent) 6px 12px);
  }
  mark {
    border-radius: var(--radius-xs);
    color: inherit;
  }
  .c-del mark {
    background: color-mix(in srgb, var(--bad) calc(var(--tint-removed) + var(--tint-line-pick)), transparent);
  }
  .c-add mark {
    background: color-mix(in srgb, var(--ok) calc(var(--tint-added) + var(--tint-line-pick)), transparent);
  }
  .c-del.pickable:hover {
    background: color-mix(in srgb, var(--bad) calc(var(--tint-removed) + var(--tint-line-hover)), transparent);
  }
  .c-add.pickable:hover {
    background: color-mix(in srgb, var(--ok) calc(var(--tint-added) + var(--tint-line-hover)), transparent);
  }
  .c-del.picked,
  .c-del.picked:hover {
    background: color-mix(in srgb, var(--bad) calc(var(--tint-removed) + var(--tint-line-pick)), transparent);
  }
  .c-add.picked,
  .c-add.picked:hover {
    background: color-mix(in srgb, var(--ok) calc(var(--tint-added) + var(--tint-line-pick)), transparent);
  }

  /* Picking lines: a picked line shows by its stronger tint and its bold sign, with no colored bar
     on the edge. */
  .pickable {
    cursor: pointer;
    transition: background var(--t-fast) var(--ease);
  }
  .pickable.t-add:hover {
    background: color-mix(in srgb, var(--ok) calc(var(--tint-added) + var(--tint-line-hover)), transparent);
  }
  .pickable.t-del:hover {
    background: color-mix(in srgb, var(--bad) calc(var(--tint-removed) + var(--tint-line-hover)), transparent);
  }
  .picked.t-add,
  .picked.t-add:hover {
    background: color-mix(in srgb, var(--ok) calc(var(--tint-added) + var(--tint-line-pick)), transparent);
  }
  .picked.t-del,
  .picked.t-del:hover {
    background: color-mix(in srgb, var(--bad) calc(var(--tint-removed) + var(--tint-line-pick)), transparent);
  }
  .picked .sign {
    font-weight: var(--fw-strong);
  }
  /* The band of a hunk header is 28 px high, with its button or without: the 24 px button keeps
     2 px above and below, and the text is centered with it (guidelines, 9.14). */
  .head {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 28px;
  }
  /* Side by side, a long header wraps as the lines do: its button stays in the card. */
  .split .head {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  /* A small standard button (9.1), in the interface font inside the code of the diff, and in
     `--ink`, not in the `--muted` of the header. */
  .hunk-btn {
    flex: none;
    color: var(--ink);
    font-family: var(--f-ui);
  }
  /* The lines scroll and would cut its ring: it is drawn inside it (9.6). */
  .hunk-btn:focus-visible {
    outline-offset: -2px;
  }
</style>
