<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import Icon, { type IconName } from '../ui/Icon.svelte';
  import { focusBack, focusLost } from '../ui/focus';
  import FileIcon from '../ui/FileIcon.svelte';
  import { BRING_ROW, besideList, scroller, type BringRow } from './fileLists';
  import { above, drawnPlaces, listRows, rowKey, treeRows, type TreeRow } from '../../domain/git/model/fileTree';
  import type { ChangeKind, FileChange } from '../../domain/git/model/types';

  interface Action {
    label: string;
    /** Icon of the button; `label` stays the accessible name. */
    icon: IconName;
    /** What the keyboard waits for before giving the row that takes its place the focus. */
    run: (file: FileChange) => unknown;
    /** The same on every file of a folder, in a tree (guidelines, 9.6); without it, a folder row
     *  does not offer the action. `folder`: its path. */
    runAll?: (files: FileChange[], folder: string) => unknown;
    /** The tooltip of the action on a folder: what it takes, "Stage 5 files in src/lib/git". */
    folderTitle?: (files: FileChange[], folder: string) => string;
    danger?: boolean;
    /** The key that runs it on the current row, from the keyboard (guidelines, 9.6). */
    key?: 'Space' | 'Delete';
    /** Why it cannot run on `file`, said in its tooltip; null when it can (guidelines, 9.1). */
    unavailable?: (file: FileChange) => string | null;
  }

  let {
    files,
    partial = null,
    active = null,
    actions = [],
    disabled = false,
    order,
    tree = false,
    folded,
    onopen,
    onemptied,
  }: {
    files: FileChange[];
    /** Paths of the files that are only partly staged. */
    partial?: Set<string> | null;
    /** Path of the file whose diff is open. */
    active?: string | null;
    actions?: Action[];
    disabled?: boolean;
    /** Its place among the lists of the changes, in the order of the screen (./fileLists.ts). */
    order?: number;
    /** The files as a tree, under their folders (guidelines, 9.6). */
    tree?: boolean;
    /** The folded folders, kept by whoever outlives the list; its own otherwise. */
    folded?: SvelteSet<string>;
    onopen: (file: FileChange) => void;
    /** An action left this list empty, and the others: whoever holds them gives the keyboard. */
    onemptied?: () => void;
  } = $props();

  const LETTER: Record<ChangeKind, string> = {
    added: 'A',
    modified: 'M',
    deleted: 'D',
    renamed: 'R',
    copied: 'C',
    typechange: 'T',
    untracked: 'U',
    conflict: '!',
  };
  const WORD: Record<ChangeKind, string> = {
    added: 'Added',
    modified: 'Modified',
    deleted: 'Deleted',
    renamed: 'Renamed',
    copied: 'Copied',
    typechange: 'Type changed',
    untracked: 'Untracked',
    conflict: 'Conflict',
  };

  const numFmt = new Intl.NumberFormat('en-US');
  /** "+12 −3", without the side that is zero; "binary" for a binary file (guidelines, 9.6). */
  function counted(lines: NonNullable<FileChange['lines']>) {
    if (lines.binary) return 'binary';
    const parts = [];
    if (lines.added) parts.push(`+${numFmt.format(lines.added)}`);
    if (lines.removed) parts.push(`−${numFmt.format(lines.removed)}`);
    return parts.join(' ');
  }
  const plural = (n: number) => (n === 1 ? '1 file' : `${numFmt.format(n)} files`);

  // --- The rows: the files as a list, or under their folders (guidelines, 9.6) -----------------

  const own = new SvelteSet<string>();
  const folds = $derived(folded ?? own);
  const built = $derived(tree ? treeRows(files, folds) : { rows: listRows(files), folders: new Set<string>() });
  const rows = $derived(built.rows);

  // A folder that left the list loses its fold: when it comes back, it opens unfolded (9.6).
  $effect(() => {
    // As a list, nothing is folded: the folds wait for the tree (9.6).
    if (!tree) return;
    const folders = built.folders;
    untrack(() => {
      for (const path of [...folds]) if (!folders.has(path)) folds.delete(path);
    });
  });
  // A diff opened on a file unfolds its folders: its row is in view (9.6). Only when it opens: a
  // turn through the list keeps the folds, a folded folder taking the selection of the file.
  $effect(() => {
    const path = active;
    if (!path || !untrack(() => tree)) return;
    untrack(() => {
      for (const folder of above(path, folds)) folds.delete(folder);
    });
  });

  /** The folder folded over the file whose diff is open takes its selection (9.6). */
  const holdsActive = (row: TreeRow<FileChange>) => row.kind === 'folder' && !row.open && !!active?.startsWith(`${row.path}/`);
  const isActive = (row: TreeRow<FileChange>) => (row.kind === 'file' ? row.file.path === active : holdsActive(row));

  function toggle(path: string) {
    if (folds.has(path)) folds.delete(path);
    else folds.add(path);
  }

  // The list is one stop of the tab order: the arrows go through its rows (guidelines, 9.6).
  let listEl = $state<HTMLUListElement>();
  let current = $state<string | null>(null);
  /** Where each row is, by its key. */
  const places = $derived(new Map(rows.map((row, at) => [rowKey(row), at])));
  /** The row whose diff is open, or the folder folded over it. */
  const activeAt = $derived(rows.findIndex(isActive));
  /** The row the list gives the keyboard to: the current one, else the one whose diff is open,
   *  else the first. */
  const focusAt = $derived.by(() => {
    const at = current === null ? undefined : places.get(current);
    if (at !== undefined) return at;
    return activeAt >= 0 ? activeAt : rows.length ? 0 : -1;
  });
  const focusable = $derived(focusAt >= 0 ? rowKey(rows[focusAt]) : null);

  // --- The rows drawn: those in view, the current one and the one whose diff is open ----------
  // A commit can change 50,000 files: drawing a row for each would take minutes and hold the
  // window (#353). Each row is 24 px high (9.6), at its place in a list as high as all of them.

  /** Rows drawn above and below the view, so that a scroll finds them ready. */
  const MARGIN = 20;
  /** The height of a row, measured: 24 px, more if the text is larger. */
  let rowHeight = $state(24);
  /** The rows in view, from `first` to before `last`, margins included. */
  let view = $state({ first: 0, last: 2 * MARGIN });
  /** The area that scrolls the list; none when the page does. */
  let area: HTMLElement | null = null;

  /** Reads which rows are in view, in the area that scrolls the list. */
  function measure() {
    if (!listEl) return;
    const height = listEl.querySelector('li')?.getBoundingClientRect().height;
    if (height && height !== rowHeight) rowHeight = height;
    const top = listEl.getBoundingClientRect().top;
    const box = area?.getBoundingClientRect() ?? { top: 0, bottom: window.innerHeight };
    const first = Math.max(0, Math.floor((box.top - top) / rowHeight) - MARGIN);
    const last = Math.max(first, Math.ceil((box.bottom - top) / rowHeight) + MARGIN);
    if (first !== view.first || last !== view.last) view = { first, last };
  }

  // The view follows the scroll of the area, its size, and what moves the list in it.
  $effect(() => {
    const list = listEl;
    if (!list) return;
    area = scroller(list);
    const scrolled: EventTarget = area ?? window;
    const observer = new ResizeObserver(() => measure());
    observer.observe(list);
    if (area) {
      observer.observe(area);
      for (const child of area.children) observer.observe(child);
    }
    scrolled.addEventListener('scroll', measure, { passive: true });
    window.addEventListener('resize', measure);
    list.addEventListener(BRING_ROW, bring);
    return () => {
      observer.disconnect();
      scrolled.removeEventListener('scroll', measure);
      window.removeEventListener('resize', measure);
      list.removeEventListener(BRING_ROW, bring);
    };
  });

  /** A row asked for from outside (./fileLists.ts, `bringRow`) becomes the current one, its
   *  folders unfolded: it is drawn wherever it is. */
  function bring(event: Event) {
    const { detail } = event as BringRow;
    const path = detail.path;
    // Another list's file: its folds stay as they are.
    if (path !== null && !files.some((f) => f.path === path)) return;
    if (path !== null && tree) for (const folder of above(path, folds)) folds.delete(folder);
    const key = path === null ? (rows[0] ? rowKey(rows[0]) : null) : `f:${path}`;
    if (key === null || !places.has(key)) return;
    current = key;
    detail.found = true;
  }

  /** The rows drawn, in order: those in view, and the current row and the row whose diff is open
   *  wherever they are, so that the keyboard and a diff closed find them. */
  const drawn = $derived(drawnPlaces(view.first, view.last, rows.length, [focusAt, activeAt]).map((at) => ({ row: rows[at], at })));

  /** A key moves the current row: its ring shows, even after a click, which WebKit would not do. */
  async function focusRow(index: number) {
    const at = Math.max(0, Math.min(rows.length - 1, index));
    if (!rows[at]) return;
    // The current row is drawn wherever it is: it comes before it takes the focus.
    current = rowKey(rows[at]);
    await tick();
    // With its ring after a key, without it after a click (11).
    focusBack(listEl?.querySelector<HTMLElement>(`li[data-at="${at}"] > button.open`));
  }

  /** The rows a page holds: Page Up and Page Down go by it, the current row in view (9.6). */
  function page() {
    return Math.max(1, Math.floor((area?.clientHeight ?? window.innerHeight) / rowHeight) - 1);
  }

  /**
   * Runs the action of a key or of a button, then gives the keyboard back if the file took it away
   * when it left the list: to the row that takes its place, or, the list being empty, to the next
   * list of the panel, or the previous one; none left, `onemptied` (guidelines, 9.6). On a folder,
   * on its files.
   */
  async function runKey(action: Action, row: TreeRow<FileChange>, at: number) {
    const scope = listEl?.closest<HTMLElement>('[data-file-lists]');
    running = true;
    try {
      await (row.kind === 'folder' ? action.runAll?.(row.files, row.path) : action.run(row.file));
    } finally {
      running = false;
    }
    await tick();
    if (!focusLost()) return;
    // The list in conflict left empty slides away: still on the page, it can no longer be reached.
    const stays = !!listEl?.isConnected && !listEl.closest('[inert]');
    if (stays && rows.length) return focusRow(Math.min(at, rows.length - 1));
    const beside = besideList(scope, order ?? 0);
    if (beside) focusBack(beside);
    else onemptied?.();
  }
  let running = false;

  /** The actions a row offers: on a folder, those that act on all its files. */
  const actionsOf = (row: TreeRow<FileChange>) => (row.kind === 'folder' ? actions.filter((a) => a.runAll) : actions);

  /**
   * ↑ ↓ Home End Page Up Page Down move; in a tree, → and ← unfold, fold, and go in and out of a
   * folder; Space and Delete run the action that has that key, the keyboard staying in the list.
   */
  function onRowKey(e: KeyboardEvent, row: TreeRow<FileChange>, at: number) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      focusRow(at + (e.key === 'ArrowDown' ? 1 : -1));
      return;
    }
    if (e.key === 'Home' || e.key === 'End') {
      e.preventDefault();
      focusRow(e.key === 'Home' ? 0 : rows.length - 1);
      return;
    }
    if (e.key === 'PageDown' || e.key === 'PageUp') {
      e.preventDefault();
      focusRow(at + (e.key === 'PageDown' ? page() : -page()));
      return;
    }
    if (tree && e.key === 'ArrowRight') {
      e.preventDefault();
      if (row.kind !== 'folder') return;
      if (!row.open) toggle(row.path);
      else focusRow(at + 1);
      return;
    }
    if (tree && e.key === 'ArrowLeft') {
      e.preventDefault();
      if (row.kind === 'folder' && row.open) return toggle(row.path);
      // Up to its folder: the nearest folder above, one level up.
      for (let i = at - 1; i >= 0; i--) {
        if (rows[i].kind === 'folder' && rows[i].depth === row.depth - 1) return focusRow(i);
      }
      return;
    }
    const key = e.key === ' ' ? 'Space' : e.key === 'Delete' ? 'Delete' : null;
    const action = key && actionsOf(row).find((a) => a.key === key);
    // Where no action has the key, Space opens the row, or folds a folder, as on any button.
    if (!action) return;
    e.preventDefault();
    // While the changes are being written, the key does nothing: it neither runs twice nor opens.
    if (disabled || running || e.repeat || (row.kind === 'file' && action.unavailable?.(row.file))) return;
    void runKey(action, row, at);
  }

  function split(path: string) {
    const cut = path.lastIndexOf('/');
    return cut < 0 ? { dir: '', name: path } : { dir: path.slice(0, cut + 1), name: path.slice(cut + 1) };
  }

  /** What a folder row says on hover: its path, its files, and in a commit the lines they change. */
  function folderTitle(row: Extract<TreeRow<FileChange>, { kind: 'folder' }>) {
    const lines = row.files.filter((f) => f.lines && !f.lines.binary);
    const sum = lines.length
      ? counted({ added: lines.reduce((n, f) => n + (f.lines?.added ?? 0), 0), removed: lines.reduce((n, f) => n + (f.lines?.removed ?? 0), 0), binary: false })
      : '';
    return [row.path, plural(row.files.length), sum].filter(Boolean).join(' · ');
  }
