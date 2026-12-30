<script lang="ts">
  import { tick } from 'svelte';
  import { untrack } from 'svelte';
  import { focusBack, focusLost, focusSoon, usable } from '../ui/focus';
  import { showFiles } from './showFiles';
  import { slide } from 'svelte/transition';
  import Icon from '../ui/Icon.svelte';
  import { OPERATION, type Repo } from './repo.svelte';
  import { motion } from '../ui/motion';
  import { abortOperation, skipCommit } from './actions';
  import { announcer } from '../ui/announce.svelte';

  /** `window`: the banner of the window of the conflict editor, whose list is beside the editor
   *  (guidelines, 9.26, "Its own window"). */
  let { repo, place = 'main' }: { repo: Repo; place?: 'main' | 'window' } = $props();

  const operation = $derived(repo.status?.operation ?? null);
  const conflicts = $derived(repo.conflicts.length);

  // The operation that stopped is said as the banner shows, once (11).
  let said: string | null = null;
  $effect(() => {
    const now = operation;
    if (now && now !== said) announcer.say(`${OPERATION[now]} in progress`);
    said = now;
  });

  /** The operation ended, and the banner with the button pressed: the keyboard goes to the graph,
   *  where the result shows (guidelines, 11). */
  async function ended(done: Promise<unknown>) {
    await done;
    await tick();
    if (focusLost()) focusBack(usable('[role="listbox"][aria-label="Commit history"]'));
  }

  // The banner goes when the repository is read again after the operation, later than the button
  // pressed: if the keyboard was in it, it goes to the graph then (11).
  let holding = false;
  $effect(() => {
    if (operation) return;
    untrack(() => {
      if (!holding) return;
      holding = false;
      void tick().then(() => focusLost() && focusSoon(usable('[role="listbox"][aria-label="Commit history"]')));
    });
  });
</script>

{#if operation}
  <div
    class="banner"
    onfocusin={() => (holding = true)}
    onfocusout={(e) => {
      if (e.relatedTarget && !(e.currentTarget as HTMLElement).contains(e.relatedTarget as Node)) holding = false;
    }}
    transition:slide={{ duration: motion.med }}>
    <span class="glyph"><Icon name="warning" size={18} /></span>
    <div class="text">
      <b>{OPERATION[operation]} in progress</b>
      <!-- “Show files” follows the sentence it acts on: a ghost button (guidelines, 9.1). -->
      <span class="line">
        <span>
          {#if conflicts === 1 && place === 'window'}
            1 file in conflict: resolve it, then continue.
          {:else if conflicts && place === 'window'}
            {conflicts.toLocaleString('en-US')} files in conflict: pick one in the list, then continue.
          {:else if conflicts}
            {conflicts.toLocaleString('en-US')} file{conflicts === 1 ? '' : 's'} in conflict: resolve {conflicts === 1 ? 'it' : 'them'} in the changes panel, then continue.
          {:else}
            All conflicts are resolved: you can continue.
          {/if}
        </span>
        {#if place === 'main'}
          <button class="btn ghost small" type="button" onclick={() => void showFiles(repo)}>Show files</button>
        {/if}
      </span>
    </div>
    <!-- The main button first, the way out last, as on the line of a panel (guidelines, 9.1). -->
    <button
      class="btn primary"
      type="button"
      disabled={repo.locked || conflicts > 0}
      title={conflicts > 0 ? 'Resolve the conflicts first' : undefined}
      onclick={() => void ended(repo.operate('continue'))}>
      <Icon name="play" size={14} /> Continue
    </button>
    {#if operation !== 'merge'}
      <button class="btn" type="button" disabled={repo.locked} onclick={() => void ended(skipCommit(repo))} title="Leave out the current commit and move on to the next one">
        <Icon name="skip" size={14} /> Skip
      </button>
    {/if}
    <!-- Aborting loses the conflicts already resolved: a dialog confirms it (guidelines, 9.1, “Hierarchy”). -->
    <button class="btn ghost bad" type="button" disabled={repo.locked} onclick={() => void ended(abortOperation(repo))} title="Go back to the state before the operation">
      <Icon name="stop" size={14} /> Abort…
    </button>
  </div>
{/if}

<style>
  .banner {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0 8px 8px;
    padding: 8px 12px;
    border-radius: var(--radius);
    background: var(--warn-soft);
    min-width: 0;
  }
  .glyph {
    display: grid;
    color: var(--warn);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    line-height: 1.3;
  }
  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    column-gap: 4px;
    min-width: 0;
  }
  .line > span {
    color: var(--muted);
    font-size: var(--fs-label);
  }
</style>
