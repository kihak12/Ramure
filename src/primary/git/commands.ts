// Git commands offered in the palette (Ctrl + K): actions on the repository of the current tab,
// branches, tags, open tabs and recent repositories.

import type { Command } from '../app/palette.svelte';
import { abortOperation, cleanUpBlocked, cleanUpBranches, createBranch, forcePush, openRepoFolder, push, stashChanges, switchBranch, switchToRemote } from './actions';
import { bare } from '../../domain/git/model/labels';
import { layout, toggleSide, toggleSides } from './layout.svelte';
import { recallEditor, showEditorWindow } from './editorWindow.svelte';
import { OPERATION } from './repo.svelte';
import { stageAll } from './stageAll';
import { workspace } from './workspace.svelte';
import { prefs, savePrefs } from '../settings/prefs.svelte';
import { ides } from '../settings/ide.svelte';

const plural = (count: number, word: string) => `${count.toLocaleString('en-US')} ${word}${count === 1 ? '' : 's'}`;

/** Why a command cannot run: the first reason that holds (guidelines, 9.1 and 9.12). */
const why = (...reasons: [boolean, string][]) => reasons.find(([holds]) => holds)?.[1];
const BUSY = 'git is working';
const EDITOR = 'the conflict editor is open';

export function gitCommands(): Command[] {
  const tab = workspace.active;
  const repo = tab?.repo;
  const open = !!repo?.result;
  const idle = open && !repo.locked;
  const status = repo?.status ?? null;
  const branch = repo?.branch ?? null;
  const out: Command[] = [];
  const add = (command: Command) => out.push(command);

  if (repo && open) {
    const operation = status?.operation;
    if (operation) {
      const name = OPERATION[operation].toLowerCase();
      add({ id: 'op-continue', group: 'Actions', icon: 'play', title: `Continue ${name}`, disabled: !idle || repo.conflicts.length > 0, hint: why([!idle, BUSY], [repo.conflicts.length > 0, 'conflicts to resolve']), run: () => void repo.operate('continue') });
      add({ id: 'op-abort', group: 'Actions', icon: 'stop', title: `Abort ${name}…`, disabled: !idle, hint: why([!idle, BUSY]), run: () => void abortOperation(repo) });
    }
    // The conflict editor, in its own window or back (guidelines, 9.26, "Its own window"): one
    // shortcut does both, under one id.
    if (repo.editor.file) {
      add({ id: 'conflict-window', group: 'View', icon: 'window', title: 'Open conflict editor in a window', keywords: 'detach separate second screen', run: () => repo.editor.move?.() });
    } else if (repo.editor.window) {
      add({ id: 'conflict-window', group: 'View', icon: 'window', title: 'Bring conflict editor back to main window', keywords: 'attach return', run: () => recallEditor(repo) });
      add({ id: 'conflict-window-show', group: 'View', icon: 'window', title: 'Show conflict editor window', keywords: 'focus bring forward', run: () => void showEditorWindow(repo) });
    }
    add({ id: 'fetch', group: 'Actions', icon: 'fetch', title: 'Fetch', keywords: 'remote download update', hint: why([!idle, BUSY]) ?? 'git fetch --all --prune', disabled: !idle, run: () => void repo.sync('fetch') });
    add({ id: 'pull', group: 'Actions', icon: 'pull', title: 'Pull', keywords: 'remote update', hint: why([!status?.upstream, 'no remote branch'], [!idle, BUSY]) ?? status?.upstream ?? undefined, disabled: !idle || !status?.upstream, run: () => void repo.sync('pull') });
    add({ id: 'push', group: 'Actions', icon: 'push', title: status?.upstream || !branch ? 'Push' : 'Publish branch', keywords: 'push remote upload publish', hint: why([!branch, 'no branch: HEAD is detached'], [repo.unborn, 'no commit yet'], [!idle, BUSY]) ?? (status?.ahead ? `${plural(status.ahead, 'commit')} to push` : undefined), disabled: !idle || !branch || repo.unborn, run: () => void push(repo) });
    add({ id: 'push-force', group: 'Actions', icon: 'push', title: 'Force push…', keywords: 'push force lease', hint: why([!status?.upstream, 'no remote branch'], [repo.unborn, 'no commit yet'], [!idle, BUSY]), disabled: !idle || !status?.upstream || repo.unborn, run: () => void forcePush(repo) });
    const reword = repo.current && !repo.current.wip ? repo.rewording.check(repo.current) : null;
    add({
      id: 'reword',
      group: 'Actions',
      icon: 'pencil',
      title: 'Reword message',
      keywords: 'rename edit change commit message amend',
      disabled: !idle || !reword || !!reword.reason,
      hint: why([!reword, 'select a commit'], [!!reword?.reason, 'cannot be reworded here'], [!idle, BUSY]),
      detail: reword?.reason || undefined,
      run: () => repo.rewording.start(),
    });
    add({ id: 'branch', group: 'Actions', icon: 'branch', title: 'Create branch…', keywords: 'new branch', hint: why([!repo.head, 'no commit yet'], [!idle, BUSY]), disabled: !idle || !repo.head, run: () => repo.head && void createBranch(repo, repo.head.sha, branch ?? 'HEAD') });
    add({ id: 'clean-branches', group: 'Actions', icon: 'trash', title: 'Clean up branches…', keywords: 'delete prune merged gone stale old branches tidy', hint: cleanUpBlocked(repo), disabled: !!cleanUpBlocked(repo), run: () => cleanUpBranches(repo) });
    add({ id: 'wip', group: 'Actions', icon: 'pencil', title: 'Show working changes', keywords: 'stage index wip commit', hint: repo.wipCount ? plural(repo.wipCount, 'file') : 'no working changes', disabled: repo.wipCount === 0, run: () => repo.showWip() });
    add({ id: 'stage-all', group: 'Actions', icon: 'plus', title: 'Stage all', keywords: 'add index', hint: why([!status?.unstaged.length, 'nothing to stage'], [!idle, BUSY]), disabled: !idle || !status?.unstaged.length, run: () => void stageAll(repo, status?.unstaged ?? []) });
    add({ id: 'stash', group: 'Actions', icon: 'stash', title: 'Stash changes…', keywords: 'set aside save', hint: why([repo.unborn, 'no commit yet'], [repo.wipCount === 0, 'nothing to stash'], [!idle, BUSY]), disabled: !idle || repo.wipCount === 0 || repo.unborn, run: () => void stashChanges(repo) });
    add({ id: 'pop', group: 'Actions', icon: 'pop', title: 'Pop latest stash', keywords: 'stash pop apply', hint: why([!repo.refs?.stashes.length, 'no stash'], [!idle, BUSY]), disabled: !idle || !repo.refs?.stashes.length, run: () => void repo.refOp({ op: 'stash-pop', index: 0 }, 'Stash popped', 'Could not pop stash') });
    add({ id: 'reload', group: 'Actions', icon: 'refresh', title: 'Reload repository', hint: why([!idle, BUSY]), disabled: !idle, run: () => void repo.reload() });
    // Undo and redo the last git action (guidelines, 9.28): the title names it.
    const lastDone = repo.steps.done.at(-1);
    const lastUndone = repo.steps.undone.at(-1);
    add({
      id: 'undo',
      group: 'Actions',
      icon: 'step-back',
      title: lastDone ? `Undo ${lastDone.label}` : 'Undo',
      keywords: 'undo back revert take back',
      hint: why([!lastDone, 'nothing to undo'], [!!repo.editor.file, EDITOR], [!idle, BUSY]),
      disabled: !lastDone || !!repo.editor.file || !idle,
      run: () => void repo.undo(),
    });
    add({
      id: 'redo',
      group: 'Actions',
      icon: 'step-forward',
      title: lastUndone ? `Redo ${lastUndone.label}` : 'Redo',
      keywords: 'redo again',
      hint: why([!lastUndone, 'nothing to redo'], [!!repo.editor.file, EDITOR], [!idle, BUSY]),
      disabled: !lastUndone || !!repo.editor.file || !idle,
      run: () => void repo.redo(),
    });
    // The title says what the command will do: it follows the state of the card.
    add({ id: 'toggle-sidebar', group: 'View', icon: 'panel-left', title: layout.sidebarHidden ? 'Show branch list' : 'Hide branch list', keywords: 'panel sidebar collapse', run: () => toggleSide('sidebar') });
    add({ id: 'toggle-detail', group: 'View', icon: 'panel-right', title: layout.detailHidden ? 'Show detail panel' : 'Hide detail panel', keywords: 'panel commit collapse', run: () => toggleSide('detail') });
    // The changed files as a list or as a tree, for every list (guidelines, 9.6).
    const tree = prefs.changesView === 'tree';
    add({ id: 'changes-view', group: 'View', icon: tree ? 'rows' : 'tree', title: tree ? 'Show changed files as a list' : 'Show changed files as a tree', keywords: 'files folders tree list unstaged staged commit', run: () => savePrefs({ changesView: tree ? 'list' : 'tree' }) });
    // The terminal of the repository (guidelines, section 9.20). The shortcut does more than the
    // palette: it also gives the keyboard to the terminal, and hides it if the keyboard is already there.
    const terminals = repo.terminals;
    add({
      id: 'toggle-terminal',
      group: 'View',
      icon: 'terminal',
      title: terminals.shown ? 'Hide terminal' : 'Show terminal',
      keywords: 'console shell command line panel',
      // The editor of a conflict covers the view, terminal included: nothing opens under it.
      disabled: !!repo.editor.file,
      hint: why([!!repo.editor.file, EDITOR]),
      run: () => terminals.toggle(repo.path),
      key: () => terminals.key(repo.path, !!document.activeElement?.closest('[data-terminals]')),
    });
    add({
      id: 'toggle-graph',
      group: 'View',
      icon: 'commit',
      title: terminals.alone ? 'Show commit graph' : 'Hide commit graph',
      keywords: 'terminal full height history',
      // The center is never empty: the graph only hides in front of the terminal.
      hint: why([!!repo.editor.file, EDITOR], [!terminals.shown, 'the terminal must be shown']),
      disabled: !terminals.shown || !!repo.editor.file,
      run: () => terminals.toggleGraph(),
    });
    add({ id: 'terminal-repo', group: 'View', icon: 'laptop', title: 'New terminal in this repository', keywords: 'console shell command line', hint: why([!!repo.editor.file, EDITOR]), disabled: !!repo.editor.file, run: () => terminals.open(repo.path) });
    add({ id: 'toggle-sides', group: 'View', icon: 'panels', title: layout.sidebarHidden && layout.detailHidden ? 'Show side panels' : 'Hide side panels', keywords: 'graph full width collapse', run: toggleSides });
  }
  add({ id: 'open', group: 'Actions', icon: 'folder', title: 'Open repository…', run: () => void workspace.pick() });
  if (repo && open) add({ id: 'open-folder', group: 'Actions', icon: 'folder', title: 'Open repository folder', keywords: 'file manager explorer files show reveal', run: () => void openRepoFolder(repo) });
  // The IDEs (guidelines, 9.7): the one a click opens, under its shortcut, then each one found,
  // shown in the tab row or not. Opening an IDE changes nothing in git: never disabled by it.
  if (repo && open) {
    const current = ides.preferred;
    add({
      id: 'open-ide',
      group: 'Actions',
      icon: 'code',
      title: current ? 'Open in the IDE' : 'Open in an IDE',
      hint: current ? current.name : 'no IDE found',
      disabled: !current,
      keywords: 'ide editor code project',
      run: () => current && void ides.open(current, repo.path),
    });
    for (const ide of ides.all) {
      add({ id: `open-ide-${ide.id}`, group: 'Actions', icon: 'code', title: `Open in ${ide.name}`, keywords: `ide editor code project ${ide.short}`, run: () => void ides.open(ide, repo.path) });
    }
  }
  add({ id: 'clone', group: 'Actions', icon: 'cloud', title: 'Clone repository…', keywords: 'clone', run: () => (workspace.cloning = true) });
  add({ id: 'init', group: 'Actions', icon: 'plus', title: 'Initialize repository…', keywords: 'init new create', run: () => void workspace.init() });
  add({ id: 'tab-new', group: 'Actions', icon: 'plus', title: 'New tab', run: () => workspace.newTab() });
  if (tab) add({ id: 'tab-close', group: 'Actions', icon: 'x', title: 'Close tab', run: () => workspace.closeTab(tab.id) });
  if (workspace.tabs.length > 1) {
    add({ id: 'tab-next', group: 'Actions', icon: 'chevron', title: 'Next tab', run: () => workspace.cycle(1) });
    add({ id: 'tab-prev', group: 'Actions', icon: 'chevron', title: 'Previous tab', run: () => workspace.cycle(-1) });
  }

  if (repo && open && repo.refs) {
    const locals = new Set(repo.refs.branches.map((b) => b.name));
    for (const b of repo.refs.branches) {
      add({
        id: `branch:${b.name}`,
        group: 'Branches',
        icon: b.current ? 'check' : 'branch',
        title: b.current ? `${b.name} (current branch)` : `Switch to ${b.name}`,
        keywords: 'checkout switch',
        hint: (!b.current && why([!idle, BUSY])) || [b.ahead ? `↑ ${b.ahead}` : '', b.behind ? `↓ ${b.behind}` : ''].filter(Boolean).join('  ') || undefined,
        disabled: b.current || !idle,
        run: () => void switchBranch(repo, b.name),
      });
    }
    for (const r of repo.refs.remotes) {
      // A remote branch that already has its local branch is covered by it.
      if (locals.has(bare(r.name))) continue;
      add({
        id: `remote:${r.name}`,
        group: 'Branches',
        icon: 'cloud',
        title: `Switch to ${r.name}`,
        keywords: 'checkout switch remote',
        hint: why([!idle, BUSY]) ?? (repo.refs.branches.some((b) => b.name === bare(r.name)) ? 'updates the local branch' : 'creates the local branch'),
        disabled: !idle,
        run: () => void switchToRemote(repo, r.name),
      });
    }
    for (const t of [...repo.refs.tags].reverse()) {
      add({ id: `tag:${t.name}`, group: 'Tags', icon: 'tag', title: `Go to tag ${t.name}`, run: () => repo.selectSha(t.sha) });
    }
  }

  for (const other of workspace.tabs) {
    if (other === tab || !other.repo.path) continue;
    add({ id: `tab:${other.id}`, group: 'Tabs', icon: 'branch', title: `Go to tab ${workspace.title(other)}`, hint: other.repo.path, run: () => workspace.activate(other.id) });
  }
  const opened = new Set(workspace.tabs.map((t) => t.repo.path));
  for (const recent of workspace.recents) {
    if (opened.has(recent.path)) continue;
    add({ id: `recent:${recent.path}`, group: 'Recent repositories', icon: 'folder', title: `Open ${recent.name}`, hint: recent.path, run: () => void workspace.openPath(recent.path) });
  }
  return out;
}
