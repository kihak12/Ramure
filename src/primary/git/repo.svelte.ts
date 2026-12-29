// State of an open repository and every operation that can be applied to it.
// The components read this state and call these methods; none of them asks git itself.

import { tick } from 'svelte';
import { SvelteSet } from 'svelte/reactivity';
import type { EditorSnapshot } from './conflictWindow';
import { openInWindow, operationEnded } from './editorWindow.svelte';
import { focusBack, focusSoon, usable as visibleOne } from '../ui/focus';
import { besideList, placeOf, rowAt } from './fileLists';
import { focusWithRing } from '../ui/focus';
import { toasts } from '../ui/toasts.svelte';
import { ports, ramure } from '../app/ports';
import { announcer } from '../ui/announce.svelte';
import { revealDetail } from './layout.svelte';
import { prefs } from '../settings/prefs.svelte';
import type { Settings } from '../../domain/settings/model/settings';
import { RepoTerminals } from './terminals.svelte';
import { bySha, outdated, placeAgain, reachable, rewordCheck, type RewordCheck } from '../../domain/git/model/history';
import { record, type OpenRepository } from '../../domain/git/model/repository';
import { clear, type Entry, type UndoHistory } from '../../domain/git/model/undo';
import type { Travel } from '../../domain/git/ports/primary';
import type { Repository } from '../../domain/git/ports/secondary';
import type {
  Audit,
  CommandLog,
  CommitDetail,
  CommitRow,
  ConflictFile,
  Diff,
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
  Reworded,
  Status,
  SyncAction,
  TodoItem,
} from '../../domain/git/model/types';

export interface OpenFile {
  /** `u:path`, `s:path` (working directory), `c:path` (commit) or `stash:n`. */
  key: string;
  title: string;
  subtitle: string;
  /** Selectable lines, to stage or unstage part of the file. */
  selectable: 'stage' | 'unstage' | null;
}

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

const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));
const plural = (n: number, word: string) => `${n.toLocaleString('en-US')} ${word}${n === 1 ? '' : 's'}`;

