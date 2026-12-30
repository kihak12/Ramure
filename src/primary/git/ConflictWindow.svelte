<script lang="ts">
  import Announcements from '../ui/Announcements.svelte';
  // The window of the conflict editor (guidelines, 9.26, "Its own window"): the banner of the
  // operation, the files in conflict, and the editor, for the repository of the main window.
  import { onMount, tick, untrack } from 'svelte';
  import ContextMenu from '../ui/ContextMenu.svelte';
  import Dialog from '../ui/Dialog.svelte';
  import { dialogs } from '../ui/dialogs.svelte';
  import { focusLost, focusWithRing, keepFocusInDialogs, keepFocusThroughDisabling, remember } from '../ui/focus';
  import { comboOf, keys } from '../app/keys.svelte';
  import { ports } from '../app/ports';
  import Notifications from '../ui/Notifications.svelte';
  import ConflictEditor from './ConflictEditor.svelte';
  import { askedOf, EVENT, type EditorSnapshot } from './conflictWindow';
  import FileList from './FileList.svelte';
  import OperationBanner from './OperationBanner.svelte';
  import { OPERATION, Repo } from './repo.svelte';
  import type { FileChange } from '../../domain/git/model/types';

  const asked = askedOf(location.search);
  const { window } = ports;
  const { label } = window;
  const repo = new Repo();
  repo.editor.hold = true;

  let editor = $state<ReturnType<typeof ConflictEditor>>();
  /** What the editor carries from the main window, for the file it opens. */
  let restore = $state.raw<EditorSnapshot | null>(null);
  let modified = false;
  /** The operation ended from the main window while choices were not saved (9.26, "Its ends"). */
  let orphaned = $state(false);
  /** The window is leaving: its close asks nothing more. */
  let leaving = false;
  let loaded = $state(false);
  /** The last file open, and the list it was in: a file saved, the row in its place opens. */
  let lastPath: string | null = null;
  let lastList: string[] = [];
  /** "All conflicts are resolved." is shown: the keyboard went to "Continue", once. */
  let doneShown = false;

  /** The main window is told which file is open, and whether its choices are not saved. */
  function report() {
    void window.tell('main', EVENT.state, { label, path: repo.editor.file?.path ?? null, modified });
  }

  /** What the notifications of this window give the keyboard back to (guidelines, 9.11). */
  let windowEl = $state<HTMLElement>();

  function keyboardToEditor() {
    if (focusLost()) editor?.takeKeyboard();
  }

  /** Whether the file a question was about is still open, for the same conflict: otherwise its
   *  answer does nothing (9.26, "Another conflict in the same file"). */
  function stillAbout(open: FileChange | null): boolean {
    if (repo.editor.file === open) return true;
    void tick().then(keyboardToEditor);
    return false;
  }

  /** Opens `file`, with what was not saved of it when it comes from the main window (9.26, "One editor"). */
  async function openFile(file: FileChange, snapshot: EditorSnapshot | null) {
    const open = repo.editor.file;
    if (open && open.path === file.path && !snapshot) {
      await window.bringForward();
      return;
    }
    if (open && open.path !== file.path && modified) {
      await window.focus();
      const sure = await dialogs.confirm({
        title: `Leave ${open.path} without saving?`,
        body: 'The choices and corrections made in this editor will be lost for good. The file keeps its conflict markers.',
        confirmLabel: 'Leave without saving',
        danger: true,
      });
      if (!stillAbout(open) || !sure) return;
    }
    restore = snapshot;
    modified = !!snapshot;
    orphaned = false;
    repo.editor.file = file;
    report();
  }

  /** Back to the main window, with the choices: a move, nothing is asked. */
  async function back() {
    const file = repo.editor.file;
    if (!file) return close();
    leaving = true;
    await window.tell('main', EVENT.back, { label, file, snapshot: editor?.snapshot() ?? null });
    await window.close();
  }

  /** Closes the window, once nothing is to be lost: the main window takes the keyboard back. */
  async function close() {
    leaving = true;
    await window.tell('main', EVENT.closed, { label, path: repo.editor.file?.path ?? lastPath });
    await window.close();
  }

  onMount(() => {
    const stops = [
      window.hear<{ label: string; file: FileChange; snapshot: EditorSnapshot | null }>(EVENT.open, (said) => {
        if (said.label === label) void openFile(said.file, said.snapshot);
      }),
      window.hear<{ label: string }>(EVENT.recall, (said) => {
        if (said.label === label) void back();
      }),
      // The status read again says what follows: the operation over, the window closes or keeps its
      // strip; another commit, its conflicts take the place of the last ones.
      window.hear<{ label: string; lossAccepted: boolean }>(EVENT.step, (said) => {
        if (said.label !== label) return;
        repo.editor.lossAccepted = said.lossAccepted;
        void repo.refreshStatus();
      }),
      window.hear<{ label: string }>(EVENT.quit, (said) => {
        if (said.label !== label) return;
        leaving = true;
        void window.close();
      }),
    ];
    // The button of the system: with choices not saved, the question of "Close" (9.26, "Its ends").
    const closing = window.onClosing(async () => {
      if (leaving) return true;
      if (modified && !orphaned) {
        const open = repo.editor.file;
        const sure = await dialogs.confirm({
          title: 'Close without saving?',
          body: 'The choices and corrections made in this editor will be lost for good. The file keeps its conflict markers.',
          confirmLabel: 'Close without saving',
          danger: true,
        });
        if (!stillAbout(open) || !sure) return false;
      }
      leaving = true;
      await window.tell('main', EVENT.closed, { label, path: repo.editor.file?.path ?? lastPath });
      return true;
    });
    const trap = keepFocusInDialogs();
    const keeper = keepFocusThroughDisabling();
    // Its page is mounted, on the color of the window: it shows now, with no flash of an empty
    // page, before the repository is read (guidelines, 4.2). Not in a frame: a hidden view gets none.
    void window.show().then(() => window.focus());
    void (async () => {
      if (asked) await repo.open(asked.repo);
      loaded = true;
      // Listening: the main window sends the file, with its choices.
      await Promise.all(stops);
      await window.tell('main', EVENT.ready, { label });
    })();
    return () => {
      keeper();
      stops.forEach((stop) => void stop.then((off) => off()));
      void closing.then((off) => off());
      trap?.();
    };
  });

  // The strip shows: the editor under it waits, out of reach, and the keyboard goes to its "Close",
  // with its ring, as a focus the application gives (guidelines, 9.26 and 11).
  $effect(() => {
    if (orphaned) void tick().then(() => focusWithRing(document.querySelector<HTMLElement>('.orphaned .btn')));
  });

  // What the window writes, the main window reads again.
  let statusSeen = false;
  $effect(() => {
    void repo.status;
    untrack(() => {
      if (!repo.status) return;
      if (statusSeen) void window.tell('main', EVENT.changed, { label });
      statusSeen = true;
    });
  });

  // Saved, the editor goes on to the file in its place; the operation over, the window closes
  // (9.26, "Saved, it goes on").
  $effect(() => {
    const open = repo.editor.file;
    const list = repo.conflicts.map((file) => file.path);
    const operation = repo.status?.operation;
    untrack(() => {
      if (!loaded || !repo.status || leaving) return;
      // The operation is over: with choices not saved, the strip says they cannot be saved;
      // otherwise the window closes (9.26, "Its ends").
      if (!operation) {
        if (modified && open) orphaned = true;
        else if (!orphaned) void close();
        return;
      }
      // The file left the conflicts another way, kept whole or written from elsewhere: its choices
      // not saved, the strip keeps them; otherwise the next file opens.
      if (open && !list.includes(open.path)) {
        if (modified) orphaned = true;
        else repo.editor.file = null;
        return;
      }
      if (open) {
        // In conflict again: the strip goes, and the keyboard its "Close" had goes to the editor.
        if (orphaned) void tick().then(keyboardToEditor);
        orphaned = false;
        lastPath = open.path;
        lastList = list;
        return;
      }
      if (!list.length) {
        if (!doneShown) void tick().then(() => focusWithRing(document.querySelector<HTMLElement>('.banner .btn.primary')));
        doneShown = true;
        report();
        return;
      }
      doneShown = false;
      const at = Math.max(0, lastList.indexOf(lastPath ?? ''));
      const next = repo.conflicts[Math.min(at, repo.conflicts.length - 1)];
      restore = null;
      modified = false;
      repo.editor.file = next;
      report();
    });
  });

  /** Ctrl + Shift + W, or what the settings give it: back to the main window (9.26). */
  function onKey(e: KeyboardEvent) {
    if (document.querySelector('dialog[open]')) return;
    const combo = comboOf(e);
    // Under the strip, the file is no longer in conflict: its choices cannot go anywhere, and
    // only Escape and the strip's "Close" act, closing the window (9.26, "Its ends").
    const target = e.target instanceof Element ? e.target : null;
    // A menu of the window uses Escape first, as a dialog does (9.9).
    if (target?.closest('[role="menu"]')) return;
    if (orphaned) {
      if (e.key === 'Escape') {
        e.preventDefault();
        void close();
      }
      return;
    }
    if (combo && keys.find(combo, 'git') === 'conflict-window') {
      e.preventDefault();
      void back();
      return;
    }
    // From the list of the files, Escape and Ctrl + S act on the editor as they do in it. Not from
    // a menu, a notification or a dialog of the window: their Escape is their own (guidelines, 9.9).
    if (target?.closest('[data-conflict-editor]')) return;
    if (target && target !== document.body && !target.closest('[data-conflict-files]')) return;
    // No file open, every conflict resolved: Escape closes the window, its work done (9.26).
    if (!editor) {
      if (e.key === 'Escape') {
        e.preventDefault();
        void close();
      }
      return;
    }
    if (e.key === 'Escape') {
      e.preventDefault();
      editor.requestClose();
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
      e.preventDefault();
      editor.requestSave();
    }
  }

  const operation = $derived(repo.status?.operation ?? null);
