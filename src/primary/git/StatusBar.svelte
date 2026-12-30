<script lang="ts">
  import { focusBack } from '../ui/focus';
  import { fly } from 'svelte/transition';
  import Icon from '../ui/Icon.svelte';
  import type { Repo } from './repo.svelte';
  import { motion } from '../ui/motion';
  import { announcer } from '../ui/announce.svelte';
  import { ago } from '../ui/dates';

  let { repo }: { repo: Repo } = $props();

  let showLog = $state(false);
  let logButton = $state<HTMLButtonElement>();
  let logEl = $state<HTMLElement>();

  // Escape closes the command log first, the topmost floating element, and gives the keyboard back
  // to its button when the keyboard was in it (guidelines, 9.13 and 11).
  function onLogKey(e: KeyboardEvent) {
    // The log of a tab not shown leaves Escape alone.
    // A menu or a dialog open over it uses Escape first: the next press closes the log.
    if (!showLog || e.key !== 'Escape' || !logEl?.getClientRects().length || document.querySelector('dialog[open], [role="menu"]')) return;
    e.preventDefault();
    e.stopPropagation();
    const inside = !!logEl?.contains(document.activeElement);
    showLog = false;
    if (inside) focusBack(logButton);
  }
  // Clock of the status bar: ages “2 min ago” without any other event.
  let now = $state(Date.now());

  const numFmt = new Intl.NumberFormat('en-US');
  const ms = (n: number) => `${numFmt.format(Math.round(n))} ms`;

  const result = $derived(repo.result);
  // The last command the user started that changes something: not a read, nor the automatic
  // fetch, which the log lists (guidelines, 9.13).
  const last = $derived.by(() => {
    for (let i = repo.journal.length - 1; i >= 0; i--) {
      const entry = repo.journal[i];
      if (!entry.read && !entry.unnamed) return entry;
    }
    return null;
  });
  // Its SHAs cut to the short SHA of the interface; its tooltip gives it whole.
  const label = $derived(last ? `$ ${last.command.replace(/\b[0-9a-f]{40}(?:[0-9a-f]{24})?\b/g, (sha) => sha.slice(0, 7))}` : 'Command log');
  const count = $derived(repo.commits.length - (repo.commits[0]?.wip ? 1 : 0));

  const fetchText = $derived.by(() => {
    if (!result || !repo.refs?.remoteNames.length) return '';
    if (!repo.settings.autoFetch) return 'Automatic fetch off';
    if (!repo.lastFetch) return `Automatic fetch every ${repo.settings.autoFetch} min`;
    const when = ago(repo.lastFetch.at, now);
    return repo.lastFetch.ok ? `Last fetch ${when}` : `Last fetch failed, ${when}`;
  });

  $effect(() => {
    const timer = window.setInterval(() => (now = Date.now()), 30_000);
    return () => window.clearInterval(timer);
  });

  // What git is doing, in a few words (guidelines, 9.13).
  const doing = $derived(
    repo.switching
      ? `Switching to ${repo.switching}…`
      : ({ reword: 'Rewording…', fetch: 'Fetching…', undo: 'Undoing…', redo: 'Redoing…', 'branches-delete': 'Deleting branches…' } as Record<string, string>)[repo.busy] ?? 'Working…',
  );

  // What git starts doing, said once: "Switching to main…"; not an automatic fetch, which the
  // user did not ask for (11).
  $effect(() => {
    if (repo.busy && !repo.autoFetching) announcer.say(doing);
  });
</script>

<svelte:window onkeydowncapture={onLogKey} />

