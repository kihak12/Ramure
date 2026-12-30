<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import CommitPanel from './CommitPanel.svelte';
  import ConflictEditor from './ConflictEditor.svelte';
  import DiffView from './DiffView.svelte';
  import { rowAt } from './fileLists';
  import Graph from './Graph.svelte';
  import { SIDES, TERMINAL, fit, fitTerminal, layout, saveLayout } from './layout.svelte';
  import OperationBanner from './OperationBanner.svelte';
  import CleanupDialog from './CleanupDialog.svelte';
  import RebaseDialog from './RebaseDialog.svelte';
  import type { Repo } from './repo.svelte';
  import Sidebar from './Sidebar.svelte';
  import StartPage from './StartPage.svelte';
  import StatusBar from './StatusBar.svelte';
  import TerminalPanel from './TerminalPanel.svelte';
  import Toolbar from './Toolbar.svelte';
  import WipStrip from './WipStrip.svelte';
  import WorkPanel from './WorkPanel.svelte';
  import { workspace } from './workspace.svelte';
  import Splitter from '../ui/Splitter.svelte';
  import { focusBack, focusSoon, usable as usable2 } from '../ui/focus';
  import { openInWindow } from './editorWindow.svelte';
  import type { EditorSnapshot } from './conflictWindow';

  /** `active`: this tab is the one being looked at. */
  let { repo, active = true }: { repo: Repo; active?: boolean } = $props();

  const current = $derived(repo.current);
  // The editor moves to its own window with its choices, and comes back with them (9.26).
  let inlineEditor = $state<ReturnType<typeof ConflictEditor>>();
  /** What the editor brings back from its window: taken once, as its file opens here. */
  let restore = $state.raw<EditorSnapshot | null>(null);
  $effect.pre(() => {
    void repo.editor.file;
    untrack(() => {
      restore = repo.editor.restore;
      repo.editor.restore = null;
    });
  });
  function moveEditor() {
    const file = repo.editor.file;
    if (file) void openInWindow(repo, file, inlineEditor?.snapshot() ?? null);
  }
  // The shortcut and the palette move it too, while it is open here.
  $effect(() => {
    repo.editor.move = repo.editor.file ? moveEditor : null;
  });

  /** The conflict editor covers the cards: they leave the tab order while it is open (guidelines, 9.26). */
  const covered = $derived(!!repo.editor.file);

  // The conflict editor closed, by Escape, "Close" or saving: the keyboard it had goes back to the
  // row of its file, otherwise to the row that takes its place in its list, otherwise to the first
  // list of the changes, otherwise to the commit message (guidelines, 9.26).
  let conflictWasOpen = false;
  $effect(() => {
    const open = covered;
    untrack(() => {
      if (conflictWasOpen && !open) void tick().then(giveBackFromConflict);
      conflictWasOpen = open;
    });
  });

  function giveBackFromConflict() {
    const opener = repo.editor.opener;
    repo.editor.opener = null;
    // Still in the editor that leaves (its animation keeps it on the page for a moment), or lost.
    const now = document.activeElement;
    const leaving = !!now?.closest('[data-conflict-editor]');
    if (now && now !== document.body && now.isConnected && !leaving) return;
    const usable = (el: Element | null | undefined): el is HTMLElement =>
      el instanceof HTMLElement && el.isConnected && !el.closest('[inert], [hidden]');
    // The row resolved has left its list: the row in its place.
    const instead = opener ? rowAt(opener.list, opener.at) : null;
    const target = [
      opener?.element,
      instead,
      detailEl?.querySelector('ul.files button.open[tabindex="0"]'),
      detailEl?.querySelector('ul.files button.open'),
      detailEl?.querySelector('textarea'),
    ].find(usable);
    focusSoon(target ?? usable2('[role="listbox"][aria-label="Commit history"]'));
  }
  // A new tab, or a folder that could not be opened: the start page replaces the graph.
  const empty = $derived(!repo.result && !repo.loading);
  const pick = () => void workspace.pick();

  // Widths of the side cards: those chosen, brought down to what the window allows.
  let bodyWidth = $state(0);
  const sides = $derived(fit(bodyWidth));
  // A hidden card has no column left, nor its handle: the center goes to the edge of the view.
  // The widths are written on the grid itself, not in inherited variables: a variable that changes
  // makes every element of the view compute its style again, at each move of a handle.
  const columns = $derived(
    [layout.sidebarHidden ? '' : `${sides.sidebar}px 8px`, 'minmax(0, 1fr)', layout.detailHidden ? '' : `8px ${sides.detail}px`].join(' ').trim(),
  );

  // Terminal of the repository, under the graph: its height, the one chosen brought down to the room there is.
  const terminals = $derived(repo.terminals);
  let middleHeight = $state(0);
  const terminalSize = $derived(fitTerminal(middleHeight));
  // The graph hidden: the terminal holds the center alone. Never without a terminal to show.
  const graphHidden = $derived(terminals.alone && terminals.shown && !!repo.result);

  // If the focus was in the card being hidden, it moves to the graph: it must not be lost.
  let sidebarEl = $state<HTMLElement>();
  let detailEl = $state<HTMLElement>();
  let centerEl = $state<HTMLElement>();
  let terminalEl = $state<HTMLElement>();
  $effect.pre(() => {
    const leaving = [
      layout.sidebarHidden ? sidebarEl : undefined,
      layout.detailHidden ? detailEl : undefined,
      terminals.shown ? undefined : terminalEl,
      graphHidden ? centerEl : undefined,
    ];
    untrack(() => {
      const focused = document.activeElement;
      if (!active || !leaving.some((card) => card?.contains(focused))) return;
      // Without the graph, the terminal stays in the center: it takes the keyboard.
      void tick().then(() => {
        if (graphHidden) terminals.focusAsk++;
        else centerEl?.querySelector<HTMLElement>('[role="listbox"]')?.focus();
      });
    });
  });

  // The detail follows the selection.
  $effect(() => {
    void repo.currentKey;
    untrack(() => repo.detail.load());
  });

  // Escape closes the diff, unless what has the keyboard uses it itself: a field it clears, a menu,
  // a dialog, the command log (guidelines, 9.14 and 11).
  const NOT_TEXT = new Set(['radio', 'checkbox', 'button', 'submit', 'reset', 'range', 'color', 'file']);
  function onKey(e: KeyboardEvent) {
    if (e.key !== 'Escape' || !repo.diff.file || e.defaultPrevented) return;
    const target = e.target instanceof Element ? e.target : null;
    if (target?.closest('textarea, select, dialog, [role="menu"], [data-command-log]')) return;
    // A field that holds text empties it first; an empty field lets Escape through. A radio button
    // or a box always has a value, and is no field: the diff layout closes the diff (9.14).
    if (target instanceof HTMLInputElement && !NOT_TEXT.has(target.type) && target.value) return;
    e.preventDefault();
    repo.diff.close();
  }

  // A click on a part that takes no focus leaves the keyboard on the page, outside the view: the
  // diff of the tab shown closes all the same, unless a menu or a dialog is open (9.14).
  function onPageKey(e: KeyboardEvent) {
    if (!active || e.target !== document.body || document.querySelector('dialog[open], [role="menu"]')) return;
    onKey(e);
  }

  onMount(() => {
    const stopAutoFetch = repo.startAutoFetch();
    // Back in the window: the files may have changed in the editor or the terminal.
    const onFocus = () => {
      if (active && repo.result && !repo.locked) {
        void repo.refreshStatus();
        void repo.refreshRefs();
      }
    };
    window.addEventListener('focus', onFocus);
    return () => {
      stopAutoFetch();
      window.removeEventListener('focus', onFocus);
    };
  });
