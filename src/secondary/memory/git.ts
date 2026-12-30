// A git that holds one repository in memory: enough of it for the use cases to be tested. The commits
// are numbers, the branches point to them, and what each call is asked is kept.
import type { GitCore, Repository } from '../../domain/git/ports/secondary';
import type { CommandLog, DeletedBranch, Done, FileChange, LastFetch, Mark, Operation, Outcome, Status, Step, Undone } from '../../domain/git/model/types';

const sha = (n: number) => String(n).padStart(7, '0').repeat(6).slice(0, 40);

export class MemoryGit implements GitCore {
  /** The branch HEAD is on; `null` when it is detached, on `detached`. */
  branch: string | null = 'main';
  detached = '';
  branches = new Map([['main', sha(1)]]);
  upstreams = new Map<string, string>();
  staged: FileChange[] = [];
  unstaged: FileChange[] = [];
  /** The operation that the next change of the history stops on. */
  stops: Operation | null = null;
  /** What a sync writes. */
  output = '';
  /** The time of `.git/FETCH_HEAD`. */
  fetched: LastFetch | null = null;
  /** Why the next undo is refused. */
  refusal: Undone['refused'] = null;
  undone: { step: Step; redo: boolean }[] = [];
  /** What was asked, in order: "commit Fix", "mark". */
  asked: string[] = [];
  /** The calls that fail, with what git says. */
  fails = new Map<string, string>();
  #last = 1;

  get head() {
    return this.branch === null ? this.detached : (this.branches.get(this.branch) ?? null);
  }

  /** A new commit, on the branch when there is one. */
  advance() {
    const next = sha(++this.#last);
    if (this.branch === null) this.detached = next;
    else this.branches.set(this.branch, next);
    return next;
  }

  status(): Status {
    return { head: this.head, branch: this.branch, upstream: null, ahead: 0, behind: 0, staged: this.staged, unstaged: this.unstaged, operation: null };
  }

  /** The answer of a call named `name`, with the command it ran. */
  answer<T>(name: string, data: () => T, detail = '', read = false): Promise<Done<T>> {
    this.asked.push(detail ? `${name} ${detail}` : name);
    const command: CommandLog = { command: `git ${name}`, ms: 1, ok: !this.fails.has(name), read };
    if (!command.ok) return Promise.reject({ message: this.fails.get(name)!, commands: [command] });
    return Promise.resolve({ data: data(), commands: [command] });
  }

  at = (path: string): Repository => new MemoryRepository(this, path);
  init = (path: string) => this.answer('init', () => path, path);
  clone = (_url: string, dest: string) => this.answer('clone', () => dest, dest);
  cancelClone = () => Promise.resolve();
}

class MemoryRepository implements Repository {
  #git: MemoryGit;
  #path: string;

  constructor(git: MemoryGit, path: string) {
    this.#git = git;
    this.#path = path;
  }

  // --- Reading

