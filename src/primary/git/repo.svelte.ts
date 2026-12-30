// An open repository: its history, its changes, and every operation that can be applied to it. The
// components read this state and call these methods; none of them asks git itself.
//
// What the tab shows beside them has a store of its own: the open diff, the detail of the selected
// commit, its rewording, the conflict editor and the terminals.

import { tick } from 'svelte';
import { SvelteSet } from 'svelte/reactivity';
import { SelectedDetail } from './commitDetail.svelte';
import { ConflictEditing } from './conflictEditing.svelte';
import { operationEnded, operationStepped } from './editorWindow.svelte';
import { OpenDiff } from './openDiff.svelte';
import { Rewording } from './rewording.svelte';
import { toasts } from '../ui/toasts.svelte';
import { ports, ramure } from '../app/ports';
import { errorText } from '../ui/errors';
import { revealDetail } from './layout.svelte';
import { prefs } from '../settings/prefs.svelte';
import type { Settings } from '../../domain/settings/model/settings';
import { RepoTerminals } from './terminals.svelte';
import { bySha, outdated, placeAgain, reachable } from '../../domain/git/model/history';
import { record, type OpenRepository } from '../../domain/git/model/repository';
import { clear, isNext, type Entry, type UndoHistory } from '../../domain/git/model/undo';
import type { Travel } from '../../domain/git/ports/primary';
import type { Repository } from '../../domain/git/ports/secondary';
import type {
  Audit,
  CommandLog,
  DeletedBranch,
  Done,
  FileChange,
  HistoryOp,
  LogResult,
  Operation,
  Outcome,
  RebasePlan,
  RefOp,
  Refs,
  Status,
  SyncAction,
  TodoItem,
} from '../../domain/git/model/types';

const SYNC: Record<SyncAction, { done: string; failed: string }> = {
  fetch: { done: 'Fetch complete', failed: 'Fetch failed' },
  pull: { done: 'Branch updated', failed: 'Pull failed' },
  push: { done: 'Branch pushed', failed: 'Push failed' },
  'push-force': { done: 'Branch force-pushed', failed: 'Force push failed' },
};

export const OPERATION: Record<Operation, string> = {
  merge: 'Merge',
  rebase: 'Rebase',
  'cherry-pick': 'Cherry-pick',
  revert: 'Revert',
};

/** Why the toolbar and a notification do not undo nor redo while a conflict is resolved (9.28). */
export const EDITING = 'Not while the conflict editor is open.';


/** The last actions, as the components follow them. */
class Steps implements UndoHistory {
  done = $state.raw<Entry[]>([]);
  undone = $state.raw<Entry[]>([]);
}

export class Repo implements OpenRepository {
  // `$state.raw`: 50,000 rows must not be wrapped in reactive proxies.
  result = $state.raw<LogResult | null>(null);
  status = $state.raw<Status | null>(null);
  refs = $state.raw<Refs | null>(null);
  journal = $state.raw<CommandLog[]>([]);
  loading = $state(false);
  /** Operation running (`fetch`, `commit`, `index`…); empty when the repository is free. */
  busy = $state('');
  /** From a commit to the history read again after it: the message is locked (guidelines, 9.14). Held
   *  here, since the panel of the changes may go and come back meanwhile. */
  committing = $state(false);
  /** The fetch that runs is an automatic one: it is not announced, and the working bar stays still
   *  (guidelines, 8 and 9.13). */
  autoFetching = $state(false);
  /** The history being read again was not asked for: after an automatic fetch, or when the
   *  repository changed outside Ramure. The working bar stays still (guidelines, 8). */
  quietLoad = $state(false);
  /** Branch targeted by the switch in progress, to show the wait where it was asked for. */
  switching = $state<string | null>(null);
  error = $state('');
  selected = $state(-1);
  perf = $state({ ipc: 0, paint: 0 });
  /** Folder asked for, then root of the repository once it is open; empty for a new tab. */
  path = $state('');
  /** Goes up at each opening or full reload: the graph plays its entrance again. */
  loadCount = $state(0);
  lastFetch = $state<{ at: number; ok: boolean } | null>(null);
  /** The last git actions, to undo and redo (guidelines, 9.28). */
  readonly steps = new Steps();
  /** The notification of the last undo or redo: the next one closes it. */
  #travelToast = 0;
  #closed = false;
  /** Smoothness of the last scroll of the graph, measured by the graph. */
  frames = $state<{ avg: number; worst: number } | null>(null);
  /** What the tab shows beside the graph and the changes: each part has its store. */
  readonly diff = new OpenDiff(this);
  readonly detail = new SelectedDetail(this);
  readonly rewording = new Rewording(this);
  readonly editor = new ConflictEditing(this);

