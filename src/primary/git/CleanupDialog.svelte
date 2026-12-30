<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../ui/Icon.svelte';
  import { announcer } from '../ui/announce.svelte';
  import { closeDialog } from '../ui/focus';
  import { veil } from '../ui/veil';
  import type { Repo } from './repo.svelte';
  import { UNDO_UNTIL, heldText, landedText, lostText } from './cleanup';
  import type { Audit, Audited } from '../../domain/git/model/types';
  // Deleting in one go the local branches whose work has landed in main (guidelines, 9.30).

  let { repo }: { repo: Repo } = $props();
  // Each tab has its dialog, even closed: the ids belong to each.
  const uid = $props.id();

  let element = $state<HTMLDialogElement>();
  let audit = $state.raw<Audit | null>(null);
  /** Why the branches could not be read, said in place of the list. */
  let failure = $state('');
  let checked = $state<Record<string, boolean>>({});
  /** Enter was pressed on a checkbox with none checked: the reason turns into a warning (9.1). */
  let tried = $state(false);
  /** Counts the openings: a reading that comes back after the dialog closed, or opened again, is dropped. */
  let reading = 0;

  /** Main, as the texts name it. */
  const main = $derived(audit?.base ?? audit?.remoteBase ?? 'main');
  const compared = $derived(audit ? [audit.base, audit.remoteBase].filter(Boolean).join(' and ') : '');
  const merged = $derived(audit?.branches.filter((b) => b.merged || b.content) ?? []);
  const unmerged = $derived(audit?.branches.filter((b) => !b.merged && !b.content) ?? []);
  /** git cannot delete a branch checked out in another worktree. */
  const usable = (b: Audited) => !b.worktree;
  const chosen = $derived(audit?.branches.filter((b) => usable(b) && checked[b.name]) ?? []);
  const lossy = $derived(chosen.filter((b) => !b.merged && !b.content && b.lost > 0));
  const mergedUsable = $derived(merged.filter(usable));
  const inMerged = $derived(mergedUsable.filter((b) => checked[b.name]).length);
  const empty = $derived(!!audit && audit.branches.length === 0);
  const unlisted = $derived(
    audit?.base && repo.branch !== audit.base
      ? `Not listed: ${audit.base}, the current branch, and the branches neither merged nor gone.`
      : 'Not listed: the current branch, and the branches neither merged nor gone.',
  );

  const plural = (n: number, word: string, many = `${word}s`) => `${n} ${n === 1 ? word : many}`;
  const WHY = 'Check at least one branch.';
  /** Why "Delete" is disabled, said beside it and in its tooltip (9.1). */
  const why = $derived(failure || empty ? '' : repo.busy ? 'git is working' : audit && !chosen.length ? WHY : '');

  const warning = $derived.by(() => {
    if (!lossy.length) return '';
    if (lossy.length === 1) {
      const [b] = lossy;
      const them = b.lost === 1 ? 'it' : 'them';
      return `${b.name} has ${plural(b.lost, 'commit')} found nowhere else. Deleting it loses ${them}; Undo brings ${them} back, ${UNDO_UNTIL}`;
    }
    const names = lossy.map((b) => b.name).join(', ');
    return `${lossy.length} branches have commits found nowhere else: ${names}. Deleting them loses those commits; Undo brings them back, ${UNDO_UNTIL}`;
  });

  // What the dialog says, in the order it shows it, for a screen reader that lands on "Cancel" (9.10).
  const described = $derived(
    ['intro', compared && 'compared', (failure || empty) && 'state', warning && 'warning']
      .filter(Boolean)
      .map((part) => `${uid}-${part}`)
      .join(' '),
  );

  /** Why the branch can go, under its name. */
  function reason(b: Audited): string {
    if (!b.merged && !b.content) return heldText(main);
    if (b.fresh) return 'No commits of its own yet: it may have just been created.';
    const first = landedText(b, main);
    if (b.remoteBranch) return `${first} Its remote branch ${b.remoteBranch} stays.`;
    if (!b.upstream && !b.gone) return `${first} Never pushed.`;
    return first;
  }

  $effect(() => {
    if (!element) return;
    if (repo.cleaning && !element.open) {
      void start();
      element.showModal();
    } else if (!repo.cleaning && element.open) {
      closeDialog(element);
    }
  });

  async function start() {
    const id = ++reading;
    audit = null;
    failure = '';
    checked = {};
    tried = false;
    try {
      const read = await repo.auditBranches();
      if (id !== reading || !repo.cleaning) return;
      // The merged branches checked, but one just created; the others are checked one by one.
      checked = Object.fromEntries(read.branches.map((b) => [b.name, (b.merged || b.content) && !b.fresh && usable(b)]));
      audit = read;
      // The keyboard waits on "Cancel": the list that came is said (11).
      const ready = read.branches.filter((b) => checked[b.name]).length;
      announcer.say(read.branches.length ? `${plural(read.branches.length, 'branch', 'branches')} listed, ${ready} checked.` : 'No branch to clean up.');
    } catch (e) {
      if (id !== reading) return;
      failure = e instanceof Error ? e.message : String(e);
    }
    // "Cancel" had the focus; with nothing to clean up, "Close" takes its place, and the focus.
    await tick();
    if (element?.open && !element.contains(document.activeElement)) element.querySelector<HTMLElement>('footer .btn')?.focus();
  }

  const close = () => (repo.cleaning = false);

  function checkMerged(value: boolean) {
    for (const b of mergedUsable) checked[b.name] = value;
  }

  $effect(() => {
    if (chosen.length) tried = false;
  });

  function onKey(e: KeyboardEvent) {
    if (e.key !== 'Enter') return;
    // An Enter held from the menu item or the palette that opened the dialog never answers it (9.10).
    if (e.repeat) {
      e.preventDefault();
      return;
    }
    // Enter on a checkbox deletes nothing: only the button does (9.30). With none checked, it says why.
    if (e.target instanceof HTMLInputElement && e.target.type === 'checkbox') {
      e.preventDefault();
      if (audit && !empty && !chosen.length) tried = true;
    }
  }

  async function remove(e: SubmitEvent) {
    e.preventDefault();
    if (!chosen.length || repo.busy) return;
    const branches = chosen.map(({ name, sha, upstream }) => ({ name, sha, upstream }));
    close();
    await repo.deleteBranches(branches);
  }
