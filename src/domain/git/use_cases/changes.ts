// What changes a repository, and what an undo takes back of it.
import type { Clock } from '../../shared/ports/secondary';
import type { OpenRepository } from '../model/repository';
import type { DeletedBranch, FileChange, FileSnap, HistoryOp, PullMode, RefOp, SyncAction } from '../model/types';
import { add, branchesDeleted, clear, discarded, moved, refChanged, undoable, wasReset } from '../model/undo.ts';
import type { ChangeRepository, Rejection } from '../ports/primary';
import type { GitCore } from '../ports/secondary';
import { Asking } from './asking.ts';

const text = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** Why the remote rejected a push: git says so in English (src-tauri/src/secondary/git_cli/remotes.rs,
 *  `push`). */
function rejection(why: string): Rejection | null {
  if (/\(fetch first\)/.test(why)) return 'unfetched';
  return /\(non-fast-forward\)/.test(why) ? 'diverged' : null;
}

export class Changes implements ChangeRepository {
  #git: GitCore;
  #asking: Asking;
  #clock: Clock;

  constructor(git: GitCore, clock: Clock) {
    this.#git = git;
    this.#asking = new Asking(git);
    this.#clock = clock;
  }

  // --- The index and the commit

  stage(tab: OpenRepository, files: FileChange[]) {
    return this.#asking.answer(tab, (git) => git.stage(files.map((f) => f.path)));
  }

  /** Unstaging a rename concerns both its paths. */
  unstage(tab: OpenRepository, files: FileChange[]) {
    return this.#asking.answer(tab, (git) => git.unstage(files.flatMap((f) => (f.oldPath ? [f.oldPath, f.path] : [f.path]))));
  }

  async discard(tab: OpenRepository, files: FileChange[]) {
    const tracked = files.filter((f) => f.kind !== 'untracked').map((f) => f.path);
    const untracked = files.filter((f) => f.kind === 'untracked').map((f) => f.path);
    // No discard without its copy: the dialog said that Undo brings the changes back (9.28).
    let snaps: FileSnap[];
    try {
      snaps = await this.#asking.answer(tab, (git) => git.snapshot(tracked, untracked), true);
    } catch (e) {
      return { refused: text(e) };
    }
    const status = await this.#asking.answer(tab, (git) => git.discard(tracked, untracked));
    add(tab.steps, discarded(files, snaps));
    return { status };
  }

  async commit(tab: OpenRepository, message: string, amend: boolean) {
    const before = await this.#asking.mark(tab);
    await this.#asking.answer(tab, (git) => git.commit(message, amend));
    // The first commit is not undone, and moves the branch: what came before no longer applies (9.28).
    if (!before.head) return clear(tab.steps);
    add(tab.steps, moved(amend ? 'amend' : 'commit', message, before, await this.#asking.mark(tab)));
  }

  // --- The remotes

  async sync(tab: OpenRepository, action: SyncAction, pullMode: PullMode) {
    try {
      const outcome = await this.#asking.answer(tab, (git) => git.sync(action, pullMode));
      if (action === 'fetch') tab.lastFetch = { at: this.#clock.now(), ok: true };
      if (action === 'pull') clear(tab.steps);
      return outcome;
    } catch (e) {
      if (action === 'fetch') tab.lastFetch = { at: this.#clock.now(), ok: false };
      const rejected = action === 'push' ? rejection(text(e)) : null;
      if (rejected) return { rejected };
      throw e;
    }
  }

  #due(tab: OpenRepository, every: number) {
    if (!every || !tab.folder || !tab.refs?.remoteNames.length) return false;
    return this.#clock.now() - (tab.lastFetch?.at ?? 0) >= every * 60_000;
  }

  async fetchIsDue(tab: OpenRepository, every: number) {
    const { folder } = tab;
    if (!this.#due(tab, every)) return false;
    // git is read again: the time of `.git/FETCH_HEAD`, which a fetch made outside Ramure writes too.
    const last = await this.#git.at(folder).lastFetch().catch(() => null);
    if (tab.folder !== folder) return false;
    // The status bar says it, failed or not, and the next check counts from it.
    if (last && (!tab.lastFetch || last.at > tab.lastFetch.at)) tab.lastFetch = last;
    return this.#due(tab, every);
  }

  async fetchQuietly(tab: OpenRepository) {
    try {
      const { output } = await this.#asking.answer(tab, (git) => git.sync('fetch'), true);
      tab.lastFetch = { at: this.#clock.now(), ok: true };
      return output !== '';
    } catch {
      tab.lastFetch = { at: this.#clock.now(), ok: false };
      return false;
    }
  }

  // --- The references and the history

  async changeRefs(tab: OpenRepository, op: RefOp) {
    if (!undoable(op)) return this.#asking.answer(tab, (git) => git.refOp(op));
    const before = await this.#asking.mark(tab, { name: op.op === 'branch-delete' ? op.name : undefined });
    const hadLocal = op.op !== 'switch-remote' || !!tab.refs?.branches.some((b) => b.name === op.name.slice(op.name.indexOf('/') + 1));
    const output = await this.#asking.answer(tab, (git) => git.refOp(op));
    const after = await this.#asking.mark(tab, { name: op.op === 'branch-create' ? op.name : undefined });
    add(tab.steps, refChanged(op, before, after, hadLocal));
    return output;
  }

  async deleteBranches(tab: OpenRepository, branches: DeletedBranch[]) {
    const cleaned = await this.#asking.answer(tab, (git) => git.deleteBranches(branches));
    add(tab.steps, branchesDeleted(cleaned.deleted));
    return cleaned;
  }

  async changeHistory(tab: OpenRepository, op: HistoryOp) {
    if (op.op !== 'reset') return this.#movesOn(tab, this.#asking.answer(tab, (git) => git.history(op)));
    // A mixed reset keeps the index as it was, a hard one the changes too: an undo gives them back (9.28).
    const before = await this.#asking.mark(tab, { index: op.mode === 'mixed', snapshot: op.mode === 'hard' });
    const outcome = await this.#asking.answer(tab, (git) => git.history(op));
    add(tab.steps, wasReset(op.mode, before, await this.#asking.mark(tab)));
    return outcome;
  }

  resume(tab: OpenRepository, action: 'continue' | 'skip' | 'abort') {
    return this.#movesOn(tab, this.#asking.answer(tab, (git) => git.operate(action)));
  }

  /** An action that is not undone moved the branch (a merge, a rebase, a cherry-pick, a revert): what
   *  came before no longer applies, and the history is emptied (9.28). */
  async #movesOn<T>(tab: OpenRepository, action: Promise<T>): Promise<T> {
    const outcome = await action;
    clear(tab.steps);
    return outcome;
  }
}
