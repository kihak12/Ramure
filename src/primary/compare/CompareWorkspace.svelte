<script lang="ts">
  import { tick } from 'svelte';
  import { flip } from 'svelte/animate';
  import { fade } from 'svelte/transition';
  import { focusBack, focusLost } from '../ui/focus';
  import Icon from '../ui/Icon.svelte';
  import { comboOf, keys } from '../app/keys.svelte';
  import { display } from '../ui/combo';
  import { motion } from '../ui/motion';
  import ComparePane, { ROW, type Side } from './ComparePane.svelte';
  import { comparisons, FAILED, fmt, FULL, ignoredWords, LANGUAGE, panes, placeOf, TOO_LARGE, type CompareTab } from './compare.svelte';

  let left = $state<ComparePane>();
  let right = $state<ComparePane>();

  $effect(() => {
    panes.left = left ?? null;
    panes.right = right ?? null;
    return () => {
      panes.left = null;
      panes.right = null;
    };
  });

  /** The comparison shown: the toolbar, the bars and the texts are its own. */
  const active = $derived(comparisons.active);

  // --- The tabs of the comparisons (guidelines, 9.7 and 9.29) -------------------------------

  let tabsEl = $state<HTMLElement>();

  // The active tab stays on screen when the tabs overflow: the bar scrolls to it.
  $effect(() => {
    void comparisons.activeId;
    void tick().then(() => tabsEl?.querySelector('.tab.current')?.scrollIntoView({ block: 'nearest', inline: 'nearest' }));
  });

  // A tab closed with the keyboard on it, its name or its cross: the keyboard goes to the tab
  // shown in its place (guidelines, 9.29 and 11).
  let tabCount = comparisons.tabs.length;
  $effect(() => {
    const now = comparisons.tabs.length;
    const closed = now < tabCount;
    tabCount = now;
    if (!closed) return;
    void tick().then(() => {
      if (focusLost()) focusBack(tabsEl?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]'));
    });
  });

  /** "412 lines on the left, 398 on the right", for the tooltip of a tab. */
  const linesOf = (t: CompareTab) => {
    const n = (side: Side) => (t.texts[side].empty ? 0 : t.texts[side].lines);
    return `${fmt(n('left'))} line${n('left') === 1 ? '' : 's'} on the left, ${fmt(n('right'))} on the right`;
  };
  /** The tooltip of a tab: its name, its counts and its state (guidelines, 9.29). */
  const tipOf = (t: CompareTab) => [t.title, linesOf(t), t.state].filter(Boolean).join(' · ');

  /** The tab list (9.7): ← and → go to the previous and the next tab, Home and End to the first
   *  and the last, which open as they take the keyboard; Enter gives it to the left text; F2
   *  renames (9.29). */
  function tabKey(e: KeyboardEvent, t: CompareTab) {
    const tabs = comparisons.tabs;
    if (e.key === 'Enter') {
      e.preventDefault();
      panes.left?.focus();
      return;
    }
    if (e.key === 'F2' && !e.ctrlKey && !e.altKey && !e.shiftKey) {
      e.preventDefault();
      comparisons.startRename(t);
      return;
    }
    const at = tabs.indexOf(t);
    const to = e.key === 'ArrowRight' ? at + 1 : e.key === 'ArrowLeft' ? at - 1 : e.key === 'Home' ? 0 : e.key === 'End' ? tabs.length - 1 : null;
    if (to === null) return;
    e.preventDefault();
    const next = tabs[(to + tabs.length) % tabs.length];
    comparisons.show(next);
    comparisons.announce();
    void tick().then(() => tabsEl?.querySelectorAll<HTMLElement>('[role="tab"]')[comparisons.tabs.indexOf(next)]?.focus());
  }

  /** The field of a name, as it shows: its text selected. */
  function field(input: HTMLInputElement) {
    input.focus();
    input.select();
  }

  /** Enter or leaving the field keeps the name; Escape takes it back. The keyboard, when it was
   *  in the field, goes back to the tab. */
  function endRename(input: HTMLInputElement, keep: boolean) {
    const t = comparisons.renaming;
    if (!t) return;
    const hadFocus = document.activeElement === input;
    if (keep) comparisons.rename(t, input.value);
    comparisons.renaming = null;
    if (hadFocus) void tick().then(() => tabsEl?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')?.focus());
  }

  function renameKey(e: KeyboardEvent) {
    const input = e.currentTarget as HTMLInputElement;
    if (e.key === 'Enter') {
      e.preventDefault();
      endRename(input, true);
    } else if (e.key === 'Escape') {
      // Escape takes the name back, and closes nothing else.
      e.preventDefault();
      e.stopPropagation();
      endRename(input, false);
    }
  }

  const NAME: Record<Side, string> = { left: 'Left', right: 'Right' };

  const comparison = $derived(active.comparison);
  const count = $derived(comparison?.differences.length ?? 0);
  const at = $derived(Math.min(active.current, count - 1));

  /** Compared, with no difference: the sentence takes its check (guidelines, 9.29). */
  const identical = $derived(!!comparison && !count);

  /** What the last comparison found, when there is no difference to go through. It stays while
   *  a newer one runs, as its marks do (guidelines, 9.29). */
  const outcome = $derived.by(() => {
    if (identical) {
      if (active.exact) return 'The texts are identical.';
      return `The texts are identical when ${ignoredWords(active.comparedWith)} ignored.`;
    }
    const only = active.onlyDiffers;
    return only === 'both' ? 'Only whitespace and case differ.' : only ? `Only ${only} differs.` : '';
  });
  /** The texts cannot be compared: what to do is said, with the warning icon (9.29). */
  const refused = $derived(active.tooLarge || active.failed);
  /** What the toolbar says of the two texts. What it says of the texts themselves goes as soon
   *  as it no longer holds; what it says of the last comparison stays until the next one. */
  const sentence = $derived.by(() => {
    if (active.tooLarge) return TOO_LARGE;
    if (active.failed) return FAILED;
    // A comparison that takes time says so; the marks of the last one stay meanwhile (9.29).
    if (active.comparing) return 'Comparing…';
    const { left, right } = active.texts;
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
  /** What the "+" opens, with its shortcut, or why it cannot (guidelines, 9.7 and 9.29). */
  // Its name says what it opens, even disabled; its tooltip, why it is, which a screen reader
  // hears as its description (9.7).
  const newName = $derived(withKey('New comparison', 'compare-tab-new'));
  /** Why "Format both" cannot run: neither text reads as JSON, SQL or XML, or both are empty
   *  (guidelines, 9.29). */
  const formatBothReason = $derived(
    !active.formatReason('left') || !active.formatReason('right')
      ? ''
      : active.texts.left.empty && active.texts.right.empty
        ? 'Nothing to format.'
        : 'Format works on JSON, SQL and XML for now: neither text reads as one.',
  );
  /** "Format both texts as SQL", when the texts it formats read as one language. */
  const formatBothTitle = $derived.by(() => {
    const languages = new Set((['left', 'right'] as const).filter((side) => !active.formatReason(side)).map((side) => active.texts[side].language));
    const [language] = languages;
    return languages.size === 1 && language ? `Format both texts as ${LANGUAGE[language]}` : 'Format both texts';
  });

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
    return { marks, total: active.texts.left.lines + blanks };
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
    if (best >= 0) active.goTo(best);
    else box.scrollTop = (y / rect.height) * box.scrollHeight - box.clientHeight / 2;
  }

  // --- The channel of the copies, between the two texts (guidelines, 9.29) -------------------

  /** How far the texts are scrolled down: the buttons of the channel follow their rows. */
  let scrollTop = $state(0);
  /** Where the mouse is, over the texts or the channel; null when it is elsewhere. */
  let pointerY: number | null = null;

  /** The difference that holds row `row` of the texts lined up; -1 for none. */
  function differenceAt(row: number) {
    const marks = overview.marks;
    let lo = 0;
    let hi = marks.length - 1;
    while (lo <= hi) {
      const mid = (lo + hi) >> 1;
      if (row < marks[mid].top) hi = mid - 1;
      else if (row >= marks[mid].top + marks[mid].rows) lo = mid + 1;
      else return mid;
    }
    return -1;
  }

  /** The difference under the mouse, as the texts are scrolled now; -1 for none. */
  function underPointer() {
    const box = right?.scroller();
    if (pointerY === null || !box || !comparison || active.edited) return -1;
    const y = pointerY - box.getBoundingClientRect().top;
    if (y < 0 || y >= box.clientHeight) return -1;
    return differenceAt(Math.floor((y + box.scrollTop - PAD) / ROW));
  }

  /** The mouse over the texts or the channel: the difference under it shows its buttons, its
   *  lines tinted. Over a button, its own: a button is taller than a row (9.29). */
  function onPointer(e: MouseEvent) {
    pointerY = e.clientY;
    const button = e.target instanceof Element ? e.target.closest('[data-difference]') : null;
    active.hover(button ? Number(button.getAttribute('data-difference')) : underPointer());
  }

  function offPointer() {
    pointerY = null;
    active.hover(-1);
  }

  /** The buttons shown: those of the current difference and of the one under the mouse, at the
   *  first row of each, kept in view while the rows of a tall one are. */
  const pairs = $derived.by(() => {
    if (!comparison || active.edited) return [];
    const shown = [...new Set([at, active.hovered])].filter((i) => i >= 0 && i < overview.marks.length);
    return shown.flatMap((i) => {
      const m = overview.marks[i];
      const start = PAD + m.top * ROW - scrollTop;
      const end = start + m.rows * ROW;
      if (end <= 0 || start >= viewHeight) return [];
      // A button of 24 px on a row of 18: 3 px above it, 2 px from the top of the area at least.
      return [{ i, d: comparison.differences[i], y: Math.min(Math.max(start - 3, 2), end - 21) }];
    });
  });

  /** The tooltip of a button: what it does, with its shortcut on the current difference. */
  const copyTip = (i: number, to: Side, removes: boolean) => {
    const text = removes ? `Remove from the ${to}` : `Copy to the ${to}`;
    return i === at ? withKey(text, `compare-copy-difference-${to}`) : text;
  };

  /** Ctrl + Z, from anywhere in the module but a field, undoes a copy while it is the last change
   *  to either text (9.29); otherwise it is left to what has the keyboard. */
  function onKeyCapture(e: KeyboardEvent) {
    if (comboOf(e) !== 'Ctrl+Z' || (e.target instanceof Element && e.target.closest('input, textarea'))) return;
    if (!active.undoCopy()) return;
    e.preventDefault();
    e.stopPropagation();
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
        // The channel follows, and the difference under a mouse that stays still changes.
        scrollTop = pane.scrollTop;
        if (pointerY !== null) active.hover(underPointer());
      };
      pane.addEventListener('scroll', onScroll, { passive: true });
      return () => pane.removeEventListener('scroll', onScroll);
    });
    const box = scrollers[1];
    const measure = () => {
      bar = box.offsetHeight - box.clientHeight;
      viewHeight = box.clientHeight;
      scrollTop = box.scrollTop;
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
    active.step(e.shiftKey ? -1 : 1);
  }

  /** A middle click outside the two texts pastes nothing. On Linux the web view pastes the
   *  selection of the screen into the text that last had the caret, wherever the click lands:
   *  closing a comparison with the middle button would fill the one shown in its place. */
  function noPaste(e: MouseEvent) {
    if (e.button === 1 && !(e.target instanceof Element && e.target.closest('.cm-editor'))) e.preventDefault();
  }
