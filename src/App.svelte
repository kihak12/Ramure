<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { gitCommands } from './primary/git/commands';
  import { workspace } from './primary/git/workspace.svelte';
  import { mayQuit, type UnderWay } from './primary/app/leaving';
  import { sshCommands } from './primary/sessions/commands';
  import { ssh } from './primary/sessions/ssh.svelte';
  import GitWorkspace from './primary/git/GitWorkspace.svelte';
  import SshWorkspace from './primary/sessions/SshWorkspace.svelte';
  import FilesWorkspace from './primary/files/FilesWorkspace.svelte';
  import HostDialog from './primary/hosts/HostDialog.svelte';
  import { filesCommands } from './primary/files/commands';
  import { files } from './primary/files/files.svelte';
  import { fromSystem } from './primary/files/drop';
  import CompareWorkspace from './primary/compare/CompareWorkspace.svelte';
  import { compareCommands } from './primary/compare/commands';
  import { modules } from './primary/app/modules.svelte';
  import { ports } from './primary/app/ports';
  import ContextMenu from './primary/ui/ContextMenu.svelte';
  import Dialog from './primary/ui/Dialog.svelte';
  import Icon from './primary/ui/Icon.svelte';
  import { allowedInTerminal, comboOf, keys } from './primary/app/keys.svelte';
  import { display } from './primary/ui/combo';
  import CommandPalette from './primary/app/CommandPalette.svelte';
  import { palette, type Command } from './primary/app/palette.svelte';
  import Notifications from './primary/ui/Notifications.svelte';
  import Announcements from './primary/ui/Announcements.svelte';
  import SettingsPage from './primary/settings/SettingsPage.svelte';
  import { settingsPage } from './primary/app/settingsPage.svelte';
  import { prefs } from './primary/settings/prefs.svelte';
  import type { Host } from './domain/hosts/model/types';
  import type { Module } from './domain/settings/model/settings';
  import { updates } from './primary/app/updates.svelte';
  import { keepFocusInDialogs, keepFocusThroughDisabling, remember, rescue } from './primary/ui/focus';
  import { closeEditorWindows, listenEditorWindows } from './primary/git/editorWindow.svelte';
  import { ides } from './primary/settings/ide.svelte';

  /** What is under way in the modules, and would stop with Ramure. */
  const underWay = (): UnderWay => ({
    terminals: [...ssh.sessions, ...workspace.terminals],
    remote: ssh.remote,
    tunnels: ssh.tunnelsRunning,
    carrying: ssh.carrying(),
    transfers: files.card.running,
    unsent: files.opened.unsent,
    editors: workspace.unsavedChoices,
    repos: workspace.openRepos,
  });

  // Closing the window stops every local terminal: if a program runs in one, ask first.
  // An error must never prevent quitting: when in doubt, the window closes.
  onMount(() => {
    const stop = ports.window.onClosing(async () => {
      try {
        if (!(await mayQuit(underWay()))) return false;
        await closeEditorWindows(workspace.tabs.map((tab) => tab.repo));
        await files.opened.clean();
      } catch {
        /* let it close */
      }
      return true;
    });
    return () => void stop.then((off) => off());
  });

  // Tab never leaves a modal dialog for a stop that cannot be seen (guidelines, 9.10 and 11).
  onMount(() => keepFocusInDialogs());
  onMount(() => keepFocusThroughDisabling());
  // The IDEs of the computer, looked for once at launch (guidelines, 9.18, "IDE").
  onMount(() => void ides.look());

  // The windows of the conflict editor (guidelines, 9.26, "Its own window").
  onMount(() => listenEditorWindows(() => workspace.tabs.map((tab) => tab.repo)));

  // Updates (guidelines, 9.23): what this copy is, then the automatic check.
  onMount(() => {
    void updates.start(() => prefs.updateCheck, underWay);
    return () => updates.stop();
  });

  const view = $derived(modules.view);
  // The settings page takes the place of the module; leaving it brings back the one that was shown.
  const shown = $derived(settingsPage.open ? 'settings' : view);

  let settingsButton = $state<HTMLButtonElement>();

  // A module shown from the keyboard takes it: the part that was shown is now inert, and the
  // keyboard left in it would be nowhere (guidelines, 11). Not at launch: nothing takes it then.
  const sections: Partial<Record<string, HTMLElement>> = {};
  let launched = false;
  $effect(() => {
    const root = sections[shown];
    if (!launched) {
      launched = true;
      return;
    }
    // After the palette or a dialog has given its focus back, to a part that may now be inert.
    void tick().then(() => setTimeout(() => rescue(root)));
  });

  /** The settings open on "General", whatever the module (guidelines, section 9.18). */
  const toggleSettings = () => settingsPage.toggle('general');

  const show = (module: Module) => modules.show(module);

  // A module never imports one that its folder may not use (docs/architecture.md): what it asks of it
  // is given here, where all of them are known.
  /** "Browse files" on a host of the book: the Files module, with this host in a pane (guidelines, 9.24). */
  function browse(host: Host) {
    show('files');
    files.browse(host);
  }
  /** The tooltip of a button of the rail: its name, then its shortcut (guidelines, 9.1). */
  const tip = (name: string, id: string) => (keys.binding(id) ? `${name} (${display(keys.binding(id))})` : name);

  /** Every command available now, with its shortcut. */
  function commands(): Command[] {
    const general: Command[] = [
      { id: 'view-git', group: 'Modules', icon: 'branch', title: 'Show repositories', disabled: shown === 'git', hint: shown === 'git' ? 'shown' : undefined, run: () => show('git') },
      { id: 'view-ssh', group: 'Modules', icon: 'terminal', title: 'Show SSH terminal', disabled: shown === 'ssh', hint: shown === 'ssh' ? 'shown' : undefined, run: () => show('ssh') },
      { id: 'view-files', group: 'Modules', icon: 'folder', title: 'Show files', keywords: 'sftp explorer browse transfer upload download', disabled: shown === 'files', hint: shown === 'files' ? 'shown' : undefined, run: () => show('files') },
      { id: 'view-compare', group: 'Modules', icon: 'compare', title: 'Show text comparison', keywords: 'diff compare texts difference json', disabled: shown === 'compare', hint: shown === 'compare' ? 'shown' : undefined, run: () => show('compare') },
      { id: 'settings', group: 'Modules', icon: 'settings', title: settingsPage.open ? 'Close settings' : 'Settings', keywords: 'preferences options theme dark light colors style graph', run: toggleSettings },
      {
        id: 'terminal-new',
        group: 'Modules',
        icon: 'laptop',
        title: 'New local terminal',
        keywords: 'shell console command line powershell bash',
        run: () => {
          show('ssh');
          ssh.openLocal();
        },
      },
      { id: 'shortcuts', group: 'Modules', icon: 'settings', title: 'Keyboard shortcuts', keywords: 'keys keyboard settings', run: () => settingsPage.show('keys') },
    ];
    // The Git actions only make sense in front of a repository.
    const all =
      shown === 'git'
        ? [...gitCommands(), ...general]
        : shown === 'ssh'
          ? [...sshCommands(), ...general]
          : shown === 'files'
            ? [...filesCommands(), ...general]
            : shown === 'compare'
              ? [...compareCommands(), ...general]
              : general;
    return all.map((command) => {
      const combo = keys.binding(command.id);
      return combo ? { ...command, shortcut: display(combo) } : command;
    });
  }

  const openPalette = () => palette.show(commands());

  /** The keyboard is in a place that edits text. */
  const editing = (target: EventTarget | null) =>
    target instanceof Element && (target.closest('input, textarea, select, [contenteditable=""], [contenteditable="true"], .cm-editor') !== null);

  function onKey(e: KeyboardEvent) {
    // A new combination is being typed in the settings: it triggers nothing.
    if (keys.recording) return;
    const modal = document.querySelector('dialog[open]') !== null;
    // Escape leaves the settings page. A search field that holds text is emptied first.
    if (e.key === 'Escape' && settingsPage.open && !modal) {
      if (e.target instanceof HTMLInputElement && e.target.type === 'search' && e.target.value) return;
      e.preventDefault();
      settingsPage.hide();
      // The page becomes inert: the focus goes back to the button that opens it, so it is not lost.
      settingsButton?.focus();
      return;
    }
    const combo = comboOf(e);
    if (!combo) return;
    // Ctrl + Shift + P always opens the palette, whatever the shortcut chosen for it.
    const id = combo === 'Ctrl+Shift+P' ? 'palette' : keys.find(combo, view);
    if (!id) return;
    const inTerminal = e.target instanceof Element && e.target.closest('.xterm') !== null;
    if (inTerminal && !allowedInTerminal(combo)) return;
    // Ctrl + Z and Ctrl + Shift + Z undo git actions only where they do not edit text: never in a
    // field, a terminal or an editor (guidelines, 9.28). With nothing to undo, or while the conflict
    // editor is open, they are left to what has the keyboard, which may use them (9.26).
    if ((id === 'undo' || id === 'redo') && (inTerminal || editing(e.target) || commands().find((c) => c.id === id)?.disabled !== false)) return;
    // An open dialog keeps the keyboard; only the palette closes with its shortcut.
    if (modal && !(id === 'palette' && palette.commands)) return;
    e.preventDefault();
    e.stopPropagation();
    if (id === 'palette') {
      if (palette.commands) palette.hide();
      else openPalette();
      return;
    }
    const command = commands().find((c) => c.id === id);
    if (command?.disabled) command.refused?.();
    else if (command) (command.key ?? command.run)();
  }

  // Files dragged from the system go to the pane of a host only (guidelines, 9.24): anywhere else,
  // they are refused, and the page never opens a dropped file in place of the window.
  function refuseFiles(e: DragEvent) {
    if (e.type === 'drop') files.drops.outside = null;
    if (e.defaultPrevented || !fromSystem(e)) return;
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'none';
  }

  /** A drag that leaves the window: the paths of the next one are not these. */
  function leaveWindow(e: DragEvent) {
    const out = e.clientX <= 0 || e.clientY <= 0 || e.clientX >= window.innerWidth || e.clientY >= window.innerHeight;
    if (e.relatedTarget === null && out) files.drops.outside = null;
  }