/** What opened a diff: the row, its list and its place in it, and the view of the repository. */
type Opener = { element: HTMLElement; list: HTMLElement | null; at: number; view: Element | null; panel: Element | null };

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
  /** Smoothness of the last scroll of the graph, measured by the graph. */
  frames = $state<{ avg: number; worst: number } | null>(null);
  /** The timings of the files of the selected commit: git, then the whole wait until they are
   *  shown (guidelines, 9.13). */
  detailPerf = $state<{ git: number; shown: number } | null>(null);

  message = $state('');
  amend = $state(false);
  detail = $state.raw<CommitDetail | null>(null);
  /** The commit `detail` belongs to (`currentKey` when it was read). */
  detailFor = $state('');
  detailError = $state('');
  openFile = $state<OpenFile | null>(null);
  diff = $state.raw<Diff | null>(null);
  /** The lines picked in the open diff of the working tree, not staged yet: the commit box says
   *  so, and can stage them (guidelines, 9.14). */
  picked = $state.raw<number[]>([]);
  diffLoading = $state(false);
  diffError = $state('');
  /** File open in the conflict editor. */
  conflictFile = $state.raw<FileChange | null>(null);
  /** The window of the conflict editor, while it is open: the file it has, and whether choices
   *  are not saved there (guidelines, 9.26, "Its own window"). */
  editorWindow = $state.raw<{ label: string; file: string | null; modified: boolean } | null>(null);
  /** The editor went to its window during this operation: the next files open there too. */
  preferWindow = false;
  /** What the editor carries back from its window, read once as it opens in the main window. */
  restoreEditor: EditorSnapshot | null = null;
  /** In the window of the editor, the page decides what follows a file that left the conflicts:
   *  the next file, or the strip that keeps its choices (guidelines, 9.26, "Its ends"). */
  holdConflictFile = false;
  /** Moves the editor open in the main window to its window: set by the view while it is open. */
  moveEditor: (() => void) | null = null;
  /** The dialog that cleans up the branches is open (guidelines, 9.30). */
  cleaning = $state(false);
  /** Plan of an interactive rebase being prepared; the dialog opens when it exists. */
  rebasePlan = $state.raw<RebasePlan | null>(null);
  /** The message being reworded in the detail panel (guidelines, 9.25), kept as a draft while
   *  another commit is looked at. `text` is null until the whole message is known. */
  reword = $state<{ sha: string; text: string | null; original: string } | null>(null);
  /** Where the focus goes back when the rewording ends: the row of the graph, or the button. */
  #rewordFrom: HTMLElement | null = null;
  /** Counts the requests to reword: each one gives the keyboard to the field, a draft kept too. */
  rewordAsk = $state(0);
  /** The last request that the field has answered by taking the keyboard. */
  rewordServed = 0;
  /** Counts the requests to reword a commit that cannot be: its reason is brought forward. */
  rewordRefused = $state(0);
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
  /** The loaded commits that are on the current branch: reachable from HEAD. */
  onBranch = $derived(this.head ? reachable(this.head.sha, bySha(this.commits)) : new Set<string>());

  // Current commit when the history was last loaded; `undefined` while it is unknown.
  #logHead: string | null | undefined;
  #diffToken = 0;
  #detailTimer = 0;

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
        this.closeDiff();
        this.conflictFile = null;
      }
      this.result = data;
      // The history read: it shows the repository, it does not change it (9.13).
      this.record(data.commands, true);
      // A draft of a commit that is no longer there goes with it.
      if (this.reword && !data.commits.some((c) => c.sha === this.reword?.sha)) this.reword = null;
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
    // The file open in the conflict editor may have been resolved or discarded in the meantime.
    const editing = this.conflictFile?.path;
    if (editing && !this.holdConflictFile && !next.unstaged.some((f) => f.kind === 'conflict' && f.path === editing)) this.conflictFile = null;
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
      this.#syncOpenDiff();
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

  /** The lines picked in the open diff: only those to stage concern the commit. */
  pick(lines: number[]) {
    const next = this.openFile?.selectable === 'stage' ? lines : [];
    if (next.length || this.picked.length) this.picked = next;
  }

  /** Stages or unstages the lines picked in the open diff. */
  applyLines(lines: number[]) {
    if (!this.diff || !this.openFile?.selectable) return Promise.resolve();
    const { text } = this.diff;
    const staged = this.openFile.selectable === 'unstage';
    return this.#mutate(() => this.git((git) => git.applyLines(text, lines, staged)));
  }

  /** Resolves a conflict by keeping one side. */
  resolve(file: FileChange, side: 'ours' | 'theirs') {
    return this.#mutate(() => this.git((git) => git.resolve(file.path, side)));
  }

  /**
   * The row that opened the conflict editor, and its list: closing the editor gives one of them
   * the keyboard back (guidelines, 9.26).
   */
  conflictOpener: { element: HTMLElement; list: HTMLElement | null; at: number } | null = null;

  /** Opens a conflicted file in the three-way editor. */
  openConflict(file: FileChange) {
    // The editor is in its window, or went there during this operation: the file opens there.
    if (this.editorWindow || this.preferWindow) {
      void openInWindow(this, file, null);
      return;
    }
    const focused = typeof document === 'undefined' ? null : document.activeElement;
    const list = focused instanceof HTMLElement ? focused.closest<HTMLElement>('ul.files') : null;
    const at = list ? placeOf(focused) : -1;
    this.conflictOpener = focused instanceof HTMLElement && focused !== document.body ? { element: focused, list, at } : null;
    this.closeDiff();
    this.conflictFile = file;
  }

  /** Versions of a conflicted file: base, both sides, and the file with its markers. */
  readConflict(file: FileChange): Promise<ConflictFile> {
    return this.git((git) => git.conflict(file.path), true);
  }

  /** Writes the result of the resolution and marks the file as resolved. */
  async saveConflict(file: FileChange, content: string) {
    if (!this.result || this.busy) return false;
    this.busy = 'index';
    try {
      this.applyStatus(await this.git((git) => git.writeConflict(file.path, content)));
      this.conflictFile = null;
      toasts.ok('Conflict resolved', file.path);
      return true;
    } catch (e) {
      toasts.err('Could not save file', errorText(e));
      return false;
    } finally {
      this.busy = '';
    }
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
    try {
      await ramure.changes.commit(this, this.message, this.amend);
      toasts.ok(this.amend ? 'Last commit amended' : 'Commit created');
      this.message = '';
      this.amend = false;
      this.closeDiff();
    } catch (e) {
      toasts.err('Commit failed', errorText(e));
    } finally {
      this.busy = '';
    }
    await this.reload();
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

  #sayTravel({ entry, refused, said, revert }: Travel, redo: boolean) {
    if (!refused) {
      this.#travelToast = toasts.ok(`${redo ? 'Redone' : 'Undone'}: ${entry.label}`, said, {
        label: redo ? 'Undo' : 'Redo',
        run: () => void (redo ? this.undo() : this.redo()),
      });
      return;
    }
    const action = revert ? { label: 'Revert', run: () => void this.history({ op: 'revert', sha: revert, mainline: false }, 'Commit reverted', 'Revert failed') } : undefined;
    this.#travelToast = toasts.warn(`Can’t ${redo ? 'redo' : 'undo'} ${entry.label}`, said, action);
  }

  /** Continues, skips or aborts the operation that stopped. */
  async operate(action: 'continue' | 'skip' | 'abort') {
    const name = this.status?.operation ? OPERATION[this.status.operation] : 'Operation';
    const done = action === 'abort' ? `${name} aborted` : `${name} complete`;
    return this.#task(action, 'The operation could not proceed', () => ramure.changes.resume(this, action), done);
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

  // --- Rewording a commit (guidelines, 9.25) ------------------------------------------------

  /** What rewording `commit` would do, or why it cannot be done: said before any click. */
  rewordCheck(commit: CommitRow): RewordCheck {
    return rewordCheck(commit, this);
  }

  /** Opens the rewording of `commit`, the selected one by default, in the detail panel, which
   *  comes back if it was hidden. True if it opened. */
  startReword(of?: CommitRow) {
    if (of && of.sha !== this.current?.sha) {
      const index = this.commits.findIndex((c) => c.sha === of.sha);
      if (index < 0) return false;
      this.selected = index;
      this.reveal(index);
    }
    const commit = this.current;
    revealDetail();
    if (!commit || this.locked) return false;
    const refusal = this.rewordCheck(commit).reason;
    if (refusal) {
      this.rewordRefused++;
      // Said each time, the detail panel shown or not (guidelines, 9.25 and 11).
      announcer.say(refusal);
      return false;
    }
    const from = document.activeElement;
    this.#rewordFrom = from instanceof HTMLElement && from !== document.body ? from : null;
    // The draft of this commit, if one was left: it is taken up again.
    if (this.reword?.sha !== commit.sha) this.reword = { sha: commit.sha, text: null, original: '' };
    this.rewordAsk++;
    return true;
  }

  /** The focus goes back to where the rewording started. */
  #rewordBack() {
    const from = this.#rewordFrom;
    this.#rewordFrom = null;
    void tick().then(() => {
      // "Reword" gives way to the form while it is open: the button of the panel shown now takes
      // the focus back. Otherwise the graph does.
      const view = document.querySelector('section.view:not(.hidden)');
      const button = from?.classList.contains('reword-open') ? view?.querySelector<HTMLElement>('button.reword-open') : null;
      const graph = view?.querySelector<HTMLElement>('[aria-label="Commit history"]');
      focusWithRing(from?.isConnected ? from : (button ?? graph));
    });
  }

  /** "Cancel" or Escape: the draft is dropped, as in a dialog. */
  cancelReword() {
    this.reword = null;
    this.#rewordBack();
  }

  /** "Save message": the commit gets its new message, and stays selected under its new SHA. */
  async saveReword() {
    const draft = this.reword;
    if (!this.result || this.busy || !draft || draft.text === null || !draft.text.trim()) return;
    this.busy = 'reword';
    let done: Reworded | null = null;
    try {
      done = await ramure.rewriting.reword(this, draft.sha, draft.text);
    } catch (e) {
      toasts.err('The commit could not be reworded', errorText(e));
    } finally {
      this.busy = '';
    }
    if (!done) {
      // A rebase that stopped leaves its banner: the history is read again.
      await this.reload();
      return;
    }
    this.reword = null;
    const detail = [`New SHA ${done.sha.slice(0, 7)}.`];
    if (done.replayed) detail.push(`${plural(done.replayed, 'later commit')} ${done.replayed === 1 ? 'was' : 'were'} replayed.`);
    if (done.pushed) detail.push('Force push to update the remote.');
    toasts.ok('Commit reworded', detail.join(' '));
    await this.reload();
    this.selectSha(done.sha);
    this.#rewordBack();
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

  // --- Diff -------------------------------------------------------------------------------

  /**
   * The element that opened the diff, a file row most of the time, and the list it is in: closing
   * the diff gives one of them the keyboard back (guidelines, 9.14).
   */
  #opener: Opener | null = null;

  async #showDiff(file: OpenFile, fetch: () => Promise<Diff>) {
    const token = ++this.#diffToken;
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
    if (this.openFile?.key !== file.key) {
      this.diff = null;
      this.picked = [];
    }
    this.openFile = file;
    // The diff opens on the card of the graph: asking for it brings the card back if it was hidden.
    this.terminals.setGraph(true);
    this.diffLoading = true;
    this.diffError = '';
    try {
      const data = await fetch();
      if (token === this.#diffToken) this.diff = data;
    } catch (e) {
      if (token === this.#diffToken) {
        this.diff = null;
        this.diffError = errorText(e);
      }
    } finally {
      if (token === this.#diffToken) this.diffLoading = false;
    }
  }

  closeDiff() {
    const open = !!this.openFile;
    const opener = this.#opener;
    this.#opener = null;
    this.#diffToken++;
    this.openFile = null;
    this.diff = null;
    this.picked = [];
    this.diffError = '';
    this.diffLoading = false;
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
    const leaving = !!now?.closest('.diff') && !this.openFile;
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
    // Nothing found where it was: the graph, which is always there (11).
    focusSoon(target ?? visibleOne('[role="listbox"][aria-label="Commit history"]'));
  }

  openWorkDiff(file: FileChange, staged: boolean) {
    // Partial staging only holds for a modified text file.
    const partial = file.kind === 'modified';
    void this.#showDiff(
      {
        key: `${staged ? 's' : 'u'}:${file.path}`,
        title: file.path,
        subtitle: `${staged ? 'Staged' : 'Unstaged'}${file.oldPath ? ` · renamed from ${file.oldPath}` : ''}`,
        selectable: partial ? (staged ? 'unstage' : 'stage') : null,
      },
      () => this.git((git) => git.fileDiff(file, staged), true),
    );
  }

  openCommitDiff(file: FileChange) {
    const commit = this.current;
    if (!commit || commit.wip) return;
    void this.#showDiff(
      {
        key: `c:${file.path}`,
        title: file.path,
        subtitle: `${commit.sha.slice(0, 7)} · ${commit.subject}${file.oldPath ? ` · renamed from ${file.oldPath}` : ''}`,
        selectable: null,
      },
      () => this.git((git) => git.commitDiff(commit.sha, commit.parents[0] ?? null, file), true),
    );
  }

  openStashDiff(index: number, message: string) {
    void this.#showDiff(
      { key: `stash:${index}`, title: `Stash ${index}`, subtitle: message, selectable: null },
      () => this.git((git) => git.stashDiff(index), true),
    );
  }

  /** After a change to the index: the open diff follows its file, or closes if the file left its list. */
  #syncOpenDiff() {
    const key = this.openFile?.key;
    if (!key || !this.status || !(key.startsWith('u:') || key.startsWith('s:'))) return;
    const staged = key.startsWith('s:');
    const path = key.slice(2);
    const file = (staged ? this.status.staged : this.status.unstaged).find((f) => f.path === path);
    if (file) this.openWorkDiff(file, staged);
    else this.closeDiff();
  }

  // --- Detail of the selected commit -----------------------------------------------------

  /**
   * To call when the selection changes. The loading waits for a short pause, so as not to run
   * git for every row passed over from the keyboard.
   */
  loadDetail() {
    window.clearTimeout(this.#detailTimer);
    this.closeDiff();
    this.detail = null;
    this.detailFor = '';
    this.detailError = '';
    this.detailPerf = null;
    const commit = this.current;
    if (!commit || commit.wip || !this.result) return;
    const key = this.currentKey;
    this.#detailTimer = window.setTimeout(async () => {
      try {
        const start = performance.now();
        const reply = await ramure.repository.ask(this, (git) => git.commitDetail(commit.sha, commit.parents[0] ?? null), true);
        // Another commit was selected meanwhile: its files are the ones to show.
        if (key !== this.currentKey) return;
        this.detail = reply.data;
        this.detailFor = key;
        const git = reply.commands.reduce((sum, c) => sum + c.ms, 0);
        await tick();
        // Two frames later, the files are really on screen.
        requestAnimationFrame(() =>
          requestAnimationFrame(() => {
            if (key === this.currentKey) this.detailPerf = { git, shown: performance.now() - start };
          }),
        );
      } catch (e) {
        if (key === this.currentKey) this.detailError = errorText(e);
      }
    }, 120);
  }
}
