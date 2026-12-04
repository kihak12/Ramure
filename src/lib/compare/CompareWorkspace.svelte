<script lang="ts">
  import Icon from '../ui/Icon.svelte';
  import { display, keys } from '../ui/keys.svelte';
  import ComparePane, { ROW, type Side } from './ComparePane.svelte';
  import { comparer, FAILED, fmt, ignoredWords, placeOf, TOO_LARGE } from './compare.svelte';

  let left = $state<ComparePane>();
  let right = $state<ComparePane>();

  $effect(() => {
    comparer.panes = { left: left ?? null, right: right ?? null };
    return () => (comparer.panes = { left: null, right: null });
  });

  const NAME: Record<Side, string> = { left: 'Left', right: 'Right' };

  const comparison = $derived(comparer.comparison);
  const count = $derived(comparison?.differences.length ?? 0);
  const at = $derived(Math.min(comparer.current, count - 1));

  /** Compared, with no difference: the sentence takes its check (guidelines, 9.29). */
  const identical = $derived(!!comparison && !count);

  /** What the last comparison found, when there is no difference to go through. It stays while
   *  a newer one runs, as its marks do (guidelines, 9.29). */
  const outcome = $derived.by(() => {
    if (identical) {
      if (comparer.exact) return 'The texts are identical.';
      return `The texts are identical when ${ignoredWords(comparer.comparedWith)} ignored.`;
    }
    const only = comparer.onlyDiffers;
    return only === 'both' ? 'Only whitespace and case differ.' : only ? `Only ${only} differs.` : '';
  });
  /** The texts cannot be compared: what to do is said, with the warning icon (9.29). */
  const refused = $derived(comparer.tooLarge || comparer.failed);
  /** What the toolbar says of the two texts. What it says of the texts themselves goes as soon
   *  as it no longer holds; what it says of the last comparison stays until the next one. */
  const sentence = $derived.by(() => {
    if (comparer.tooLarge) return TOO_LARGE;
    if (comparer.failed) return FAILED;
    // A comparison that takes time says so; the marks of the last one stay meanwhile (9.29).
    if (comparer.comparing) return 'Comparing…';
    const { left, right } = comparer.texts;
    if (left.empty && right.empty) return '';
    if (left.empty) return 'Add a text on the left to compare.';
    if (right.empty) return 'Add a text on the right to compare.';
    return outcome;
  });

  /** The shortcut of "Format both", as the settings have it (9.1, 9.18). */
  const formatKey = $derived(keys.binding('compare-format-both'));
  /** A tooltip and the shortcut of its action, when one is given in the settings (9.1). */
  const withKey = (text: string, id: string) => {
    const combo = keys.binding(id);
    return combo ? `${text} (${display(combo)})` : text;
  };
  /** Why "Format both" cannot run: neither text is JSON, or both are empty (guidelines, 9.29). */
  const formatBothReason = $derived(
    !comparer.formatReason('left') || !comparer.formatReason('right')
      ? ''
      : comparer.texts.left.empty && comparer.texts.right.empty
        ? 'Nothing to format.'
        : 'Format works on JSON for now: neither text starts with “{” or “[”.',
  );

  // --- The overview strip, beside the scrollbar of the right text (guidelines, 9.29) --------

  /** Each difference as rows of the two texts lined up, and the rows of the whole. */
  const overview = $derived.by(() => {
    const marks: { top: number; rows: number; left: boolean; right: boolean }[] = [];
    if (!comparison) return { marks, total: 0 };
    let blanks = 0;
    for (const d of comparison.differences) {
      marks.push({ top: d.fromA + blanks, rows: d.rows.length, left: d.toA > d.fromA, right: d.toB > d.fromB });
      blanks += d.rows.length - (d.toA - d.fromA);
    }
    return { marks, total: comparer.texts.left.lines + blanks };
  });
  /** The height of the sideways bar, under the track of the vertical one. */
  let bar = $state(0);
  /** The height of the area the texts scroll in. */
  let viewHeight = $state(0);
  /** The space above the first line of a text, and under the last (CodeMirror's). */
  const PAD = 4;
  /** The height the marks are placed in: that of the texts, or of the area when they are shorter,
   *  so that the mark of a line stands level with it (guidelines, 9.29). */
  const height = $derived(Math.max(overview.total * ROW + 2 * PAD, viewHeight));
  /** Where row `row` is, in the height of the strip, from 0 to 1. */
  const at01 = (row: number) => (row * ROW + PAD) / height;

  /** A click on the strip: the nearest difference within 12 px, else the place clicked, to the
   *  middle of the texts. */
  function onStrip(e: MouseEvent) {
    const track = (e.currentTarget as HTMLElement).querySelector('.track');
    const box = right?.scroller();
    if (!track || !box || !overview.total) return;
    const rect = track.getBoundingClientRect();
    const y = e.clientY - rect.top;
    let best = -1;
    let distance = 13;
    overview.marks.forEach((m, i) => {
      const top = at01(m.top) * rect.height;
      const bottom = Math.max(at01(m.top + m.rows) * rect.height, top + 2);
      const d = y < top ? top - y : y > bottom ? y - bottom : 0;
      if (d < distance) {
        distance = d;
        best = i;
      }
    });
    if (best >= 0) comparer.goTo(best);
    else box.scrollTop = (y / rect.height) * box.scrollHeight - box.clientHeight / 2;
  }

  // A scroll of one text moves the other, up and down and sideways. The other's scroll that this
  // sets is not followed in turn: the text that leads keeps the lead until the next frame.
  $effect(() => {
    const panes = [left?.scroller(), right?.scroller()];
    if (panes.some((p) => !p)) return;
    const scrollers = panes as HTMLElement[];
    let leader: HTMLElement | null = null;
    let release = 0;
    const offs = scrollers.map((pane) => {
      const onScroll = () => {
        if (leader && leader !== pane) return;
        leader = pane;
        cancelAnimationFrame(release);
        release = requestAnimationFrame(() => (leader = null));
        for (const other of scrollers) {
          if (other === pane) continue;
          if (other.scrollTop !== pane.scrollTop) other.scrollTop = pane.scrollTop;
          if (other.scrollLeft !== pane.scrollLeft) other.scrollLeft = pane.scrollLeft;
        }
      };
      pane.addEventListener('scroll', onScroll, { passive: true });
      return () => pane.removeEventListener('scroll', onScroll);
    });
    const box = scrollers[1];
    const measure = () => {
      bar = box.offsetHeight - box.clientHeight;
      viewHeight = box.clientHeight;
    };
    const observer = new ResizeObserver(measure);
    observer.observe(box);
    measure();
    return () => {
      cancelAnimationFrame(release);
      observer.disconnect();
      for (const off of offs) off();
    };
  });

  /** F8 and Shift + F8, from anywhere in the module, a text included (guidelines, 9.29). */
  function onKey(e: KeyboardEvent) {
    if (e.key !== 'F8' || e.ctrlKey || e.altKey || e.metaKey) return;
    e.preventDefault();
    comparer.step(e.shiftKey ? -1 : 1);
  }