</script>

<!-- F8 is heard from anywhere in the module, the tabs and the texts included; a middle click
     pastes only into a text. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="workspace" onkeydown={onKey} onkeydowncapture={onKeyCapture} onmouseup={noPaste}>
  <!-- The comparisons, one per tab (guidelines, 9.7 and 9.29). -->
  <div class="tabs" role="tablist" aria-label="Comparisons" bind:this={tabsEl}>
    {#each comparisons.tabs as t (t.id)}
      {@const current = t === active}
      <div class="tab" class:current animate:flip={{ duration: motion.med }} in:fade={{ duration: motion.med }}>
        {#if comparisons.renaming === t}
          <input
            class="field rename"
            type="text"
            value={t.title}
            aria-label="Name of {t.title}"
            spellcheck="false"
            use:field
            onkeydown={renameKey}
            onblur={(e) => endRename(e.currentTarget, true)}
          />
        {:else}
          <button
            class="open"
            type="button"
            role="tab"
            aria-selected={current}
            tabindex={current ? 0 : -1}
            title={tipOf(t)}
            onclick={() => comparisons.show(t)}
            ondblclick={() => comparisons.startRename(t)}
            onkeydown={(e) => tabKey(e, t)}
            onauxclick={(e) => {
              // Middle click: closes the comparison.
              if (e.button === 1) comparisons.close(t);
            }}
          >
            <span class="name">{t.title}</span>
            <!-- Its state, as the toolbar says it: the number of differences, or the check. -->
            {#if t.found}
              <span class="chip" aria-hidden="true">{t.found > 999 ? '999+' : fmt(t.found)}</span>
            {:else if t.found === 0}
              <span class="same" aria-hidden="true"><Icon name="check" size={14} /></span>
            {/if}
            {#if t.state}<span class="spoken">, {t.state}</span>{/if}
          </button>
        {/if}
        <button
          class="close"
          type="button"
          tabindex={current ? 0 : -1}
          aria-label="Close {t.title}"
          title={current ? withKey('Close comparison', 'compare-tab-close') : 'Close comparison'}
          onclick={() => comparisons.close(t)}
        >
          <Icon name="x" size={14} />
        </button>
      </div>
    {/each}
    <button class="add" type="button" aria-label={newName} title={comparisons.full ? FULL : newName} disabled={comparisons.full} onclick={() => comparisons.open()}>
      <Icon name="plus" size={16} />
    </button>
  </div>

  <div class="views">
    <div class="compare">
      <!-- The toolbar: from difference to difference, the counts, then what acts on both texts. -->
      <div class="toolbar">
        <!-- From difference to difference, when there are some; otherwise the sentence says why not. -->
        {#if count}
          <div class="nav">
            <button class="btn small square" type="button" aria-label="Previous difference" title="Previous difference (Shift + F8)" onclick={() => active.step(-1)}
              ><Icon name="up" size={14} /></button
            >
            <span class="count">
              {#if at >= 0}
                Difference <b>{fmt(at + 1)}</b> of {fmt(count)}
              {:else}
                {fmt(count)} difference{count === 1 ? '' : 's'}
              {/if}
            </span>
            <button class="btn small square" type="button" aria-label="Next difference" title="Next difference (F8)" onclick={() => active.step(1)}
              ><Icon name="down" size={14} /></button
            >
          </div>
        {/if}
        {#if comparison && count}
          <span class="lines mono"><span class="plus">+{fmt(comparison.added)}</span> <span class="minus">−{fmt(comparison.removed)}</span></span>
        {/if}
        {#if sentence}
          <span class="state" class:same={identical && !active.comparing} class:refused title={sentence}>
            {#if refused}<Icon name="warning" size={14} />{:else if active.comparing}<span class="spinner" aria-hidden="true"></span>{:else if identical}<Icon name="check" size={14} />{/if}
            <span class="words">{sentence}</span>
          </span>
        {/if}
        <div class="end">
          <!-- What does not count as a difference: two toggles, named by what they change (9.1). -->
          <button
            class="btn ghost small toggle"
            type="button"
            aria-pressed={active.options.whitespace}
            title={withKey('Spaces and tabs at the ends of a line, and runs of them, do not count', 'compare-whitespace')}
            onclick={() => active.toggle('whitespace')}>Ignore whitespace</button
          >
          <button class="btn ghost small toggle" type="button" aria-pressed={active.options.case} title={withKey('“SELECT” and “select” are the same', 'compare-case')} onclick={() => active.toggle('case')}
            >Ignore case</button
          >
          <button class="btn ghost small" type="button" title={withKey('Exchange the two texts, each with its history', 'compare-swap')} onclick={() => active.swap()}><Icon name="swap" size={14} /> Swap sides</button>
          <button class="btn small" type="button" disabled={!!formatBothReason} title={formatBothReason || `${formatBothTitle}${formatKey ? ` (${display(formatKey)})` : ''}`} onclick={() => active.formatBoth()}
            >Format both</button
          >
        </div>
      </div>

      <!-- The two texts, their rows level: one grid, so that a bar or a note of one side gives its
           height to the other; each side in the order of Tab, its bar, then its text (guidelines,
           9.29). -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="texts" class:noted={!!(active.errors.left || active.errors.right)} onmousemove={onPointer} onmouseleave={offPointer}>
        {#each ['left', 'right'] as const as side (side)}
          {@const text = active.texts[side]}
          {@const reason = active.formatReason(side)}
          <div class="bar {side}">
            <b>{NAME[side]}</b>
            <small>{fmt(text.empty ? 0 : text.lines)} line{!text.empty && text.lines === 1 ? '' : 's'}</small>
            {#if text.language && !text.empty}<span class="chip">{LANGUAGE[text.language]}</span>{/if}
            <span class="actions">
              <button class="btn ghost small" type="button" aria-label="Format {side} text" disabled={!!reason} title={reason || `Format this text as ${LANGUAGE[text.language!]}; Ctrl + Z undoes it`} onclick={() => active.format(side)}>Format</button>
              <button class="btn ghost small" type="button" aria-label="Paste in {side} text" title="Replace this text with the clipboard; Ctrl + Z brings it back" onclick={() => void active.paste(side)}>Paste</button>
              <button class="btn ghost small" type="button" aria-label="Copy {side} text" disabled={text.empty} title={text.empty ? 'Nothing to copy' : 'Copy this text'} onclick={() => void active.copy(side)}>Copy</button>
              <button class="btn ghost small" type="button" aria-label="Clear {side} text" disabled={text.empty} title={text.empty ? 'Nothing to clear' : 'Empty this text; Ctrl + Z brings it back'} onclick={() => active.clear(side)}>Clear</button>
            </span>
          </div>
          {#if active.errors.left || active.errors.right}
            <div class="note {side}">
              {#if active.errors[side]}
                <p class="warn" role="alert"><Icon name="warning" size={14} /><span>{active.errors[side]}</span></p>
              {/if}
            </div>
          {/if}
          {#if side === 'left'}
            <div class="body left">
              <ComparePane bind:this={left} side="left" empty="Paste or type the first text." onchange={() => active.changed('left')} oncaret={(line) => active.reached('left', line)} />
            </div>
          {:else}
            <div class="body right">
              <ComparePane bind:this={right} side="right" empty="Paste or type the second text." onchange={() => active.changed('right')} oncaret={(line) => active.reached('right', line)} />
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
        <!-- The channel of the copies, between the two texts, under the line of the bars (9.29). -->
        <div class="gap bar-row" aria-hidden="true"></div>
        {#if active.errors.left || active.errors.right}<div class="gap note-row" aria-hidden="true"></div>{/if}
        <div class="channel">
          <div class="lane" style:bottom="{bar}px">
            {#each pairs as p (p.i)}
              {@const n = fmt(p.i + 1)}
              {@const removesRight = p.d.toA === p.d.fromA}
              {@const removesLeft = p.d.toB === p.d.fromB}
              <div class="pair" style:top="{p.y}px">
                <!-- Not stops of the tab order: Alt + → and Alt + ← do the same (9.29, 11). -->
                <button
                  class="btn ghost small icon"
                  type="button"
                  tabindex="-1"
                  data-difference={p.i}
                  aria-label={removesRight ? `Remove difference ${n} from the right` : `Copy difference ${n} to the right`}
                  title={copyTip(p.i, 'right', removesRight)}
                  onmousedown={(e) => e.preventDefault()}
                  onclick={() => void active.copyDifference('right', 'mouse', p.i)}><Icon name={removesRight ? 'trash' : 'keep'} size={16} /></button
                >
                <button
                  class="btn ghost small icon"
                  class:turned={!removesLeft}
                  type="button"
                  tabindex="-1"
                  data-difference={p.i}
                  aria-label={removesLeft ? `Remove difference ${n} from the left` : `Copy difference ${n} to the left`}
                  title={copyTip(p.i, 'left', removesLeft)}
                  onmousedown={(e) => e.preventDefault()}
                  onclick={() => void active.copyDifference('left', 'mouse', p.i)}><Icon name={removesLeft ? 'trash' : 'keep'} size={16} /></button
                >
              </div>
            {/each}
          </div>
        </div>
      </div>
    </div>
  </div>
</div>

<style>
  /* The tab bar of the comparisons, then the card (guidelines, 9.7 and 9.29). */
  .workspace {
    position: absolute;
    inset: 0;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    background: var(--side);
  }
  .tabs {
    display: flex;
    align-items: center;
    gap: 4px;
    /* 4 px under the tabs, given back by a negative margin: room for the focus ring, which the
       horizontal scrolling would clip otherwise (9.7). */
    padding: 8px 8px 4px;
    margin-bottom: -4px;
    min-width: 0;
    overflow-x: auto;
    /* A tab that takes the focus scrolls until it is whole to the left of the “+”. */
    scroll-padding-inline-end: 40px;
    scrollbar-width: none;
  }
  .tab {
    flex: 0 1 190px;
    display: flex;
    align-items: center;
    min-width: 90px;
    height: 30px;
    border-radius: var(--radius);
    color: var(--muted);
    transition:
      background var(--t-fast) var(--ease),
      color var(--t-fast) var(--ease);
  }
  .tab:hover {
    background: var(--hover-side);
    color: var(--ink);
  }
  /* The active tab is a small card, of the same material as the panels: no frame, no line. */
  .tab.current {
    background: var(--panel);
    color: var(--ink);
  }
  .open {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 4px 6px 10px;
    border: 0;
    /* The corners of the tab: the focus ring follows them. */
    border-radius: var(--radius);
    background: none;
    cursor: pointer;
    color: inherit;
    text-align: left;
  }
  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: var(--fw-regular);
  }
  .current .name {
    font-weight: var(--fw-strong);
  }
  .open .chip {
    flex: none;
    color: var(--ink);
  }
  .same {
    flex: none;
    display: grid;
    color: var(--ok);
  }
  /* The name being typed: a field of 24 px in the tab (guidelines, 9.3 and 9.29). */
  .rename {
    flex: 1;
    height: 24px;
    margin: 0 4px 0 4px;
    padding: 2px 8px;
  }
  .close,
  .add {
    flex: none;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: var(--radius-s);
    background: none;
    color: var(--muted);
    cursor: pointer;
    transition:
      background var(--t-fast) var(--ease),
      opacity var(--t-fast) var(--ease),
      transform var(--t-fast) var(--ease);
  }
  /* When pressed, a button shrinks to 97% (guidelines, sections 8 and 9.1). */
  .close:active,
  .add:active:not(:disabled) {
    transform: scale(0.97);
  }
  .close {
    width: 24px;
    height: 24px;
    margin-right: 4px;
    opacity: 0;
  }
  .tab:hover .close,
  .tab.current .close,
  .close:focus-visible {
    opacity: 1;
  }
  /* It stays visible when the tabs overflow (guidelines, section 9.7). */
  .add {
    position: sticky;
    right: 0;
    width: 28px;
    height: 28px;
    margin-left: 2px;
    background: var(--side);
    /* The 8 px of margin on its right keep the background of the bar: no tab shows past it. */
    box-shadow: 8px 0 0 var(--side);
  }
  /* The cross sits on a hovered tab or on the active one: a veil of --ink shows on both (9.7). */
  .close:hover {
    background: color-mix(in srgb, var(--ink) 12%, transparent);
    color: var(--ink);
  }
  .add:hover:not(:disabled) {
    background: var(--hover-side);
    color: var(--ink);
  }
  /* Eight comparisons: the "+" says why it cannot open another (guidelines, 9.1 and 9.29). */
  .add:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
  .views {
    position: relative;
    min-height: 0;
  }
  /* One card on --side, 8 px under the tabs and from the edges of the module (guidelines, 9.29). */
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
  /* The texts cannot be compared: a warning, as the note of a text that is not valid (9.29). */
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
  /* Two texts of the same width, the channel of the copies between them: their bars, their notes,
     their bodies share the rows. */
  .texts {
    flex: 1 1 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 58px minmax(0, 1fr);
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
    grid-column: 3;
  }
  /* The channel, on --panel with no line: the two texts on --bg are set apart by it (9.29). */
  .gap,
  .channel {
    grid-column: 2;
  }
  .gap {
    border-bottom: 1px solid var(--line-soft);
  }
  .gap.bar-row {
    grid-row: 1;
  }
  .gap.note-row {
    grid-row: 2;
  }
  .channel {
    grid-row: -2 / -1;
    position: relative;
    min-height: 0;
  }
  /* As high as the area of the texts, the sideways bar left out: a button never sits over it. */
  .lane {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    overflow: hidden;
  }
  .pair {
    position: absolute;
    left: 0;
    right: 0;
    display: flex;
    justify-content: center;
    gap: 2px;
  }
  /* Two small ghost buttons made of an icon alone, 24 × 24 px (9.1): the two chevrons toward the
     other text, or the trash. */
  .btn.icon {
    width: 24px;
    padding: 0;
  }
  .btn.turned :global(svg) {
    transform: scaleX(-1);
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
