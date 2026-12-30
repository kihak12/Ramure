// The diff open in place of the graph: of a file of the working tree or of a commit, or of a stash. One
// at a time in the tab of a repository.

import { tick } from 'svelte';
import { focusSoon } from '../ui/focus';
import { errorText } from '../ui/errors';
import { besideList, focusCenter, placeOf, rowAt } from './fileLists';
import type { Repo } from './repo.svelte';
import type { Diff, FileChange } from '../../domain/git/model/types';

export interface OpenFile {
  /** `u:path`, `s:path` (working directory), `c:path` (commit) or `stash:n`. */
  key: string;
  title: string;
  subtitle: string;
  /** Selectable lines, to stage or unstage part of the file. */
  selectable: 'stage' | 'unstage' | null;
}

/** What opened a diff: the row, its list and its place in it, and the view of the repository. */
type Opener = { element: HTMLElement; list: HTMLElement | null; at: number; view: Element | null; panel: Element | null };


export class OpenDiff {
  file = $state<OpenFile | null>(null);
  data = $state.raw<Diff | null>(null);
  /** The lines picked in the open diff of the working tree, not staged yet: the commit box says
   *  so, and can stage them (guidelines, 9.14). */
  picked = $state.raw<number[]>([]);
  loading = $state(false);
  error = $state('');

  #repo: Repo;
  #token = 0;

  constructor(repo: Repo) {
    this.#repo = repo;
  }

  /** The lines picked in the open diff: only those to stage concern the commit. */
  pick(lines: number[]) {
    const next = this.file?.selectable === 'stage' ? lines : [];
    if (next.length || this.picked.length) this.picked = next;
  }

  /**
   * The element that opened the diff, a file row most of the time, and the list it is in: closing
   * the diff gives one of them the keyboard back (guidelines, 9.14).
   */
  #opener: Opener | null = null;

  async #show(file: OpenFile, fetch: () => Promise<Diff>) {
    const token = ++this.#token;
    const focused = typeof document === 'undefined' ? null : document.activeElement;
    // A diff opened from another diff keeps its opener; one opened with no focus has none.
    if (focused instanceof HTMLElement && focused !== document.body && !focused.closest('.diff')) {
      const list = focused.closest<HTMLElement>('ul.files, [role="listbox"], [role="tree"]');
      this.#opener = {
        element: focused,
        list,
        at: placeOf(focused),
        view: focused.closest('[data-repo-view]'),
        panel: focused.closest('[data-file-lists]'),
      };
    } else if (!focused || focused === document.body) {
      this.#opener = null;
    }
    if (this.file?.key !== file.key) {
      this.data = null;
      this.picked = [];
    }
    this.file = file;
    // The diff opens on the card of the graph: asking for it brings the card back if it was hidden.
    this.#repo.terminals.setGraph(true);
    this.loading = true;
    this.error = '';
    try {
      const data = await fetch();
      // Read again and the same, as after another file was staged: the diff stays the one shown, with
      // its lines picked and its keyboard cursor (guidelines, 9.14).
      const same = data.text === this.data?.text && data.truncated === this.data.truncated;
      if (token === this.#token && !same) this.data = data;
    } catch (e) {
      if (token === this.#token) {
        this.data = null;
        this.error = errorText(e);
      }
    } finally {
      if (token === this.#token) this.loading = false;
    }
  }

  close() {
    const open = !!this.file;
    const opener = this.#opener;
    this.#opener = null;
    this.#token++;
    this.file = null;
    this.data = null;
    this.picked = [];
    this.error = '';
    this.loading = false;
    if (open && typeof document !== 'undefined') void tick().then(() => this.#giveKeyboardBack(opener));
  }

  /**
   * However the diff closed (Escape, "Close", or by itself when its file left its list), the
   * keyboard it took away goes back: to the row that opened the diff, otherwise to the current
   * row of its list, otherwise to the list of the graph that takes its place (guidelines, 9.14).
   */
  #giveKeyboardBack(opener: Opener | null) {
    // Still in the diff that leaves (its animation keeps it on the page for a moment), on the body
    // after a click, or gone with its file: the keyboard is lost. Elsewhere, it was taken: it stays.
    const now = document.activeElement;
    const leaving = !!now?.closest('.diff') && !this.file;
    if (now && now !== document.body && now.isConnected && !leaving) return;
    if (!opener) return;
    const view = opener.view;
    const usable = (el: Element | null | undefined): el is HTMLElement =>
      el instanceof HTMLElement && el.isConnected && el !== document.body && !el.closest('[inert], [hidden]');
    // The row gone with its file: the row that takes its place in the list; the list left empty,
    // the next list of the changes, as for a key in the list (9.6).
    const instead = rowAt(opener.list, opener.at);
    const emptied = opener.list && !opener.list.isConnected && opener.panel ? besideList(opener.panel, Number(opener.list.dataset.order ?? 0)) : null;
    const target = [opener.element, instead, opener.list?.querySelector('[tabindex="0"]'), emptied, view?.querySelector('.center [role="listbox"]')].find(usable);
    // Nothing found where it was: the graph, or the terminal in its place (11).
    if (target) focusSoon(target);
    else focusCenter(this.#repo.terminals);
  }

  openWork(file: FileChange, staged: boolean) {
    // Partial staging only holds for a modified text file.
    const partial = file.kind === 'modified';
    void this.#show(
      {
        key: `${staged ? 's' : 'u'}:${file.path}`,
        title: file.path,
        subtitle: `${staged ? 'Staged' : 'Unstaged'}${file.oldPath ? ` · renamed from ${file.oldPath}` : ''}`,
        selectable: partial ? (staged ? 'unstage' : 'stage') : null,
      },
      () => this.#repo.git((git) => git.fileDiff(file, staged), true),
    );
  }

  openCommit(file: FileChange) {
    const commit = this.#repo.current;
    if (!commit || commit.wip) return;
    void this.#show(
      {
        key: `c:${file.path}`,
        title: file.path,
        subtitle: `${commit.sha.slice(0, 7)} · ${commit.subject}${file.oldPath ? ` · renamed from ${file.oldPath}` : ''}`,
        selectable: null,
      },
      () => this.#repo.git((git) => git.commitDiff(commit.sha, commit.parents[0] ?? null, file), true),
    );
  }

  openStash(index: number, message: string) {
    void this.#show(
      { key: `stash:${index}`, title: `Stash ${index}`, subtitle: message, selectable: null },
      () => this.#repo.git((git) => git.stashDiff(index), true),
    );
  }

  /** After a change to the index: the open diff follows its file, or closes if the file left its list. */
  follow() {
    const key = this.file?.key;
    if (!key || !this.#repo.status || !(key.startsWith('u:') || key.startsWith('s:'))) return;
    const staged = key.startsWith('s:');
    const path = key.slice(2);
    const file = (staged ? this.#repo.status.staged : this.#repo.status.unstaged).find((f) => f.path === path);
    if (file) this.openWork(file, staged);
    else this.close();
  }
}