</script>

{#snippet row(b: Audited)}
  <li>
    <label class="row">
      <input type="checkbox" bind:checked={checked[b.name]} disabled={!usable(b)} />
      <span class="text">
        <span class="name">
          <b>{b.name}</b>
          {#if b.gone}<span class="chip gone" title="The tracked remote branch no longer exists">gone</span>{/if}
        </span>
        {#if b.worktree}
          <small>Checked out in {b.worktree}: git cannot delete it there.</small>
        {:else if !b.merged && !b.content && b.lost > 0}
          <small class="lost"><Icon name="warning" size={14} /><span>{lostText(b)}</span></small>
        {:else}
          <small>{reason(b)}</small>
        {/if}
      </span>
    </label>
  </li>
{/snippet}

<dialog
  bind:this={element}
  aria-labelledby="{uid}-title"
  aria-describedby={described}
  oncancel={(e) => {
    e.preventDefault();
    close();
  }}
  use:veil={close}
  onkeydown={onKey}
>
  <form class="box" onsubmit={remove}>
    <header>
      <h2 id="{uid}-title">Clean up branches</h2>
      <div class="intro">
        <p id="{uid}-intro">Only local branches are deleted. Nothing changes on the remote.</p>
        {#if compared}<p id="{uid}-compared">Compared with {compared}.</p>{/if}
      </div>
    </header>

    <div class="list">
      {#if failure}
        <p class="bad" id="{uid}-state" role="alert"><Icon name="warning" size={14} /><span>{failure}</span></p>
      {:else if !audit}
        <p class="reading" role="status"><span class="spinner" aria-hidden="true"></span><span>Looking at the branches…</span></p>
      {:else if empty}
        <p class="none" id="{uid}-state">No branch to clean up: every branch is the current one or still in progress.</p>
      {:else}
        {#if merged.length}
          <label class="group">
            <input
              type="checkbox"
              checked={mergedUsable.length > 0 && inMerged === mergedUsable.length}
              indeterminate={inMerged > 0 && inMerged < mergedUsable.length}
              disabled={!mergedUsable.length}
              onchange={(e) => checkMerged(e.currentTarget.checked)}
            />
            <span>Merged into {main}</span>
          </label>
          <ul aria-label="Merged into {main}">
            {#each merged as b (b.name)}{@render row(b)}{/each}
          </ul>
        {/if}
        {#if unmerged.length}
          <h3 class="group">Not merged</h3>
          <ul aria-label="Not merged">
            {#each unmerged as b (b.name)}{@render row(b)}{/each}
          </ul>
        {/if}
        <p class="none">{unlisted}</p>
      {/if}
    </div>

    {#if warning}
      <div class="warning" role="alert">
        <Icon name="warning" />
        <p id="{uid}-warning">{warning}</p>
      </div>
    {/if}

    <footer>
      <div class="result">
        {#if tried && why === WHY}
          <p class="tried" role="alert"><Icon name="warning" size={14} /><span>{WHY}</span></p>
        {:else if why}
          <p class="why">{why}</p>
        {/if}
      </div>
      {#if failure || empty}
        <button class="btn" type="button" onclick={close}>Close</button>
      {:else}
        <!-- A destructive action: the focus lands on "Cancel", so that Enter deletes nothing (9.10). -->
        <!-- svelte-ignore a11y_autofocus -->
        <button class="btn" type="button" autofocus onclick={close}>Cancel</button>
        <button
          class="btn danger"
          type="submit"
          disabled={!chosen.length || repo.busy !== ''}
          title={why || undefined}
        >
          {chosen.length ? `Delete ${plural(chosen.length, 'branch', 'branches')}` : 'Delete branches'}
        </button>
      {/if}
    </footer>
  </form>
</dialog>

<style>
  dialog {
    width: min(560px, calc(100vw - 48px));
    padding: 0;
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    background: var(--raised);
    color: var(--ink);
    box-shadow: var(--shadow-pop);
  }
  dialog[open] {
    display: flex;
    animation: pop-in var(--t-med) var(--ease);
  }
  dialog::backdrop {
    background: var(--scrim);
    backdrop-filter: blur(2px);
    animation: fade-in var(--t-med) var(--ease);
  }
  .box {
    display: flex;
    flex-direction: column;
    width: 100%;
    min-height: 0;
    margin: 0;
  }
  header {
    padding: 16px 20px 8px;
    display: grid;
    gap: 6px;
  }
  /* Each thing it says is a line of its own, 4 px from the next (9.10). */
  .intro {
    display: grid;
    gap: 4px;
  }
  h2 {
    margin: 0;
    font-size: var(--fs-title);
    font-weight: var(--fw-strong);
  }
  header p {
    margin: 0;
    color: var(--muted);
  }
  /* Plain rows, separated by a --line rule (guidelines, 9.6, a list inside a dialog). */
  .list {
    flex: 1 1 auto;
    overflow-y: auto;
    min-height: 0;
    padding: 4px 20px 0;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li + li {
    border-top: 1px solid var(--line);
  }
  /* The header of a group, as in the export of hosts: its name in --muted, 12 px, weight 650. */
  .group {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    padding: 12px 0 6px;
    border-bottom: 1px solid var(--line);
    color: var(--muted);
    font-size: var(--fs-label);
    font-weight: var(--fw-strong);
  }
  .row {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    padding: 8px 0;
  }
  .row input {
    margin-top: 2px;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .name b {
    font-weight: var(--fw-strong);
    overflow-wrap: anywhere;
  }
  /* The "gone" chip of the branch list (9.6). */
  .chip {
    flex: none;
    background: var(--panel);
    border: 1px solid var(--line);
    font-weight: var(--fw-regular);
  }
  .gone {
    color: var(--warn);
  }
  small {
    color: var(--muted);
    font-size: var(--fs-small);
    overflow-wrap: anywhere;
  }
  small.lost {
    display: flex;
    align-items: flex-start;
    gap: 4px;
    color: var(--warn);
  }
  small.lost :global(svg) {
    flex: none;
  }
  .none,
  .reading,
  .bad {
    margin: 0;
    padding: 12px 0 4px;
    color: var(--muted);
  }
  .reading,
  .bad {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .bad {
    align-items: flex-start;
    color: var(--bad);
  }
  .bad :global(svg) {
    flex: none;
  }
  /* The warning box of the dialogs (9.10). */
  .warning {
    display: flex;
    gap: 8px;
    margin: 12px 20px 0;
    padding: 8px 10px;
    border-radius: var(--radius);
    background: var(--warn-soft);
    color: var(--warn);
  }
  .warning :global(svg) {
    flex: none;
  }
  .warning p {
    margin: 0;
    color: var(--ink);
    overflow-wrap: anywhere;
  }
  footer {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 16px 20px;
  }
  footer .btn {
    flex: none;
  }
  .result {
    flex: 1;
    min-width: 0;
    padding-top: 8px;
    font-size: var(--fs-small);
    line-height: 1.35;
  }
  .result p {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    margin: 0;
  }
  .result .why {
    color: var(--muted);
  }
  .result .tried {
    color: var(--warn);
  }
  .result :global(svg) {
    flex: none;
  }
</style>