</script>

<!-- F8 is heard from anywhere in the module, the texts included. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="compare" onkeydown={onKey}>
  <!-- The toolbar: from difference to difference, the counts, then what acts on both texts. -->
  <div class="toolbar">
    <!-- From difference to difference, when there are some; otherwise the sentence says why not. -->
    {#if count}
      <div class="nav">
        <button class="btn small square" type="button" aria-label="Previous difference" title="Previous difference (Shift + F8)" onclick={() => comparer.step(-1)}
          ><Icon name="up" size={14} /></button
        >
        <span class="count">
          {#if at >= 0}
            Difference <b>{fmt(at + 1)}</b> of {fmt(count)}
          {:else}
            {fmt(count)} difference{count === 1 ? '' : 's'}
          {/if}
        </span>
        <button class="btn small square" type="button" aria-label="Next difference" title="Next difference (F8)" onclick={() => comparer.step(1)}
          ><Icon name="down" size={14} /></button
        >
      </div>
    {/if}
    {#if comparison && count}
      <span class="lines mono"><span class="plus">+{fmt(comparison.added)}</span> <span class="minus">−{fmt(comparison.removed)}</span></span>
    {/if}
    {#if sentence}
      <span class="state" class:same={identical && !comparer.comparing} class:refused title={sentence}>
        {#if refused}<Icon name="warning" size={14} />{:else if comparer.comparing}<span class="spinner" aria-hidden="true"></span>{:else if identical}<Icon name="check" size={14} />{/if}
        <span class="words">{sentence}</span>
      </span>
    {/if}
    <div class="end">
      <!-- What does not count as a difference: two toggles, named by what they change (9.1). -->
      <button
        class="btn ghost small toggle"
        type="button"
        aria-pressed={comparer.options.whitespace}
        title={withKey('Spaces and tabs at the ends of a line, and runs of them, do not count', 'compare-whitespace')}
        onclick={() => comparer.toggle('whitespace')}>Ignore whitespace</button
      >
      <button class="btn ghost small toggle" type="button" aria-pressed={comparer.options.case} title={withKey('“SELECT” and “select” are the same', 'compare-case')} onclick={() => comparer.toggle('case')}
        >Ignore case</button
      >
      <button class="btn ghost small" type="button" title={withKey('Exchange the two texts, each with its history', 'compare-swap')} onclick={() => comparer.swap()}><Icon name="swap" size={14} /> Swap sides</button>
      <button class="btn small" type="button" disabled={!!formatBothReason} title={formatBothReason || `Format both texts as JSON${formatKey ? ` (${display(formatKey)})` : ''}`} onclick={() => comparer.formatBoth()}
        >Format both</button
      >
    </div>
  </div>

  <!-- The two texts, their rows level: one grid, so that a bar or a note of one side gives its
       height to the other; each side in the order of Tab, its bar, then its text (guidelines,
       9.29). -->
  <div class="texts" class:noted={!!(comparer.errors.left || comparer.errors.right)}>
    {#each ['left', 'right'] as const as side (side)}
      {@const text = comparer.texts[side]}
      {@const reason = comparer.formatReason(side)}
      <div class="bar {side}">
        <b>{NAME[side]}</b>
        <small>{fmt(text.empty ? 0 : text.lines)} line{!text.empty && text.lines === 1 ? '' : 's'}</small>
        {#if text.json && !text.empty}<span class="chip">JSON</span>{/if}
        <span class="actions">
          <button class="btn ghost small" type="button" aria-label="Format {side} text" disabled={!!reason} title={reason || 'Format this text as JSON; Ctrl + Z undoes it'} onclick={() => comparer.format(side)}>Format</button>
          <button class="btn ghost small" type="button" aria-label="Paste in {side} text" title="Replace this text with the clipboard; Ctrl + Z brings it back" onclick={() => void comparer.paste(side)}>Paste</button>
          <button class="btn ghost small" type="button" aria-label="Copy {side} text" disabled={text.empty} title={text.empty ? 'Nothing to copy' : 'Copy this text'} onclick={() => void comparer.copy(side)}>Copy</button>
          <button class="btn ghost small" type="button" aria-label="Clear {side} text" disabled={text.empty} title={text.empty ? 'Nothing to clear' : 'Empty this text; Ctrl + Z brings it back'} onclick={() => comparer.clear(side)}>Clear</button>
        </span>
      </div>
      {#if comparer.errors.left || comparer.errors.right}
        <div class="note {side}">
          {#if comparer.errors[side]}
            <p class="warn" role="alert"><Icon name="warning" size={14} /><span>{comparer.errors[side]}</span></p>
          {/if}
        </div>
      {/if}
      {#if side === 'left'}
        <div class="body left">
          <ComparePane bind:this={left} side="left" empty="Paste or type the first text." onchange={() => comparer.changed('left')} oncaret={(line) => comparer.reached('left', line)} />
        </div>
      {:else}
        <div class="body right">
          <ComparePane bind:this={right} side="right" empty="Paste or type the second text." onchange={() => comparer.changed('right')} oncaret={(line) => comparer.reached('right', line)} />
          <!-- Where the differences are, in the whole texts: a click goes there. The counter and F8
               say the same from the keyboard (guidelines, 9.29). -->
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <div class="strip" aria-hidden="true" onclick={onStrip}>
            {#if overview.total}
              <div class="track" style:bottom="{bar}px">
                {#each overview.marks as m, i (i)}
                  {@const d = comparison?.differences[i]}
                  <span
                    class="mark"
                    class:current={i === at}
                    style:top="{at01(m.top) * 100}%"
                    style:height="max(2px, {((m.rows * ROW) / height) * 100}%)"
                    title={d ? `Difference ${fmt(i + 1)} · ${placeOf(d)}` : undefined}
                    >{#if m.left}<span class="half removed"></span>{/if}{#if m.right}<span class="half added"></span>{/if}</span
                  >
                {/each}
              </div>
            {/if}
          </div>
        </div>
      {/if}
    {/each}
  </div>
</div>

<style>
  /* One card on --side, 8 px from the edges of the module (guidelines, 9.29). */
  .compare {
    position: absolute;
    inset: 8px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    border-radius: var(--radius-card);
    background: var(--panel);
    min-height: 0;
  }
  /* The toolbar, one line over the texts, as that of the conflict editor (9.26). */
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
    flex: none;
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
  /* The counts of lines, as in the header of a diff (9.14); they give way after the sentence. */
  .lines {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    font-size: var(--fs-small);
  }
  .plus {
    color: var(--ok);
  }
  .minus {
    color: var(--bad);
  }
  /* What the texts are, when there is no difference to go through; it gives way first. */
  .state {
    flex: 0 100 auto;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--muted);
  }
  .state .words {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .state.same {
    color: var(--ink);
  }
  .state.same :global(.icon) {
    color: var(--ok);
  }
  /* The texts cannot be compared: a warning, as the note of a text that is not JSON (9.29). */
  /* The 12 px ring in the 14 px box of the icons it stands in for: the words do not move (4.1). */
  .state .spinner {
    margin: 1px;
  }
  .state.refused {
    color: var(--ink);
  }
  .state.refused :global(.icon) {
    flex: none;
    color: var(--warn);
  }
  .end {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    margin-left: auto;
  }
  /* Two texts of the same width: their bars, their notes, their bodies share the rows. */
  .texts {
    flex: 1 1 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr);
    min-height: 0;
  }
  .texts.noted {
    grid-template-rows: auto auto minmax(0, 1fr);
  }
  /* Each part in its row and its column, whatever its place in the order of Tab. */
  .texts > .left {
    grid-column: 1;
  }
  .texts > .right {
    grid-column: 2;
    border-left: 1px solid var(--line-soft);
  }
  .note {
    grid-row: 2;
  }
  .body {
    grid-row: -2 / -1;
  }
  /* As high as the bars of the conflict editor: a small button, its padding and the line (9.26). */
  .bar {
    grid-row: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 33px;
    padding: 4px 10px;
    border-bottom: 1px solid var(--line-soft);
    min-width: 0;
  }
  .bar b {
    white-space: nowrap;
  }
  .bar small {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--muted);
    font-size: var(--fs-small);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 2px;
    margin-left: auto;
    min-width: 0;
  }
  /* Why a text could not be formatted, under its bar, on --warn-soft (guidelines, 9.29). */
  .note {
    border-bottom: 1px solid var(--line-soft);
    min-width: 0;
  }
  /* A tinted box inside the card, as the warning of a diff (guidelines, 5 and 9.14). */
  .warn {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    margin: 8px 12px;
    padding: 6px 8px;
    border-radius: var(--radius);
    background: var(--warn-soft);
    font-size: var(--fs-small);
  }
  .warn :global(.icon) {
    flex: none;
    margin-top: 1px;
    color: var(--warn);
  }
  .body {
    min-width: 0;
    min-height: 0;
  }
  /* The right text, then its overview strip, at its right, beside its scrollbar. */
  .body.right {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 12px;
  }
  .strip {
    position: relative;
    background: var(--panel);
    border-left: 1px solid var(--line-soft);
    cursor: pointer;
  }
  /* As high as the track of the vertical scrollbar, the sideways bar left out. */
  .track {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
  }
  /* A difference across the strip: its lines on the left in the left half, in --bad, those on the
     right in the right half, in --ok (guidelines, 9.29). */
  .mark {
    position: absolute;
    left: 1px;
    right: 1px;
  }
  .half {
    position: absolute;
    top: 0;
    bottom: 0;
  }
  .half.removed {
    left: 0;
    right: 50%;
    background: var(--bad);
  }
  .half.added {
    left: 50%;
    right: 0;
    background: var(--ok);
  }
  .mark.current {
    outline: 1.5px solid var(--accent);
    outline-offset: 1px;
    z-index: 1;
  }
</style>