</script>

<!-- `data-count` and `data-at`: the place of a row among all of them, drawn or not (./fileLists.ts). -->
<ul class="files" class:tree data-order={order} data-count={rows.length} bind:this={listEl} style:height="{rows.length * rowHeight}px">
  {#each drawn as { row, at } (rowKey(row))}
    {@const key = rowKey(row)}
    {#if row.kind === 'folder'}
      <li
        class="folder"
        class:active={holdsActive(row)}
        data-at={at}
        aria-posinset={at + 1}
        aria-setsize={rows.length}
        style:--depth={row.depth}
        style:top="{at * rowHeight}px"
      >
        <!-- A folder: a click, Enter or Space folds or unfolds it (guidelines, 9.6). -->
        <button
          class="open"
          type="button"
          tabindex={key === focusable ? 0 : -1}
          aria-expanded={row.open}
          aria-current={holdsActive(row) ? 'true' : undefined}
          aria-label="{row.path}, {plural(row.files.length)}"
          onclick={(e) => {
            (e.currentTarget as HTMLElement).focus({ preventScroll: true });
            current = key;
            toggle(row.path);
          }}
          onfocus={() => (current = key)}
          onkeydown={(e) => onRowKey(e, row, at)}
          title={folderTitle(row)}
        >
          <span class="caret" class:unfolded={row.open}><Icon name="chevron" size={14} /></span>
          <span class="glyph"><Icon name="folder" size={14} /></span>
          <span class="path"><span class="dir">{row.name}{'\u200e'}</span></span>
          <span class="count">{numFmt.format(row.files.length)}</span>
        </button>
        {#each actionsOf(row) as action (action.label)}
          {@const what = action.folderTitle?.(row.files, row.path) ?? action.label}
          <button
            class="act"
            class:danger={action.danger}
            type="button"
            tabindex={action.key || key !== focusable ? -1 : 0}
            title={action.key ? `${what} (${action.key})` : what}
            aria-label="{action.label}: {row.path}"
            {disabled}
            onclick={() => void runKey(action, row, at)}><Icon name={action.icon} size={14} /></button
          >
        {/each}
      </li>
    {:else}
      {@const file = row.file}
      {@const parts = tree ? { dir: '', name: row.name } : split(file.path)}
      <li
        class:active={file.path === active}
        data-at={at}
        aria-posinset={at + 1}
        aria-setsize={rows.length}
        style:--depth={row.depth}
        style:top="{at * rowHeight}px"
      >
        <button
          class="open"
          type="button"
          tabindex={key === focusable ? 0 : -1}
          aria-current={file.path === active ? 'true' : undefined}
          onclick={(e) => {
            // A click makes the row current and gives the list the keyboard, with no ring, as in the
            // other lists (9.6): WebKit does not focus a button it clicks.
            (e.currentTarget as HTMLElement).focus({ preventScroll: true });
            onopen(file);
          }}
          onfocus={() => (current = key)}
          onkeydown={(e) => onRowKey(e, row, at)}
          title={file.oldPath ? `${file.oldPath} → ${file.path}` : file.path}
        >
          <span class="kind k-{file.kind}" title={WORD[file.kind]} aria-label={WORD[file.kind]}>{LETTER[file.kind]}</span>
          <FileIcon name={file.path} />
          <span class="path"><span class="dir">{parts.dir}{parts.dir ? '\u200e' : ''}</span><span class="name">{parts.name}</span></span>
          {#if partial?.has(file.path)}
            <span class="part" title="Only some of the changes in this file are staged">partly</span>
          {/if}
          {#if file.lines}
            {@const count = counted(file.lines)}
            {#if count}<span class="lines">{count}</span>{/if}
          {/if}
        </button>
        {#each actions as action (action.label)}
          <button
            class="act"
            class:danger={action.danger}
            type="button"
            tabindex={action.key || key !== focusable ? -1 : 0}
            title={action.unavailable?.(file) ?? (action.key ? `${action.label} (${action.key})` : action.label)}
            aria-label="{action.label}: {file.path}"
            disabled={disabled || !!action.unavailable?.(file)}
            onclick={() => void runKey(action, row, at)}><Icon name={action.icon} size={14} /></button
          >
        {/each}
      </li>
    {/if}
  {/each}
</ul>

<style>
  /* Only the rows in view are drawn, each at its place: the list is as high as all of them. */
  .files {
    position: relative;
    list-style: none;
    margin: 0;
    padding: 0;
    width: 100%;
  }
  li {
    position: absolute;
    left: 0;
    right: 0;
    display: flex;
    align-items: center;
    border-radius: var(--radius);
    min-width: 0;
    transition: background var(--t-fast) var(--ease);
  }
  /* The background follows the pointer, and the keyboard focus: a click leaves no hover behind (guidelines, 9.6). */
  li:hover,
  li:has(:focus-visible),
  li:has(.open:global(.focus-ring)) {
    background: var(--hover);
  }
  /* The row whose diff is open keeps its selection whatever the focus (9.6). */
  li.active,
  li.active:has(:focus-visible),
  li.active:has(.open:global(.focus-ring)) {
    background: var(--sel);
  }

  /* The row of the keyboard: an inner ring on the whole row, its buttons included, never cut by
     the list that scrolls (guidelines, 9.6). */
  .open:focus-visible,
  .open:global(.focus-ring) {
    outline: none;
  }
  li:has(.open:focus-visible),
  li:has(.open:global(.focus-ring)) {
    box-shadow: inset 0 0 0 1.5px var(--accent);
  }
  .open {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 24px;
    padding: 2px 6px;
    border: 0;
    background: none;
    cursor: pointer;
    text-align: left;
  }
  /* In a tree, a level is indented by 20 px, the chevron and its gap: the letter of a file sits
     under the icon of its folder (a derived value, guidelines, 9.6). */
  .tree .open {
    padding-left: calc(6px + var(--depth, 0) * 20px);
  }
  /* The chevron of a folder, turned down when it is open, as in the branch list (9.6). */
  .caret {
    flex: none;
    display: grid;
    color: var(--muted);
    transition: transform var(--t-med) var(--ease);
  }
  .caret.unfolded {
    transform: rotate(90deg);
  }
  .glyph {
    flex: none;
    display: grid;
    color: var(--muted);
  }
  /* The count of the files of a folder, at the right, as the counts of lines (9.6). */
  .count {
    flex: none;
    margin-left: auto;
    padding-left: 6px;
    color: var(--muted);
    font-size: var(--fs-small);
    font-variant-numeric: tabular-nums;
  }
  .kind {
    flex: none;
    width: 16px;
    height: 16px;
    border-radius: var(--radius-xs);
    display: grid;
    place-items: center;
    font-size: var(--fs-micro);
    font-weight: var(--fw-strong);
    font-family: var(--f-mono);
    /* The letter is halfway between its color and --ink, so that it reads on its tint on a row at
       rest, hovered or selected (guidelines, 2.7). */
    color: color-mix(in srgb, var(--c) 50%, var(--ink));
    background: color-mix(in srgb, var(--c) var(--tint-letter), transparent);
    --c: var(--warn);
  }
  .k-added,
  .k-untracked {
    --c: var(--ok);
  }
  .k-deleted,
  .k-conflict {
    --c: var(--bad);
  }
  .k-renamed,
  .k-copied {
    --c: var(--accent);
  }
  /* The name of the file stays visible: the folder is what gets cut, from the left. */
  .path {
    display: flex;
    min-width: 0;
    white-space: nowrap;
  }
  .dir {
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    direction: rtl;
    flex-shrink: 1;
    min-width: 0;
  }
  .name {
    flex: none;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .part {
    flex: none;
    color: var(--muted);
    font-size: var(--fs-small);
  }
  /* At the right of the row: the folder is cut before them (guidelines, 9.6). */
  .lines {
    flex: none;
    margin-left: auto;
    padding-left: 6px;
    color: var(--muted);
    font-size: var(--fs-small);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .act {
    flex: none;
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    margin-right: 2px;
    border: 1px solid transparent;
    border-radius: var(--radius-s);
    background: none;
    color: var(--muted);
    cursor: pointer;
    opacity: 0;
    transition:
      opacity var(--t-fast) var(--ease),
      background var(--t-fast) var(--ease),
      transform var(--t-fast) var(--ease);
  }
  /* The list scrolls and would cut a ring drawn around the button: it is drawn inside (11). */
  .act:focus-visible {
    outline-offset: -2px;
  }
  .act:active:not(:disabled) {
    transform: scale(0.97);
  }
  li:hover .act,
  li:has(:focus-visible) .act,
  li:has(.open:global(.focus-ring)) .act {
    opacity: 1;
  }
  .act:hover:not(:disabled) {
    border-color: var(--line);
    background: var(--panel);
    color: var(--ink);
  }
  .act.danger:hover:not(:disabled) {
    color: var(--bad);
  }
  li:hover .act:disabled,
  li:has(:focus-visible) .act:disabled,
  li:has(.open:global(.focus-ring)) .act:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
</style>