</script>

<!-- Back in the window: a terminal may have moved the operation on, as in the main window. -->
<svelte:window onkeydowncapture={onKey} onfocus={() => loaded && !repo.locked && void repo.refreshStatus()} />

<div class="window" bind:this={windowEl} use:remember>
  {#if repo.status}
    <OperationBanner {repo} place="window" />
  {/if}
  <div class="body">
    <section class="list" aria-label="Files in conflict" data-conflict-files>
      <header><span class="label">In conflict{loaded ? ` · ${repo.conflicts.length.toLocaleString('en-US')}` : ''}</span></header>
      <div class="rows">
        <FileList files={repo.conflicts} active={repo.editor.file?.path ?? null} disabled={repo.locked} onopen={(file) => void openFile(file, null)} />
      </div>
    </section>
    <div class="editor">
      {#if repo.editor.file}
        <!-- First in the order of the keyboard, as on the screen: the editor under it waits. -->
        {#if orphaned}
          <div class="orphaned" role="alert">
            <span>This file is no longer in conflict. The choices made here cannot be saved.</span>
            <button class="btn small" type="button" onclick={() => void close()}>Close</button>
          </div>
        {/if}
        <div class="host" inert={orphaned}>
          <ConflictEditor
            bind:this={editor}
            {repo}
            file={repo.editor.file}
            place="window"
            {restore}
            onmove={() => void back()}
            onclose={() => void close()}
            onmodified={(value) => {
              modified = value;
              // For "Skip" and "Abort…" in the banner of this window (9.26, "Choices not saved").
              repo.editor.modified = value;
              report();
            }}
          />
        </div>
      {:else if loaded && operation && !repo.conflicts.length}
        <div class="done">
          <p><b>All conflicts are resolved.</b></p>
          <p>Continue the {OPERATION[operation].toLowerCase()} to finish.</p>
        </div>
      {/if}
    </div>
  </div>
</div>

<Dialog />
<ContextMenu />
<Notifications shown={() => windowEl} />
<Announcements />

<style>
  .window {
    display: flex;
    flex-direction: column;
    height: 100%;
    padding-top: 8px;
    /* The window never scrolls: what scrolls is inside the cards (guidelines, 4.2). */
    overflow: clip;
  }
  .body {
    flex: 1;
    display: grid;
    /* The card, 240 px, and its margin of 8 px. */
    grid-template-columns: 248px minmax(0, 1fr);
    min-height: 0;
  }
  /* The files in conflict: a card on the left, its rows as in the changes panel (9.6). */
  .list {
    display: flex;
    flex-direction: column;
    min-height: 0;
    margin: 0 0 8px 8px;
    border-radius: var(--radius-card);
    background: var(--panel);
    overflow: hidden;
  }
  .list header {
    flex: none;
    padding: 10px 12px 6px;
  }
  .rows {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 6px 6px;
  }
  /* The editor sits in this cell, 8 px from its edges, as over the cards of the main window. */
  .editor {
    position: relative;
    min-width: 0;
    min-height: 0;
  }
  /* The editor keeps its own place in the cell. */
  .host {
    display: contents;
  }
  .done {
    position: absolute;
    inset: 0 8px 8px;
    display: grid;
    place-content: center;
    gap: 4px;
    border-radius: var(--radius-card);
    background: var(--panel);
    text-align: center;
  }
  .done p {
    margin: 0;
  }
  .done p + p {
    color: var(--muted);
  }
  /* Over the editor: what was chosen there can no longer be saved (9.26, "Its ends"). */
  .orphaned {
    position: absolute;
    z-index: 7;
    top: 8px;
    left: 16px;
    right: 16px;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    border-radius: var(--radius);
    background: var(--warn-soft);
    color: var(--ink);
  }
  .orphaned span {
    flex: 1;
    min-width: 0;
  }
</style>