  message = $state('');
  amend = $state(false);
  /** The force push of the amend was announced: kept here, as the panel goes and comes back when
   *  another commit is selected (guidelines, 9.14). */
  forcePushSaid = false;
  /** The dialog that cleans up the branches is open (guidelines, 9.30). */
  cleaning = $state(false);
  /** Plan of an interactive rebase being prepared; the dialog opens when it exists. */
  rebasePlan = $state.raw<RebasePlan | null>(null);
  /** The folded folders of the lists of the changes, kept for the tab, as a tree (guidelines, 9.6). */
  folded = { unstaged: new SvelteSet<string>(), staged: new SvelteSet<string>() };
  /** Local terminals opened in the folder of the repository, under the graph (guidelines, section 9.20). */
  readonly terminals = new RepoTerminals();

  /** Set by the workspace: told each time a repository has just been opened. */
  onopened: (repo: Repo) => void = () => {};
  /** Set by the graph: bring a row into view, go back to the top. */
  reveal: (index: number) => void = () => {};
  resetScroll: () => void = () => {};

  /** Settings, shared by all the open repositories. */
  get settings(): Settings {
    return prefs;
  }

  /** The root of the repository that is open; empty while there is none. */
  get folder() {
    return this.result?.repo ?? '';
  }

  commits = $derived(this.result?.commits ?? []);
  current = $derived(this.selected >= 0 ? (this.commits[this.selected] ?? null) : null);
  /** Key of the selected commit: does not change when the history is merely reloaded. */
  currentKey = $derived(this.current ? `${this.current.sha}|${this.current.parents[0] ?? ''}` : '');
  locked = $derived(this.loading || this.busy !== '');
  /** With no known remote branch, telling “local” from “remote” makes no sense. */
  hasRemote = $derived(this.commits.some((c) => c.refs.some((r) => r.kind === 'remote')));
  shortRemotes = $derived((this.refs?.remoteNames.length ?? 1) <= 1);
  wipCount = $derived(
    this.status
      ? new Set([...this.status.staged, ...this.status.unstaged].map((f) => f.path)).size
      : (this.result?.wipFiles ?? 0),
  );
  conflicts = $derived(this.status?.unstaged.filter((f) => f.kind === 'conflict') ?? []);
  /** Commit HEAD is on. */
  head = $derived(
    this.commits.find((c) => !c.wip && c.refs.some((r) => r.kind === 'head' || r.kind === 'detached')) ?? null,
  );
  branch = $derived(this.status?.branch ?? this.result?.branch ?? null);
  /** The branch has no commit yet: that of a new repository, until its first one. */
  unborn = $derived(!!this.status && !this.status.head);
  /** The loaded commits that are on the current branch: reachable from HEAD. */
  onBranch = $derived(this.head ? reachable(this.head.sha, bySha(this.commits)) : new Set<string>());

  // Current commit when the history was last loaded; `undefined` while it is unknown.
  #logHead: string | null | undefined;

  // --- Calls to git -----------------------------------------------------------------------

  record(commands: CommandLog[], unnamed = false) {
    record(this, commands, unnamed);
  }

