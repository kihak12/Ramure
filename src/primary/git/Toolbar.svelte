<script lang="ts">
  import { tick } from 'svelte';
  import Icon, { type IconName } from '../ui/Icon.svelte';
  import { focusBack } from '../ui/focus';
  import { keys } from '../app/keys.svelte';
  import { display } from '../ui/combo';
  import { menu, type MenuItem } from '../ui/menu.svelte';
  import { UNBORN, createBranch, openRepoFolder, push, stashChanges } from './actions';
  import { layout, toggleSide } from './layout.svelte';
  import type { Repo } from './repo.svelte';

  let { repo, onpick }: { repo: Repo; onpick: () => void } = $props();

  const status = $derived(repo.status);
  const ready = $derived(!!repo.result && !repo.locked);
  const stashes = $derived(repo.refs?.stashes.length ?? 0);
  // Terminal of the repository (guidelines, section 9.20): the action is pressed while it is shown;
  // hidden, its badge counts the shells still running.
  const terminals = $derived(repo.terminals);
  const terminalCombo = $derived(keys.binding('toggle-terminal'));
  const terminalBadge = $derived(!terminals.shown && terminals.running ? String(terminals.running) : undefined);

  // “View” menu: one item per card of the view, from left to right (guidelines, sections 9.2 and
  // 9.17). The center always keeps the graph or the terminal: the item of the one alone there is disabled.
  let viewsEl = $state<HTMLButtonElement>();
  function views(): MenuItem[] {
    const graphAlone = !terminals.shown;
    return [
      { label: 'Branch list', icon: 'panel-left', checked: !layout.sidebarHidden, keys: keys.binding('toggle-sidebar'), run: () => toggleSide('sidebar') },
      {
        label: 'Commit graph',
        icon: 'commit',
        checked: !terminals.alone,
        keys: keys.binding('toggle-graph'),
        disabled: graphAlone,
        hint: graphAlone ? 'The graph stays shown while the terminal is hidden.' : undefined,
        run: () => terminals.toggleGraph(),
      },
      {
        label: 'Terminal',
        icon: 'terminal',
        checked: terminals.shown,
        keys: terminalCombo,
        disabled: terminals.alone,
        hint: terminals.alone ? 'The terminal stays shown while the graph is hidden.' : undefined,
        run: () => terminals.toggle(repo.path),
      },
      { label: 'Detail panel', icon: 'panel-right', checked: !layout.detailHidden, keys: keys.binding('toggle-detail'), run: () => toggleSide('detail') },
    ];
  }

  // Undo and redo (guidelines, 9.28): the tooltip names the action and the shortcut.
  const lastDone = $derived(repo.steps.done.at(-1));
  const lastUndone = $derived(repo.steps.undone.at(-1));
  const undoCombo = $derived(keys.binding('undo'));
  const redoCombo = $derived(keys.binding('redo'));
  // Disabled, the tooltip says why (9.1): nothing to take back, or the conflict editor open.
  const EDITING = 'Not while the conflict editor is open.';
  const undoTitle = $derived(!lastDone ? 'Nothing to undo' : repo.editor.file ? EDITING : `Undo ${lastDone.label}${undoCombo ? ` (${display(undoCombo)})` : ''}`);
  const redoTitle = $derived(!lastUndone ? 'Nothing to redo' : repo.editor.file ? EDITING : `Redo ${lastUndone.label}${redoCombo ? ` (${display(redoCombo)})` : ''}`);
  let travelEl = $state<HTMLElement>();
  /** After the last undo, from the keyboard, "Undo" stays disabled: the keyboard goes to "Redo",
   *  and the other way round (guidelines, 9.28 and 11). */
  async function travel(redo: boolean) {
    const [undoButton, redoButton] = travelEl ? [...travelEl.querySelectorAll<HTMLButtonElement>('button')] : [];
    const own = redo ? redoButton : undoButton;
    const other = redo ? undoButton : redoButton;
    const had = !!own && (document.activeElement === own || document.activeElement === document.body);
    await (redo ? repo.redo() : repo.undo());
    await tick();
    if (had && own?.disabled && other && !other.disabled && (document.activeElement === document.body || document.activeElement === own)) focusBack(other);
  }

  function popStash() {
    void repo.refOp({ op: 'stash-pop', index: 0 }, 'Stash popped', 'Could not pop stash');
  }

  const plural = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString('en-US')} ${n === 1 ? one : many}`;
</script>

<!-- `said`: what the badge counts, in words, for screen readers: "Pull, 2 commits to pull" (11). -->
{#snippet tool(
  icon: IconName,
  label: string,
  title: string,
  disabled: boolean,
  run: () => void,
  badge?: string,
  spin?: boolean,
  pressed?: boolean,
  said?: string,
)}
  <button class="tool" type="button" {title} {disabled} aria-pressed={pressed} onclick={run}>
    <span class="glyph" class:spin>
      <Icon name={icon} size={18} />
      {#if badge}<span class="badge" aria-hidden={said ? 'true' : undefined}>{badge}</span>{/if}
    </span>
    <span class="text">{label}{#if badge && said}<span class="spoken">, {said}</span>{/if}</span>
  </button>
{/snippet}

<header class="toolbar">
  <button
    class="crumb"
    type="button"
    onclick={onpick}
    disabled={repo.locked}
    title={repo.result ? `${repo.result.name} — open another repository…` : 'Open a repository…'}
  >
    <span class="small">Repository</span>
    <b>{repo.result?.name ?? 'No repository'}</b>
  </button>
  <span class="sep"><Icon name="chevron" size={14} /></span>
  <div class="crumb static" title={repo.result ? (repo.branch ?? 'Detached HEAD') : undefined}>
    <span class="small">Branch</span>
    <b class="mono">{repo.result ? (repo.branch ?? 'detached HEAD') : '—'}</b>
  </div>

  <div class="tools" role="group" aria-label="Sync">
    {@render tool('fetch', 'Fetch', 'git fetch --all --prune', !ready, () => void repo.sync('fetch'), undefined, repo.busy === 'fetch')}
    {@render tool(
      'pull',
      'Pull',
      status?.upstream ? `git pull from ${status.upstream}` : 'This branch is not linked to a remote branch',
      !ready || !status?.upstream,
      () => void repo.sync('pull'),
      status?.behind ? String(status.behind) : undefined,
      false,
      undefined,
      status?.behind ? `${plural(status.behind, 'commit')} to pull` : undefined,
    )}
    {@render tool(
      'push',
      status && status.branch && !status.upstream ? 'Publish' : 'Push',
      repo.unborn ? UNBORN.push : status?.upstream ? `git push to ${status.upstream}` : 'Publish the branch and link it to its counterpart on the remote',
      !ready || !status?.branch || repo.unborn,
      () => void push(repo),
      status?.ahead ? String(status.ahead) : undefined,
      false,
      undefined,
      status?.ahead ? `${plural(status.ahead, 'commit')} to push` : undefined,
    )}
  </div>
  <div class="tools" role="group" aria-label="Branches and stashes">
    {@render tool('branch', 'Branch', repo.unborn ? UNBORN.branch : 'Create a branch from the current commit', !ready || !repo.head, () => {
      if (repo.head) void createBranch(repo, repo.head.sha, repo.branch ?? 'HEAD');
    })}
    {@render tool('stash', 'Stash', repo.unborn ? UNBORN.stash : 'Set the working changes aside', !ready || repo.wipCount === 0 || repo.unborn, () => void stashChanges(repo))}
    {@render tool('pop', 'Pop', 'Apply the latest stash and drop it', !ready || stashes === 0, popStash, stashes ? String(stashes) : undefined, false, undefined, stashes ? plural(stashes, 'stash', 'stashes') : undefined)}
  </div>
  <div class="tools" role="group" aria-label="Undo and redo" bind:this={travelEl}>
    {@render tool('step-back', 'Undo', undoTitle, !ready || !lastDone || !!repo.editor.file, () => void travel(false), undefined, repo.busy === 'undo')}
    {@render tool('step-forward', 'Redo', redoTitle, !ready || !lastUndone || !!repo.editor.file, () => void travel(true), undefined, repo.busy === 'redo')}
  </div>

  <div class="tools right">
    {@render tool(
      'terminal',
      'Terminal',
      `${terminals.shown ? 'Hide' : 'Show'} the terminal of this repository${terminalCombo ? ` (${display(terminalCombo)})` : ''}`,
      !repo.result || !!repo.editor.file,
      () => terminals.toggle(repo.path),
      terminalBadge,
      false,
      terminals.shown,
      terminalBadge ? `${plural(terminals.running, 'shell')} running` : undefined,
    )}
    {@render tool('refresh', 'Reload', 'Read the history of the repository again', !ready, () => void repo.reload())}
    {@render tool('folder', 'Open', 'Open in the file manager', !repo.result, () => void openRepoFolder(repo))}
  </div>
  <!-- “View”: the one view button, it opens the choice of the cards. While its menu is open, its
       tooltip keeps quiet: it would cover the first item. The editor of a conflict covers the
       cards: there is nothing to choose while it is open. -->
  <button
    class="view"
    type="button"
    bind:this={viewsEl}
    aria-label="View"
    aria-haspopup="menu"
    aria-expanded={menu.isUnder(viewsEl)}
    title={menu.isUnder(viewsEl) ? undefined : 'Choose the panels to show'}
    disabled={!repo.result || !!repo.editor.file}
    onclick={(event) => viewsEl && menu.openUnder(viewsEl, views, event.detail === 0)}
  >
    <Icon name="panels" size={18} />
  </button>
</header>

<style>
  .toolbar {
    flex: none;
    display: flex;
    align-items: stretch;
    gap: 4px;
    /* 8 px on the sides: the breadcrumb and “View” line up with the edges of the cards. */
    padding: 6px 8px;
    min-width: 0;
  }
  .crumb {
    display: flex;
    flex-direction: column;
    justify-content: center;
    /* Fixed width: the actions keep their place, whatever the name. It only yields to a narrow window. */
    flex: 0 1 140px;
    min-width: 70px;
    padding: 4px 8px;
    border: 0;
    border-radius: var(--radius-s);
    background: none;
    text-align: left;
    line-height: 1.25;
    cursor: pointer;
    transition: background var(--t-fast) var(--ease);
  }
  .crumb.static {
    flex-basis: 200px;
    cursor: default;
  }
  button.crumb:hover:not(:disabled) {
    background: var(--hover-side);
  }
  .crumb b,
  .small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .crumb b {
    font-size: var(--fs-body);
    font-weight: var(--fw-strong);
  }
  .small {
    color: var(--muted);
    font-size: var(--fs-small);
  }
  .sep {
    display: grid;
    place-items: center;
    color: var(--faint);
  }
  .tools {
    display: flex;
    gap: 2px;
    margin-left: 8px;
    padding-left: 8px;
    border-left: 1px solid var(--line);
  }
  .tools.right {
    margin-left: auto;
    border-left: 0;
  }
  .tool {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    min-width: 58px;
    padding: 4px 6px;
    border: 0;
    border-radius: var(--radius-s);
    background: none;
    cursor: pointer;
    color: var(--ink);
    transition:
      background var(--t-fast) var(--ease),
      transform var(--t-fast) var(--ease),
      opacity var(--t-fast) var(--ease);
  }
  .tool:hover:not(:disabled) {
    background: var(--hover-side);
  }
  .tool:hover:not(:disabled) .glyph {
    transform: translateY(-1px);
  }
  .tool:active:not(:disabled) {
    transform: scale(0.97);
  }
  /* “Terminal” pressed: the tint of the active module in the rail, the icon in accent, the label as it is. */
  .tool[aria-pressed='true'] {
    background: var(--accent-soft);
  }
  .tool[aria-pressed='true'] .glyph {
    color: var(--accent);
  }
  .tool[aria-pressed='true']:hover:not(:disabled) {
    background: color-mix(in srgb, var(--accent) 12%, var(--accent-soft));
  }
  .tool:disabled,
  .crumb:disabled,
  .view:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
  /* “View”, at the right end of the bar: an icon alone (guidelines, section 9.2). */
  .view {
    flex: none;
    align-self: center;
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border: 0;
    border-radius: var(--radius-s);
    background: none;
    color: var(--muted);
    cursor: pointer;
    transition:
      background var(--t-fast) var(--ease),
      color var(--t-fast) var(--ease),
      transform var(--t-fast) var(--ease);
  }
  .view:hover:not(:disabled),
  .view[aria-expanded='true'] {
    background: var(--hover-side);
    color: var(--ink);
  }
  .view:active:not(:disabled) {
    transform: scale(0.97);
  }
  .glyph {
    position: relative;
    display: grid;
    transition: transform var(--t-med) var(--ease);
  }
  .glyph.spin :global(svg) {
    animation: spin var(--t-spin) linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .text {
    font-size: var(--fs-small);
    color: var(--muted);
    white-space: nowrap;
  }
  .badge {
    position: absolute;
    top: -5px;
    left: 13px;
    min-width: 15px;
    padding: 0 4px;
    border-radius: var(--radius-pill);
    background: var(--accent);
    color: var(--on-accent);
    font-size: var(--fs-micro);
    font-weight: var(--fw-strong);
    line-height: 15px;
    font-variant-numeric: tabular-nums;
    animation: pop-in var(--t-med) var(--ease);
  }
</style>