</script>

<svelte:window onkeydown={onPageKey} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="view" onkeydown={onKey}>
  {#if empty}
    <StartPage {repo} />
  {:else}
    <Toolbar {repo} onpick={pick} />
    <!-- The working bar (guidelines, 8): git works on an operation of this repository, or its
         history loads; not what the user did not ask for, an automatic fetch or a history read
         again on its own (9.13). -->
    <div class="progress" class:on={(repo.busy !== '' && !repo.autoFetching) || (repo.loading && !repo.quietLoad)} aria-hidden="true"><span></span></div>
    <OperationBanner {repo} />

    <!-- data-repo-view: where the keyboard is given back inside this repository (guidelines, 9.14). -->
    <div
      class="body"
      data-repo-view
      class:bare={!repo.result}
      bind:clientWidth={bodyWidth}
      style:grid-template-columns={repo.result ? columns : undefined}
    >
      {#if repo.result}
        <!-- A hidden card stays mounted: its filter, its position and the message being written are kept. -->
        <div class="side" bind:this={sidebarEl} hidden={layout.sidebarHidden} inert={layout.sidebarHidden || covered}>
          <Sidebar {repo} />
        </div>
        {#if !layout.sidebarHidden}
          <Splitter
            label="Width of the branch list"
            inert={covered}
            value={sides.sidebar}
            min={SIDES.sidebar.min}
            max={sides.maxSidebar}
            initial={SIDES.sidebar.initial}
            onchange={(width) => (layout.sidebar = width)}
            oncommit={saveLayout}
          />
        {/if}
      {/if}

      <!-- The graph, and under it the terminal of the repository, as wide as it (guidelines, section 9.20). -->
      <div class="middle" bind:clientHeight={middleHeight} inert={covered}>
        <!-- Hidden, the graph stays mounted: its position and its selection are kept. -->
        <div class="center" bind:this={centerEl} hidden={graphHidden} inert={graphHidden}>
          <!-- Under an open diff, the graph is out of the tab order: a stop that cannot be seen (9.14). -->
          <Graph {repo} {active} covered={!!repo.diff.file} unseen={!!repo.diff.file || covered} />
          {#if repo.diff.file}
            <DiffView
              title={repo.diff.file.title}
              subtitle={repo.diff.file.subtitle}
              diff={repo.diff.data}
              loading={repo.diff.loading}
              error={repo.diff.error}
              selectable={repo.diff.file.selectable}
              busy={repo.locked}
              onapply={(lines) => void repo.applyLines(lines)}
              onpick={(lines) => repo.diff.pick(lines)}
              onclose={() => repo.diff.close()}
            />
          {/if}
        </div>
        {#if repo.result && terminals.sessions.length}
          {#if terminals.shown && !graphHidden}
            <Splitter
              orientation="horizontal"
              label="Height of the terminal"
              value={terminalSize.value}
              min={TERMINAL.min}
              max={terminalSize.max}
              initial={terminalSize.initial}
              direction={-1}
              onchange={(height) => (layout.terminal = height)}
              oncommit={saveLayout}
            />
          {/if}
          <!-- Hidden, it stays mounted: its shells keep running. -->
          <div
            class="terminal"
            class:alone={graphHidden}
            style:height={graphHidden ? undefined : `${terminalSize.value}px`}
            bind:this={terminalEl}
            hidden={!terminals.shown}
            inert={!terminals.shown}
          >
            <TerminalPanel {repo} active={active && terminals.shown} />
          </div>
        {/if}
      </div>

      {#if repo.result}
        {#if !layout.detailHidden}
          <Splitter
            label="Width of the detail panel"
            inert={covered}
            value={sides.detail}
            min={SIDES.detail.min}
            max={sides.maxDetail}
            initial={SIDES.detail.initial}
            direction={-1}
            onchange={(width) => (layout.detail = width)}
            oncommit={saveLayout}
          />
        {/if}
        <aside class="detail" class:working={current?.wip} bind:this={detailEl} hidden={layout.detailHidden} inert={layout.detailHidden || covered}>
          {#key repo.currentKey}
            <!-- Another commit shows at once: the selection moves with no fade (guidelines, 8 and 9.27). -->
            <div class="pane">
              {#if current?.wip}
                {#if repo.status}
                  <WorkPanel {repo} />
                {:else}
                  <p class="muted">Reading the state of the repository…</p>
                {/if}
              {:else if current}
                <CommitPanel {repo} commit={current} />
              {:else}
                {#if repo.wipCount > 0}<WipStrip {repo} />{/if}
                <span class="label">Detail</span>
                <p class="muted">Click a commit, or use the arrow keys in the list. A right-click opens its actions.</p>
              {/if}
            </div>
          {/key}
        </aside>
      {/if}

      {#if repo.editor.file}
        <ConflictEditor
          bind:this={inlineEditor}
          {repo}
          file={repo.editor.file}
          {restore}
          onmove={moveEditor}
          onmodified={(modified) => (repo.editor.modified = modified)}
        />
      {/if}
    </div>

    <StatusBar {repo} />
  {/if}
  <RebaseDialog {repo} />
  <CleanupDialog {repo} />
</div>

<style>
  .view {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  /* Activity line under the toolbar, visible while git works. */
  .progress {
    flex: none;
    height: 2px;
    position: relative;
    overflow: hidden;
    background: transparent;
  }
  .progress span {
    position: absolute;
    inset: 0 auto 0 0;
    width: 35%;
    background: var(--accent);
    opacity: 0;
    /* It goes in --t-fast, still where it was: the sweep pauses rather than ending. */
    transition: opacity var(--t-fast) var(--ease);
    animation: sweep var(--t-wait) linear infinite paused;
  }
  .progress.on span {
    opacity: 1;
    transition-duration: var(--t-med);
    animation-play-state: running;
  }
  /* Sidebar, center and detail: three cards, separated by the window background. */
  .body {
    position: relative;
    flex: 1;
    display: grid;
    /* Between the cards, two 8 px handles: they stand for the gap. The columns are set inline. */
    padding: 0 8px 8px;
    min-height: 0;
  }
  .body.bare {
    grid-template-columns: minmax(0, 1fr);
  }
  .side {
    display: grid;
    min-width: 0;
    min-height: 0;
  }
  /* A hidden card takes no room; `hidden` alone would yield to `display` above. */
  .side[hidden],
  .detail[hidden],
  .center[hidden],
  .terminal[hidden] {
    display: none;
  }
  .center,
  .detail {
    min-width: 0;
    min-height: 0;
    border-radius: var(--radius-card);
    background: var(--panel);
  }
  .center {
    position: relative;
    flex: 1;
    overflow: hidden;
  }
  .middle {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .middle > :global(.splitter) {
    flex: none;
    height: 8px;
  }
  /* Its height is set inline, from the handle. */
  .terminal {
    flex: none;
    min-height: 0;
  }
  /* Without the graph, the terminal holds the whole column. */
  .terminal.alone {
    flex: 1;
    height: auto;
  }
  .detail {
    overflow: auto;
  }
  .detail.working {
    overflow: hidden;
  }
  .pane {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
    padding: 12px;
    min-height: 100%;
  }
  .working .pane {
    height: 100%;
    align-items: stretch;
  }
  .pane p {
    margin: 0;
  }
  .muted {
    color: var(--muted);
  }
</style>
