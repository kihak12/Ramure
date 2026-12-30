// The conflict editor of a repository: the file it has, in the main window or in its own (guidelines,
// 9.26).

import type { EditorSnapshot } from './conflictWindow';
import { openInWindow } from './editorWindow.svelte';
import { placeOf } from './fileLists';
import type { Repo } from './repo.svelte';
import { toasts } from '../ui/toasts.svelte';
import { errorText } from '../ui/errors';
import type { ConflictFile, FileChange, Status } from '../../domain/git/model/types';


export class ConflictEditing {
  /** File open in the conflict editor. */
  file = $state.raw<FileChange | null>(null);
  /** The window of the conflict editor, while it is open: the file it has, and whether choices
   *  are not saved there (guidelines, 9.26, "Its own window"). */
  window = $state.raw<{ label: string; file: string | null; modified: boolean } | null>(null);
  /** Whether choices are not saved in the editor of this window, on `file`: the editor says it. */
  modified = $state(false);
  /** The editor went to its window during this operation: the next files open there too. */
  preferWindow = false;
  /** What the editor carries back from its window, read once as it opens in the main window. */
  restore: EditorSnapshot | null = null;
  /** In the window of the editor, the page decides what follows a file that left the conflicts:
   *  the next file, or the strip that keeps its choices (guidelines, 9.26, "Its ends"). */
  hold = false;
  /** Moves the editor open in the main window to its window: set by the view while it is open. */
  move: (() => void) | null = null;
  /**
   * The row that opened the conflict editor, and its list: closing the editor gives one of them
   * the keyboard back (guidelines, 9.26).
   */
  opener: { element: HTMLElement; list: HTMLElement | null; at: number } | null = null;

  #repo: Repo;

  constructor(repo: Repo) {
    this.#repo = repo;
  }

  /** The file whose choices are not saved, wherever the editor is; null when nothing would be lost
   *  (guidelines, 9.26, "Choices not saved"). */
  get unsaved(): string | null {
    if (this.window) return this.window.modified ? this.window.file : null;
    return this.modified ? (this.file?.path ?? null) : null;
  }

  /** The file open in the editor may have been resolved or discarded in the meantime. */
  follow({ unstaged }: Status) {
    const path = this.file?.path;
    if (path && !this.hold && !unstaged.some((f) => f.kind === 'conflict' && f.path === path)) this.file = null;
  }

  /** Opens a conflicted file in the three-way editor. */
  open(file: FileChange) {
    // The editor is in its window, or went there during this operation: the file opens there.
    if (this.window || this.preferWindow) {
      void openInWindow(this.#repo, file, null);
      return;
    }
    const focused = typeof document === 'undefined' ? null : document.activeElement;
    const list = focused instanceof HTMLElement ? focused.closest<HTMLElement>('ul.files') : null;
    const at = list ? placeOf(focused) : -1;
    this.opener = focused instanceof HTMLElement && focused !== document.body ? { element: focused, list, at } : null;
    this.#repo.diff.close();
    this.file = file;
  }

  /** Versions of a conflicted file: base, both sides, and the file with its markers. */
  read(file: FileChange): Promise<ConflictFile> {
    return this.#repo.git((git) => git.conflict(file.path), true);
  }

  /** Writes the result of the resolution and marks the file as resolved. */
  async save(file: FileChange, content: string) {
    if (!this.#repo.result || this.#repo.busy) return false;
    this.#repo.busy = 'index';
    try {
      this.#repo.applyStatus(await this.#repo.git((git) => git.writeConflict(file.path, content)));
      this.file = null;
      toasts.ok('Conflict resolved', file.path);
      return true;
    } catch (e) {
      toasts.err('Could not save file', errorText(e));
      return false;
    } finally {
      this.#repo.busy = '';
    }
  }
}