</script>

<svelte:window onkeydowncapture={onKey} ondragover={refuseFiles} ondrop={refuseFiles} ondragleave={leaveWindow} />

<div class="shell">
  <nav class="rail" aria-label="Modules">
    <button type="button" aria-pressed={shown === 'git'} title={tip('Repositories', 'view-git')} aria-label="Repositories" onclick={() => show('git')}>
      <Icon name="branch" size={18} />
    </button>
    <button type="button" aria-pressed={shown === 'ssh'} title={tip('SSH terminal', 'view-ssh')} aria-label="SSH terminal" onclick={() => show('ssh')}>
      <Icon name="terminal" size={18} />
    </button>
    <button type="button" aria-pressed={shown === 'files'} title={tip('Files', 'view-files')} aria-label="Files" onclick={() => show('files')}>
      <Icon name="folder" size={18} />
    </button>
    <button type="button" aria-pressed={shown === 'compare'} title={tip('Compare texts', 'view-compare')} aria-label="Compare texts" onclick={() => show('compare')}>
      <Icon name="compare" size={18} />
    </button>
    <button class="last" type="button" title="Command palette{keys.binding('palette') ? ` (${display(keys.binding('palette'))})` : ''}" aria-label="Command palette" onclick={openPalette}>
      <Icon name="search" size={18} />
    </button>
    <button
      bind:this={settingsButton}
      type="button"
      aria-pressed={settingsPage.open}
      title="Settings{keys.binding('settings') ? ` (${display(keys.binding('settings'))})` : ''}{updates.waiting ? ' · Update available' : ''}"
      aria-label={updates.waiting ? 'Settings, update available' : 'Settings'}
      onclick={toggleSettings}
    >
      <Icon name="settings" size={18} />
      <!-- A version waits: said by the tooltip and the name of the button too (guidelines, 9.23). -->
      {#if updates.waiting}<span class="dot" aria-hidden="true"></span>{/if}
    </button>
  </nav>

  <!-- The views stay mounted: an SSH session survives a visit to the graph or to the settings. -->
  <main>
    <section class="pane" class:hidden={shown !== 'git'} inert={shown !== 'git'} bind:this={sections.git} use:remember><GitWorkspace active={shown === 'git'} /></section>
    <section class="pane" class:hidden={shown !== 'ssh'} inert={shown !== 'ssh'} bind:this={sections.ssh} use:remember><SshWorkspace active={shown === 'ssh'} {browse} /></section>
    <section class="pane" class:hidden={shown !== 'files'} inert={shown !== 'files'} aria-label="Files" bind:this={sections.files} use:remember
      ><FilesWorkspace /></section
    >
    <section class="pane" class:hidden={shown !== 'compare'} inert={shown !== 'compare'} aria-label="Compare texts" bind:this={sections.compare} use:remember
      ><CompareWorkspace /></section
    >
    <section class="pane" class:hidden={shown !== 'settings'} inert={shown !== 'settings'} aria-label="Settings" bind:this={sections.settings} use:remember
      ><SettingsPage repositories={workspace} /></section
    >
  </main>
</div>

<!-- Layers shared by the whole application. The form of a host opens from the SSH and the Files
     modules (guidelines, 9.21 and 9.24): it stays out of their sections, which are inert when hidden. -->
<HostDialog />
<CommandPalette />
<Dialog />
<ContextMenu />
<Notifications shown={() => sections[shown]} />
<Announcements />

<style>
  .shell {
    display: grid;
    grid-template-columns: 48px minmax(0, 1fr);
    height: 100%;
    /* The window never scrolls: what scrolls is inside the cards. A content a few pixels too tall
       let the page be scrolled by a script, CodeMirror bringing a line into view, and the top of the
       window was cut. `clip`, unlike `hidden`, makes no box that can be scrolled. */
    overflow: clip;
  }
  .rail {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 8px 0;
    background: var(--side);
  }
  .rail button {
    position: relative;
    width: 36px;
    height: 36px;
    border-radius: var(--radius);
    display: grid;
    place-items: center;
    color: var(--muted);
    background: none;
    border: 0;
    cursor: pointer;
    transition:
      background var(--t-fast) var(--ease),
      color var(--t-fast) var(--ease),
      transform var(--t-fast) var(--ease);
  }
  .rail button:hover {
    background: var(--hover-side);
    color: var(--ink);
  }
  .rail .last {
    margin-top: auto;
  }
  .rail button:active {
    transform: scale(0.97);
  }
  .rail button[aria-pressed='true'] {
    background: var(--accent-soft);
    color: var(--accent);
  }
  /* Marker of the active module, which slides along the rail. */
  .rail button::before {
    content: '';
    position: absolute;
    left: -6px;
    top: 9px;
    bottom: 9px;
    width: 3px;
    border-radius: 0 var(--radius-pill) var(--radius-pill) 0;
    background: var(--accent);
    transform: scaleY(0);
    transition: transform var(--t-slow) var(--ease);
  }
  .rail button[aria-pressed='true']::before {
    transform: scaleY(1);
  }
  /* At the top right of the icon, as the badge of a toolbar button (guidelines, 9.2 and 9.23). */
  .dot {
    position: absolute;
    top: 6px;
    right: 6px;
    width: 8px;
    height: 8px;
    border-radius: var(--radius-pill);
    background: var(--accent);
  }
  main {
    position: relative;
    min-width: 0;
    min-height: 0;
  }
  /* The views are stacked and fade into one another. */
  .pane {
    position: absolute;
    inset: 0;
    min-height: 0;
    transition:
      opacity var(--t-med) var(--ease),
      transform var(--t-med) var(--ease),
      visibility 0s;
  }
  .pane.hidden {
    opacity: 0;
    visibility: hidden;
    transform: translateY(6px);
    pointer-events: none;
    transition:
      opacity var(--t-med) var(--ease),
      transform var(--t-med) var(--ease),
      visibility 0s var(--t-med);
  }
</style>