  /**
   * Asks something of the repository that is open, and adds the commands git ran to the log,
   * success or not.
   * `unnamed`: the status bar does not name it, a read or the automatic fetch: a second later, it
   * would hide the command the user started that did something (guidelines, 9.13).
   */
  async git<T>(ask: (git: Repository) => Promise<Done<T>>, unnamed = false): Promise<T> {
    return (await ramure.repository.ask(this, ask, unnamed)).data;
  }

  // --- Loading ----------------------------------------------------------------------------

  open(path: string) {
    return this.load(path, false);
  }

  /** Reloads the history, keeping the selection and the position. `quiet`: not asked for. */
  async reload(quiet = false) {
    if (this.result) await this.load(this.result.repo, true, quiet);
  }

  async load(path: string, keep: boolean, quiet = false) {
    if (!path || this.loading) return;
    this.loading = true;
    this.quietLoad = quiet;
    this.error = '';
    if (!keep) this.path = path;
    const previous = keep ? this.current : null;
    const limit = this.settings.limit > 0 ? this.settings.limit : null;
    const t0 = performance.now();
    try {
      const data = await ports.git.at(path).log(limit);
      const t1 = performance.now();
      if (data.repo !== this.result?.repo) {
        this.status = null;
        this.refs = null;
        this.message = '';
        this.amend = false;
        this.lastFetch = null;
        // Another repository in this tab: the history was that of the one before.
        clear(this.steps);
        this.diff.close();
        this.editor.file = null;
      }
      this.result = data;
      // The history read: it shows the repository, it does not change it (9.13).
      this.record(data.commands, true);
      this.rewording.follow(data.commits);
      this.selected = placeAgain(previous, data.commits);
      if (!keep) {
        this.resetScroll();
        this.loadCount++;
        this.path = data.repo;
        this.onopened(this);
      }
      this.#logHead = undefined;
      void this.refreshStatus(true);
      // A repository fetched long ago, or never, fetches at once (guidelines, 9.18).
      void this.refreshRefs().then(() => this.#fetchIfStale());
      await tick();
      // Two frames later, the graph is really on screen.
      requestAnimationFrame(() =>
        requestAnimationFrame(() => (this.perf = { ipc: t1 - t0, paint: performance.now() - t0 })),
      );
    } catch (e) {
      const text = typeof e === 'string' ? e : String(e);
      if (keep && this.result) {
        toasts.err('Could not reload history', text);
      } else {
        this.error = text;
        this.result = null;
        this.path = '';
      }
    } finally {
      this.loading = false;
      this.quietLoad = false;
    }
  }

  /** Records a new status; reloads the history if it no longer matches it. */
  applyStatus(next: Status, fromLoad = false) {
    const ended = !!this.status?.operation && !next.operation;
    this.status = next;
    // The operation is over: its window closes, or warns of the choices it holds (9.26).
    if (ended) operationEnded(this);
    this.editor.follow(next);
    if (fromLoad || this.#logHead === undefined) {
      this.#logHead = next.head;
      return;
    }
    // Changed outside Ramure: read again, not asked for.
    if (outdated(next, this.#logHead, this.commits)) void this.reload(true);
  }

  async refreshStatus(fromLoad = false) {
    const repo = this.result?.repo;
    if (!repo) return;
    try {
      const next = await this.git((git) => git.status(), true);
      if (repo === this.result?.repo) this.applyStatus(next, fromLoad);
    } catch (e) {
      if (!fromLoad) toasts.err('Could not read repository status', errorText(e));
    }
  }

  async refreshRefs() {
    const repo = this.result?.repo;
    if (!repo) return;
    try {
      const next = await this.git((git) => git.refs(), true);
      if (repo === this.result?.repo) this.refs = next;
    } catch {
      /* the sidebar keeps its last list; the error is in the command log */
    }
  }

  /** Selects the commit `sha` and brings it into view, if it is loaded. */
  selectSha(sha: string) {
    const index = this.commits.findIndex((c) => c.sha === sha);
    if (index < 0) {
      toasts.warn('Commit not loaded', 'Load more commits in the settings to reach it.');
      return;
    }
    this.selected = index;
    this.reveal(index);
  }

  /**
   * Selects the working changes. It is a request to see them: the detail panel comes back if it
   * was hidden. `quiet`: the call does not come from the user, the panel stays as they left it
   * (guidelines, section 9.17).
   */
  showWip(quiet = false) {
    if (this.commits[0]?.wip) {
      this.selected = 0;
      this.reveal(0);
      if (!quiet) revealDetail();
    }
  }

  // --- Index and commit -------------------------------------------------------------------

  /** Runs a change of the index, which returns the new status. */
  async #mutate(change: () => Promise<Status | null>): Promise<boolean> {
    if (!this.result || this.busy) return false;
    this.busy = 'index';
    try {
      const status = await change();
      if (!status) return false;
      this.applyStatus(status);
      this.diff.follow();
      return true;
    } catch (e) {
      toasts.err('Operation failed', errorText(e));
      void this.refreshStatus();
      return false;
    } finally {
      this.busy = '';
    }
  }

  stage(files: FileChange[]) {
    return this.#mutate(() => ramure.changes.stage(this, files));
  }

  unstage(files: FileChange[]) {
    return this.#mutate(() => ramure.changes.unstage(this, files));
  }

  /** Discards the changes of `files`; a copy of them is kept first, which an undo writes back (9.28). */
  async discard(files: FileChange[]) {
    await this.#mutate(async () => {
      const done = await ramure.changes.discard(this, files);
      if ('status' in done) return done.status;
      toasts.err('Nothing was discarded', `The changes could not be copied first, so that Undo could bring them back. Try again. ${done.refused}`);
      return null;
    });
  }

