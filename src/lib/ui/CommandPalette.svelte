<script lang="ts">
  import { veil } from './veil';
  import Icon from './Icon.svelte';
  import { fold } from './match';
  import { palette, score, type Command } from './palette.svelte';

  const MAX_RESULTS = 80;

  let element = $state<HTMLDialogElement>();
  let list = $state<HTMLDivElement>();
  let query = $state('');
  let active = $state(0);

  const commands = $derived(palette.commands);

  // Results in display order: by group, then from the most relevant to the least.
  const results = $derived.by(() => {
    if (!commands) return [];
    const words = fold(query).split(/\s+/).filter(Boolean);
    const order = new Map<string, number>();
    for (const command of commands) if (!order.has(command.group)) order.set(command.group, order.size);
    return commands
      .map((command, index) => ({ command, index, points: words.length ? score(command, words) : 1 }))
      .filter((entry) => entry.points > 0)
      .sort((a, b) => order.get(a.command.group)! - order.get(b.command.group)! || b.points - a.points || a.index - b.index)
      .slice(0, MAX_RESULTS)
      .map((entry) => entry.command);
  });

  $effect(() => {
    if (!element) return;
    if (commands && !element.open) {
      query = '';
      active = 0;
      element.showModal();
    } else if (!commands && element.open) {
      element.close();
    }
  });

  // A new search starts again from the first usable result.
  $effect(() => {
    void query;
    active = Math.max(0, results.findIndex((c) => !c.disabled));
  });

  function move(step: number) {
    if (!results.length) return;
    let next = active;
    for (let tries = 0; tries < results.length; tries++) {
      next = (next + step + results.length) % results.length;
      if (!results[next].disabled) break;
    }
    active = next;
    queueMicrotask(() => list?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' }));
  }

  function run(command: Command | undefined) {
    if (!command || command.disabled) return;
    palette.hide();
    command.run();
  }

  /** The first or the last command that can be run. */
  function end(last: boolean) {
    const order = results.map((_, i) => i);
    const found = (last ? order.reverse() : order).find((i) => !results[i].disabled);
    if (found === undefined) return;
    active = found;
    // To the very end of the list, the title of the first group and the last row in view.
    queueMicrotask(() => list?.scrollTo({ top: last ? list.scrollHeight : 0 }));
  }

  function onKey(event: KeyboardEvent) {
    // The palette is one stop: Tab does not leave the field for what cannot be seen (9.12).
    if (event.key === 'Tab') {
      event.preventDefault();
      return;
    }
    // Home and End go to the ends of the list while the field is empty; once something is typed,
    // they move in the text (9.6, 9.12).
    if ((event.key === 'Home' || event.key === 'End') && !query && !event.shiftKey) {
      event.preventDefault();
      end(event.key === 'End');
      return;
    }
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      move(1);
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      move(-1);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      run(results[active]);
    }
  }
</script>

<dialog
  bind:this={element}
  aria-label="Command palette"
  oncancel={(e) => {
    e.preventDefault();
    palette.hide();
  }}
  use:veil={() => palette.hide()}
>
  {#if commands}
    <div class="box">
      <label class="search">
        <Icon name="search" size={16} />
        <!-- svelte-ignore a11y_autofocus -->
        <input
          type="text"
          placeholder="Search actions, branches, repositories…"
          spellcheck="false"
          autocomplete="off"
          autofocus
          role="combobox"
          aria-expanded="true"
          aria-controls="palette-results"
          aria-activedescendant={results[active] ? `palette-${active}` : undefined}
          bind:value={query}
          onkeydown={onKey}
        />
        <kbd>Escape</kbd>
      </label>

      <div class="results" id="palette-results" role="listbox" bind:this={list}>
        {#each results as command, i (command.id)}
          {#if i === 0 || results[i - 1].group !== command.group}
            <div class="group">{command.group}</div>
          {/if}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div
            class="item"
            class:disabled={command.disabled}
            id="palette-{i}"
            role="option"
            tabindex="-1"
            aria-selected={i === active}
            aria-disabled={command.disabled}
            onmousemove={() => {
              if (!command.disabled) active = i;
            }}
            onclick={() => run(command)}
          >
            <span class="glyph">{#if command.icon}<Icon name={command.icon} size={16} />{/if}</span>
            <span class="title">{command.title}</span>
            <!-- A git command is in the code font (3.1); the hint is cut, and whole in its tooltip (3.4). -->
            {#if command.hint}<span class="hint" class:mono={command.hint.startsWith('git ')} title={command.detail ?? command.hint}>{command.hint}</span>{/if}
            {#if command.shortcut}<span class="keys">{#each command.shortcut.split(' + ') as part, n (n)}<kbd>{part}</kbd>{/each}</span>{/if}
          </div>
        {:else}
          <p class="none">No results for “{query}”</p>
        {/each}
      </div>

      <footer>
        <span><kbd>↑</kbd><kbd>↓</kbd> choose</span>
        <span><kbd>Enter</kbd> run</span>
        <span class="count">{results.length} result{results.length === 1 ? '' : 's'}</span>
      </footer>
    </div>
  {/if}
</dialog>

<style>
  dialog {
    width: min(640px, calc(100vw - 48px));
    margin-top: 11vh;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    background: var(--raised);
    color: var(--ink);
    box-shadow: var(--shadow-pop);
    overflow: hidden;
  }
  dialog[open] {
    animation: drop var(--t-med) var(--ease);
  }
  @keyframes drop {
    from {
      opacity: 0;
      transform: translateY(-10px) scale(0.98);
    }
  }
  dialog::backdrop {
    background: var(--scrim);
    backdrop-filter: blur(2px);
    animation: fade-in var(--t-med) var(--ease);
  }
  .box {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    max-height: min(520px, 70vh);
  }
  .search {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--line);
    color: var(--muted);
  }
  /* The field has the keyboard as long as the palette is open: a line in the accent under it
     takes the place of its outline (11). */
  .search:focus-within {
    box-shadow: inset 0 -2px 0 var(--accent);
  }
  .search input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: none;
    outline: none;
    font-size: var(--fs-title);
    color: var(--ink);
  }
  .results {
    overflow-y: auto;
    padding: 6px;
    min-height: 0;
  }
  .group {
    padding: 8px 8px 4px;
    font-size: var(--fs-label);
    font-weight: var(--fw-strong);
    color: var(--muted);
  }
  .item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    border-radius: var(--radius);
    cursor: pointer;
  }
  /* The results are rows (section 9.6): the active row is selected, in --sel. */
  .item[aria-selected='true'] {
    background: var(--sel);
  }
  /* A command that cannot run is dimmed, but not the reason on its row, which must read (9.12). */
  .item.disabled {
    cursor: not-allowed;
  }
  .item.disabled > :not(.hint) {
    opacity: 0.45;
  }
  .glyph {
    flex: none;
    display: grid;
    place-items: center;
    width: 18px;
    color: var(--muted);
  }
  .title {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .hint {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: right;
    color: var(--muted);
    font-size: var(--fs-small);
  }
  .hint.mono {
    font-family: var(--f-mono);
  }
  .keys {
    flex: none;
    display: inline-flex;
    gap: 2px;
    margin-left: auto;
  }
  .hint + .keys {
    margin-left: 8px;
  }
  .none {
    margin: 0;
    padding: 24px 12px;
    color: var(--muted);
    text-align: center;
  }
  footer {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 6px 16px;
    border-top: 1px solid var(--line);
    background: var(--panel);
    color: var(--muted);
    font-size: var(--fs-small);
  }
  footer span {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .count {
    margin-left: auto;
    font-variant-numeric: tabular-nums;
  }
</style>