<footer class="status">
  <span class="branch mono" title={repo.branch ?? undefined}>{#if repo.branch}<Icon name="branch" size={14} /><span class="name">{repo.branch}</span>{/if}</span>
  <button
    bind:this={logButton}
    class="log-btn"
    class:mono={!!last}
    class:short={label.length <= 16}
    type="button"
    title={last ? `$ ${last.command}` : undefined}
    aria-label={last ? `Command log: ${label}` : undefined}
    aria-expanded={showLog}
    onclick={() => (showLog = !showLog)}
    disabled={!repo.journal.length}
  >
    {label}
  </button>
  <!-- Not a live region: the clock of the last fetch changes on its own, and would be read each
       minute. What git does is said once (11). -->
  <div class="stats">
    {#if repo.busy}
      <span class="busy" title={doing}><span class="spinner" aria-hidden="true"></span><span class="doing">{doing}</span></span>
    {/if}
    {#if fetchText}
      {@const failed = repo.lastFetch?.ok === false}
      <span class="fetch" class:bad={failed} title={failed ? `${fetchText}. Fetch to see why.` : fetchText}>{fetchText}</span>
    {/if}
    {#if repo.loading}
      <span>Loading…</span>
    {:else if result}
      <span><b>{numFmt.format(count)}</b> commit{count === 1 ? '' : 's'}{result.truncated ? ' (truncated)' : ''}</span>
    {/if}
  </div>

  {#if showLog}
    <!-- A stop of the tab order after its button, so that the keyboard scrolls it (9.13). -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="log" data-command-log role="region" aria-label="Command log" tabindex="0" bind:this={logEl} transition:fly={{ y: 10, duration: motion.med }}>
      <!-- The timings first: who looks for them opens the log (9.13). -->
      {#if result && !repo.loading}
        <span class="label">Timings</span>
        <span class="timing" title="Time of git log, then of the lane layout, then total time until the graph is shown">
          Graph: git {ms(result.timings.gitMs)} · lanes {ms(result.timings.layoutMs)} · shown in <b>{ms(repo.perf.paint)}</b>
        </span>
        {#if repo.detail.perf}
          <span class="timing" title="Time of git to list the files of the selected commit, then total time until they are shown">
            Files: git {ms(repo.detail.perf.git)} · shown in <b>{ms(repo.detail.perf.shown)}</b>
          </span>
        {/if}
        {#if repo.frames}
          <span class="timing" title="Average time between two frames during the last scroll, and worst frame (99th percentile). 16.7 ms = 60 frames per second.">
            Scrolling: <b>{repo.frames.avg.toFixed(1)} ms</b> a frame, worst {repo.frames.worst.toFixed(0)} ms
          </span>
        {/if}
      {/if}
      <span class="label">Command log · most recent first</span>
      {#each [...repo.journal].reverse() as entry, i (i)}
        <div class="entry mono" class:failed={!entry.ok}>
          <span>{ms(entry.ms)}</span><span>$ {entry.command}</span>
        </div>
      {/each}
    </div>
  {/if}
</footer>

<style>
  .status {
    flex: none;
    height: 26px;
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 10px;
    color: var(--muted);
    font-size: var(--fs-small);
    min-width: 0;
  }
  /* When room runs short (guidelines, 9.13), the branch keeps its place, 200 px at most, cut beyond
     with an ellipsis and whole in its tooltip. */
  .branch {
    flex: none;
    max-width: 200px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--ink);
    white-space: nowrap;
  }
  .branch .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Then the command gives its place up first, cut with an ellipsis down to 120 px, whole in its
     tooltip: its shrink factor is far above that of the right side. A shorter one stays whole. */
  .log-btn {
    flex: 0 1000 auto;
    min-width: 120px;
    text-align: left;
    border: 0;
    background: none;
    color: var(--muted);
    cursor: pointer;
    min-height: 24px;
    padding: 2px 6px;
    border-radius: var(--radius-s);
    font-size: var(--fs-small);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    transition: background var(--t-fast) var(--ease);
  }
  .log-btn.short {
    flex: none;
    min-width: 0;
  }
  .log-btn:hover:not(:disabled) {
    background: var(--hover-side);
    color: var(--ink);
  }
  .log-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
  /* Then the parts of the right side, from its right end, each hidden whole rather than cut: one
     that does not fit goes down to a second line, which the bar does not show. */
  .stats {
    margin-left: auto;
    align-self: flex-start;
    height: 26px;
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    align-content: flex-start;
    column-gap: 12px;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    overflow: hidden;
    min-width: 0;
  }
  /* Each part one line of the bar's height. Not a flex box: it would drop the space between a
     figure in bold and its word ("153 commits"). */
  .stats > span {
    flex: none;
    line-height: 26px;
  }
  /* During the operation, this message is what matters: it never gives its place up. */
  .busy {
    height: 26px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  /* A long branch name must not push the rest of the bar away. */
  .doing {
    max-width: 300px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .stats b {
    color: var(--ink);
    font-weight: var(--fw-strong);
  }
  .stats .bad {
    color: var(--bad);
  }
  /* The log scrolls: its ring is drawn inside its edge. */
  .log:focus-visible {
    outline-offset: -2px;
  }
  .log {
    position: absolute;
    left: 10px;
    bottom: 30px;
    width: min(780px, calc(100vw - 80px));
    max-height: 300px;
    overflow: auto;
    background: var(--raised);
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    padding: 10px 12px;
    display: grid;
    gap: 4px;
    z-index: 20;
    box-shadow: var(--shadow-pop);
  }
  /* Each timing one line, its totals as in the bar they left. */
  .timing {
    font-size: var(--fs-small);
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .timing b {
    color: var(--ink);
    font-weight: var(--fw-strong);
  }
  .timing + .label {
    margin-top: 8px;
  }
  .entry {
    display: grid;
    grid-template-columns: 64px minmax(0, 1fr);
    gap: 10px;
    font-size: var(--fs-small);
    color: var(--ink);
  }
  .entry span:first-child {
    color: var(--muted);
    text-align: right;
  }
  .entry span:last-child {
    overflow-wrap: anywhere;
  }
  .entry.failed span:last-child {
    color: var(--bad);
  }
</style>