  log: Repository['log'] = async () => {
    const { branch } = this.#git;
    return { repo: this.#path, name: this.#path, branch, commits: [], maxLanes: 0, truncated: false, wipFiles: 0, timings: { gitMs: 0, parseMs: 0, layoutMs: 0 }, commands: [] };
  };
  status = () => this.#git.answer('status', () => this.#git.status(), '', true);
  refs: Repository['refs'] = () => this.#git.answer('refs', () => ({ branches: [], remotes: [], tags: [], stashes: [], remoteNames: [] }), '', true);
  lastFetch = async () => this.#git.fetched;
  commitDetail: Repository['commitDetail'] = (sha) => this.#git.answer('show', () => ({ message: '', files: [] }), sha, true);
  fileDiff: Repository['fileDiff'] = (file) => this.#git.answer('diff', () => ({ text: '', truncated: false }), file.path, true);
  commitDiff: Repository['commitDiff'] = (_sha, _parent, file) => this.#git.answer('diff', () => ({ text: '', truncated: false }), file.path, true);
  stashDiff: Repository['stashDiff'] = () => this.#git.answer('diff', () => ({ text: '', truncated: false }), '', true);
  headMessage = () => this.#git.answer('message', () => '', '', true);

  // --- The index and the commit

  stage: Repository['stage'] = (paths) => this.#git.answer('stage', () => this.#git.status(), paths.join(' '));
  unstage: Repository['unstage'] = (paths) => this.#git.answer('unstage', () => this.#git.status(), paths.join(' '));
  applyLines: Repository['applyLines'] = () => this.#git.answer('apply', () => this.#git.status());
  discard: Repository['discard'] = (tracked, untracked) => this.#git.answer('discard', () => this.#git.status(), [...tracked, ...untracked].join(' '));
  commit: Repository['commit'] = (message) => this.#git.answer('commit', () => (this.#git.advance(), null), message);

  // --- The conflicts

  conflict: Repository['conflict'] = (path) => this.#git.answer('conflict', () => ({ base: '', ours: '', theirs: '', merged: '', binary: false, versions: '' }), path, true);
  writeConflict: Repository['writeConflict'] = (path) => this.#git.answer('resolve', () => this.#git.status(), path);
  resolve: Repository['resolve'] = (path, side) => this.#git.answer('resolve', () => this.#git.status(), `${path} ${side}`);

  // --- The remotes, the references and the history

  sync: Repository['sync'] = (action, pullMode) => this.#git.answer(action, () => this.#outcome(), pullMode);
  refOp: Repository['refOp'] = (op) =>
    this.#git.answer(op.op, () => {
      const git = this.#git;
      if (op.op === 'switch') git.branch = op.name;
      if (op.op === 'switch-remote') {
        const local = op.name.slice(op.name.indexOf('/') + 1);
        if (!git.branches.has(local)) git.branches.set(local, git.advance());
        git.branch = local;
      }
      if (op.op === 'detach') [git.branch, git.detached] = [null, op.sha];
      if (op.op === 'branch-create') {
        git.branches.set(op.name, git.head!);
        if (op.switch) git.branch = op.name;
      }
      if (op.op === 'branch-delete') git.branches.delete(op.name);
      return 'done';
    });
  remoteRelation: Repository['remoteRelation'] = (remote) => this.#git.answer('relation', () => ({ local: null, ahead: 0, behind: 0 }), remote, true);
  switchBlockers: Repository['switchBlockers'] = (name) => this.#git.answer('blockers', () => [], name, true);
  history: Repository['history'] = (op) =>
    this.#git.answer(op.op, () => {
      if (op.op === 'reset') this.#git.branches.set(this.#git.branch!, op.sha);
      else this.#git.advance();
      return this.#outcome();
    });
  operate: Repository['operate'] = (action) => this.#git.answer(action, () => this.#outcome());
  auditBranches: Repository['auditBranches'] = () => this.#git.answer('audit', () => ({ base: 'main', remoteBase: null, branches: [] }), '', true);
  /** A branch that moved since it was read is kept. */
  deleteBranches: Repository['deleteBranches'] = (branches) =>
    this.#git.answer('delete', () => {
      const still = (b: DeletedBranch) => this.#git.branches.get(b.name) === b.sha;
      const deleted = branches.filter(still);
      for (const { name } of deleted) this.#git.branches.delete(name);
      return { deleted, kept: branches.filter((b) => !deleted.includes(b)).map((b) => ({ name: b.name, why: `${b.name} has moved.` })) };
    }, branches.map((b) => b.name).join(' '));

  // --- Rewriting

  rebasePlan: Repository['rebasePlan'] = (sha) => this.#git.answer('plan', () => ({ base: null, commits: [], pushed: false }), sha, true);
  rebaseInteractive: Repository['rebaseInteractive'] = () => this.#git.answer('rebase', () => (this.#git.advance(), this.#outcome()));
  reword: Repository['reword'] = (_sha, message) => this.#git.answer('reword', () => ({ sha: this.#git.advance(), replayed: 0, pushed: false }), message);

  // --- Undoing

  mark: Repository['mark'] = ({ index, snapshot, name }) =>
    this.#git.answer('mark', (): Mark => {
      const { head, branch, branches, upstreams, staged, unstaged } = this.#git;
      const changed = staged.length + unstaged.length > 0;
      return { head, branch, index: index ? 'index' : null, snapshot: snapshot && changed ? 'snapshot' : null, named: (name && branches.get(name)) || null, upstream: (name && upstreams.get(name)) || null };
    }, '', true);
  snapshot: Repository['snapshot'] = (tracked, untracked) =>
    this.#git.answer('snapshot', () => [...tracked, ...untracked].map((path) => ({ path, blob: `blob of ${path}`, exec: false, tracked: tracked.includes(path) })), [...tracked, ...untracked].join(' '), true);
  undo: Repository['undo'] = (step, redo) =>
    this.#git.answer(redo ? 'redo' : 'undo', () => {
      if (!this.#git.refusal) this.#git.undone.push({ step, redo });
      return { refused: this.#git.refusal };
    });

  #outcome(): Outcome {
    return { output: this.#git.output, stopped: this.#git.stops };
  }
}
