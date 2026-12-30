// The conflict editor of a repository: the file it has, in the main window or in its own (guidelines,
// 9.26).

import type { EditorSnapshot } from './conflictWindow';
import { openInWindow } from './editorWindow.svelte';
import type { Repo } from './repo.svelte';
import { toasts } from '../ui/toasts.svelte';
import { errorText } from '../ui/errors';
import { anotherConflict } from '../../domain/git/model/conflicts';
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
  /** A question named the choices not saved, and the user gave them up: they are lost without a word
   *  more (guidelines, 9.26, "Another conflict in the same file"). */
  lossAccepted = false;
  /** The versions that the editor of this window shows of `file`; null until they are read. */
  #shown: string | null = null;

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

  /** The file open in the editor may have been resolved or discarded in the meantime, or be in
   *  conflict for another commit. */
  follow(status: Status) {
    const path = this.file?.path;
    if (!path) return;
    const another = this.#shown === null ? null : anotherConflict(status, path, this.#shown);
    if (another) this.#openAnother(another, this.modified && !this.lossAccepted);
    else if (!this.hold && !status.unstaged.some((f) => f.kind === 'conflict' && f.path === path)) this.file = null;
  }

  /** Opens the conflict that another commit has in the same file, with nothing of the one before.
   *  `say`: choices are lost that no question named. */
  #openAnother(file: FileChange, say: boolean) {
    this.#shown = null;
    this.file = file;
    if (say) this.sayLost(file.path);
  }

  /** Says that choices not saved were for a conflict that the file no longer has. */
  sayLost(path: string) {
    toasts.warn(`Another conflict in ${path}`, 'The editor shows it now. The choices not saved were for the one before and are lost.');
  }

  /** Opens a conflicted file in the three-way editor. */
  open(file: FileChange) {
    // The editor is in its window, or went there during this operation: the file opens there.
    if (this.window || this.preferWindow) {
      void openInWindow(this.#repo, file, null);
      return;
    }
    this.#repo.diff.close();
    this.file = file;
  }

  /** Versions of a conflicted file: base, both sides, and the file with its markers. */
  async read(file: FileChange): Promise<ConflictFile> {
    this.#shown = null;
    this.lossAccepted = false;
    const read = await this.#repo.git((git) => git.conflict(file.path), true);
    if (this.file === file) this.#shown = read.versions;
    return read;
  }

  /** Writes the result of the resolution and marks the file as resolved. `versions`: those the
   *  result was made from. */
  async save(file: FileChange, content: string, versions: string) {
    if (!this.#repo.result || this.#repo.busy) return false;
    this.#repo.busy = 'index';
    try {
      this.#repo.applyStatus(await this.#repo.git((git) => git.writeConflict(file.path, content, versions)));
      this.file = null;
      toasts.ok('Conflict resolved', file.path);
      return true;
    } catch (e) {
      if (!(await this.#wentOn(file.path, versions))) toasts.err('Could not save file', errorText(e));
      return false;
    } finally {
      this.#repo.busy = '';
    }
  }

  /** A save was refused: when the file is in conflict for another commit, that conflict opens. */
  async #wentOn(path: string, versions: string) {
    try {
      const status = await this.#repo.git((git) => git.status(), true);
      const another = anotherConflict(status, path, versions);
      if (!another) return false;
      this.#openAnother(another, true);
      this.#repo.applyStatus(status);
      return true;
    } catch {
      return false; // the reason of the refusal is the one to say
    }
  }
}