  /** Stages or unstages the lines picked in the open diff. */
  applyLines(lines: number[]) {
    const { data, file } = this.diff;
    if (!data || !file?.selectable) return Promise.resolve();
    const { text } = data;
    const staged = file.selectable === 'unstage';
    return this.#mutate(async () => {
      const status = await this.git((git) => git.applyLines(text, lines, staged));
      // Staged: no longer to be said as left out of the commit, before the diff is read again (9.14).
      // Lines picked meanwhile in the diff of another file are not those.
      if (this.diff.data === data) this.diff.pick([]);
      return status;
    });
  }

  /** Resolves a conflict by keeping one side. */
  resolve(file: FileChange, side: 'ours' | 'theirs') {
    return this.#mutate(() => this.git((git) => git.resolve(file.path, side)));
  }

  async toggleAmend(on: boolean) {
    this.amend = on;
    if (!on || this.message.trim() || !this.result) return;
    try {
      this.message = await this.git((git) => git.headMessage(), true);
    } catch {
      /* the field stays empty: the user types their message */
    }
  }

  async commit() {
    if (!this.result || this.busy) return;
    this.busy = 'commit';
    this.committing = true;
    try {
      await ramure.changes.commit(this, this.message, this.amend);
      toasts.ok(this.amend ? 'Last commit amended' : 'Commit created');
      this.message = '';
      this.amend = false;
      this.diff.close();
    } catch (e) {
      toasts.err('Commit failed', errorText(e));
    } finally {
      this.busy = '';
    }
    await this.reload();
    this.committing = false;
    // The WIP row is gone: show the commit just created.
    if (this.selected < 0 && this.commits.length) this.selected = 0;
  }

  // --- Sync, references, history ----------------------------------------------------------

  #settle(outcome: Outcome, done: string) {
    if (outcome.stopped) {
      toasts.warn(`${OPERATION[outcome.stopped]} stopped: resolve the conflicts`, outcome.output);
    } else {
      toasts.ok(done, outcome.output);
    }
  }

  /** Runs a long operation, shows its result, then reloads the history. An action that answers `null`
   *  did nothing, and has said why itself. */
  async #task(label: string, failed: string, action: () => Promise<Outcome | string | null>, done: string) {
    if (!this.result || this.busy) return false;
    this.busy = label;
    let ok = false;
    let stopped = false;
    try {
      const value = await action();
      if (typeof value === 'string') {
        toasts.ok(done, value);
      } else if (value) {
        this.#settle(value, done);
        stopped = !!value.stopped;
      }
      ok = value !== null;
    } catch (e) {
      toasts.err(failed, errorText(e));
    } finally {
      this.busy = '';
    }
    await this.reload();
    if (stopped) this.showWip(true);
    return ok;
  }

  /** `quiet`: automatic fetch, with no notification; a failure is read in the status bar.
   *  Returns `'rejected'` for a push refused because the branches have diverged: the caller offers
   *  a force push (actions.ts, `push`), and no error is notified. */
  async sync(action: SyncAction, quiet = false): Promise<'rejected' | undefined> {
    if (!this.result || this.busy) return;
    if (!quiet) {
      let diverged = false;
      await this.#task(action, SYNC[action].failed, async () => {
        const outcome = await ramure.changes.sync(this, action, this.settings.pullMode);
        if (!('rejected' in outcome)) return outcome;
        diverged = outcome.rejected === 'diverged';
        if (!diverged) toasts.err('Push rejected', 'The remote branch has commits that you have not fetched. Pull, then push again.');
        return null;
      }, SYNC[action].done);
      return diverged ? 'rejected' : undefined;
    }
    this.autoFetching = true;
    this.busy = action;
    const changed = await ramure.changes.fetchQuietly(this);
    this.busy = '';
    this.autoFetching = false;
    // Nothing new: no need to redraw the graph. Read again, it was not asked for.
    if (changed) await this.reload(true);
  }

  async refOp(op: RefOp, done: string, failed = 'Operation failed') {
    if (this.busy) return false;
    if (op.op === 'switch' || op.op === 'switch-remote') this.switching = op.name;
    try {
      return await this.#task(op.op, failed, () => ramure.changes.changeRefs(this, op), done);
    } finally {
      this.switching = null;
    }
  }

  // --- Cleaning up branches (guidelines, 9.30) ----------------------------------------------

  /** Reads the local branches against main: those that could go, or the branch `only`. */
  auditBranches(only: string | null = null): Promise<Audit> {
    return this.git((git) => git.auditBranches(only), true);
  }

  /** Deletes the branches checked in the clean-up, as one action of the history; a branch that
   *  moved since it was read is kept, and the warning says why. */
  async deleteBranches(branches: DeletedBranch[]) {
    if (!this.result || this.busy || !branches.length) return false;
    this.busy = 'branches-delete';
    let ok = false;
    try {
      const { deleted, kept } = await ramure.changes.deleteBranches(this, branches);
      const names = deleted.map((b) => b.name).join(', ');
      const count = (n: number) => `${n} branch${n === 1 ? '' : 'es'}`;
      if (!kept.length) toasts.ok(deleted.length === 1 ? `Branch ${names} deleted` : `${count(deleted.length)} deleted`, deleted.length === 1 ? '' : names);
      else toasts.warn(`${deleted.length} of ${count(branches.length)} deleted`, kept.map((k) => k.why).join('\n'));
      ok = deleted.length > 0;
    } catch (e) {
      toasts.err('Could not delete the branches', errorText(e));
    } finally {
      this.busy = '';
    }
    await this.reload();
    return ok;
  }

  history(op: HistoryOp, done: string, failed = 'Operation failed') {
    return this.#task(op.op, failed, () => ramure.changes.changeHistory(this, op), done);
  }

  // --- Undo and redo (guidelines, 9.28) ---------------------------------------------------

  undo() {
    return this.#travel(false);
  }

  redo() {
    return this.#travel(true);
  }

  /** Runs the last action back (an undo) or forth (a redo); a refusal changes nothing (9.28). */
  async #travel(redo: boolean) {
    if (!(redo ? this.steps.undone : this.steps.done).length || !this.result || this.busy) return;
    toasts.dismiss(this.#travelToast);
    this.busy = redo ? 'redo' : 'undo';
    let travel: Travel | null = null;
    try {
      travel = await (redo ? ramure.undoing.redo(this) : ramure.undoing.undo(this));
    } catch (e) {
      toasts.err(redo ? 'Could not redo' : 'Could not undo', errorText(e));
    } finally {
      this.busy = '';
    }
    if (travel) this.#sayTravel(travel, redo);
    await this.reload();
  }

  /** Its tab closes: the history goes with it, and the notification that offers to go through it. */
  close() {
    this.#closed = true;
    clear(this.steps);
  }

  #sayTravel({ entry, refused, said, revert }: Travel, redo: boolean) {
    // The tab was closed while git was at it: nothing is offered in a repository no longer open.
    if (this.#closed) return;
    // What is offered goes the other way; after a refusal, the action is still the one to undo.
    const applies = () => isNext(this.steps, entry, refused ? redo : !redo);
    const waits = () => (this.editor.file ? EDITING : this.locked ? 'git is working: wait until it has finished' : undefined);
    if (!refused) {
      this.#travelToast = toasts.ok(`${redo ? 'Redone' : 'Undone'}: ${entry.label}`, said, {
        label: redo ? 'Undo' : 'Redo',
        run: () => (redo ? this.undo() : this.redo()),
        applies,
        waits,
      });
      return;
    }
    const action = revert ? { label: 'Revert', applies, waits, run: () => this.history({ op: 'revert', sha: revert, mainline: false }, 'Commit reverted', 'Revert failed') } : undefined;
    this.#travelToast = toasts.warn(`Can’t ${redo ? 'redo' : 'undo'} ${entry.label}`, said, action);
  }

  /** Continues, skips or aborts the operation that stopped. `lossAccepted`: the user gave up the
   *  choices not saved in the conflict editor. */
  async operate(action: 'continue' | 'skip' | 'abort', lossAccepted = false) {
    const name = this.status?.operation ? OPERATION[this.status.operation] : 'Operation';
    const done = action === 'abort' ? `${name} aborted` : `${name} complete`;
    this.editor.lossAccepted = lossAccepted;
    const ok = await this.#task(action, 'The operation could not proceed', () => ramure.changes.resume(this, action), done);
    if (ok) operationStepped(this, lossAccepted);
    else this.editor.lossAccepted = false;
    return ok;
  }

  /** Prepares an interactive rebase from `sha` up to HEAD; the dialog takes over. */
  async planRebase(sha: string) {
    if (!this.result || this.busy) return;
    try {
      this.rebasePlan = await this.git((git) => git.rebasePlan(sha), true);
    } catch (e) {
      toasts.err('Could not start interactive rebase', errorText(e));
    }
  }

  rebaseInteractive(base: string | null, todo: TodoItem[]) {
    return this.#task('rebase', 'Interactive rebase failed', () => ramure.rewriting.rebase(this, base, todo), 'History rewritten');
  }

  /**
   * Starts the automatic fetch (guidelines, 9.13 and 9.18) and returns the function that stops it:
   * every few minutes while the repository is open; at once when it is opened, or when the window
   * comes back, if its last fetch, made here or elsewhere, is older than that. A fetch, never a
   * pull: it changes nothing the user works on.
   */
  startAutoFetch() {
    const timer = window.setInterval(() => void this.#fetchIfStale(), 20_000);
    const back = () => {
      if (!document.hidden) void this.#fetchIfStale();
    };
    document.addEventListener('visibilitychange', back);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener('visibilitychange', back);
    };
  }

  /** Nothing keeps the repository from fetching now. */
  get #free() {
    return !!this.result && !this.locked && !document.hidden;
  }

  /** Fetches if the last fetch is old, or if there was none. */
  async #fetchIfStale() {
    if (!this.#free) return;
    if ((await ramure.changes.fetchIsDue(this, this.settings.autoFetch)) && this.#free) void this.sync('fetch', true);
  }
}
