// Tests of what can be asked of a repository (src/domain/git): what each action writes in the history
// of undo (guidelines, 9.28), the automatic fetch (9.13 and 9.18), a push that is rejected (9.2), and
// which commit can be reworded (9.25). git is the one of src/secondary/memory.
// Run by `npm test`: Node reads the TypeScript files as they are.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { bySha, outdated, placeAgain, reachable, rewordCheck } from '../src/domain/git/model/history.ts';
import { record } from '../src/domain/git/model/repository.ts';
import { add, isNext, subject } from '../src/domain/git/model/undo.ts';
import { Asking } from '../src/domain/git/use_cases/asking.ts';
import { Changes } from '../src/domain/git/use_cases/changes.ts';
import { Rewriting } from '../src/domain/git/use_cases/rewriting.ts';
import { Undoing } from '../src/domain/git/use_cases/undoing.ts';
import { MemoryGit } from '../src/secondary/memory/git.ts';
import { MemoryClock } from '../src/secondary/memory/system.ts';

/** A repository open in a tab, on `main`, and what can be asked of it. */
function open() {
  const git = new MemoryGit();
  const clock = new MemoryClock();
  const tab = { folder: '/srv/shop', refs: { branches: [{ name: 'main' }], remoteNames: ['origin'] }, journal: [], steps: { done: [], undone: [] }, message: '', lastFetch: null };
  return { git, clock, tab, asking: new Asking(git), changes: new Changes(git, clock), rewriting: new Rewriting(git), undoing: new Undoing(git) };
}
const labels = (entries) => entries.map((e) => e.label);
const file = (path, kind = 'modified', oldPath = null) => ({ path, kind, oldPath });
const commands = (tab) => tab.journal.map((c) => `${c.command}${c.ok ? '' : ' failed'}${c.unnamed ? ' unnamed' : ''}`);

test('the log keeps the commands of a call, success or not, and says which ones the status bar leaves out', async () => {
  const { git, tab, asking } = open();
  const { data, commands: ran } = await asking.ask(tab, (at) => at.status(), true);
  assert.equal(data.branch, 'main');
  assert.equal(ran.length, 1);
  git.fails.set('stage', 'The index is locked.');
  await assert.rejects(asking.ask(tab, (at) => at.stage(['a'])), new Error('The index is locked.'));
  assert.deepEqual(commands(tab), ['git status unnamed', 'git stage failed']);
  await assert.rejects(asking.ask({ ...tab, folder: '' }, (at) => at.status()), new Error('No repository is open.'));
});

test('the log keeps the last 300 commands', () => {
  const tab = { journal: [] };
  for (let i = 0; i < 301; i++) record(tab, [{ command: `git ${i}` }]);
  assert.deepEqual([tab.journal.length, tab.journal[0].command, tab.journal.at(-1).command], [300, 'git 1', 'git 300']);
  const before = tab.journal;
  record(tab, []);
  assert.equal(tab.journal, before);
});

test('a commit can be undone: its message is back in the commit box, then gone again', async () => {
  const { git, tab, changes, undoing } = open();
  const before = git.head;
  await changes.commit(tab, 'Fix the parser\n\nIt read too far.', false);
  const [entry] = tab.steps.done;
  assert.equal(entry.label, 'commit “Fix the parser”');
  assert.deepEqual(entry.step, { kind: 'move', branch: 'main', before, after: git.head });
  // What marks the repository is not in the log: the user did not ask for it.
  assert.deepEqual(commands(tab), ['git commit']);

  const undone = await undoing.undo(tab);
  assert.equal(undone.said, 'main is back at 0000001. Its changes are staged, and its message is in the commit box.');
  assert.equal(tab.message, 'Fix the parser\n\nIt read too far.');
  assert.deepEqual([tab.steps.done.length, labels(tab.steps.undone)], [0, ['commit “Fix the parser”']]);

  const redone = await undoing.redo(tab);
  assert.equal(redone.said, 'main is at 0000002 again.');
  assert.equal(tab.message, '');
  assert.deepEqual(git.undone.map((u) => u.redo), [false, true]);
  assert.equal(await undoing.redo(tab), null);
});

test('the first commit is not undone, and what came before it no longer applies', async () => {
  const { git, tab, changes, undoing } = open();
  git.branches.delete('main');
  git.unstaged = [file('a', 'untracked'), file('b', 'untracked')];
  await changes.discard(tab, [file('a', 'untracked')]);
  await changes.discard(tab, [file('b', 'untracked')]);
  await undoing.undo(tab);
  assert.deepEqual([tab.steps.done.length, tab.steps.undone.length], [1, 1]);
  await changes.commit(tab, 'First', false);
  assert.ok(git.head);
  assert.deepEqual([tab.steps.done.length, tab.steps.undone.length], [0, 0]);
});

test('the commit box keeps what is typed in it', async () => {
  const { tab, changes, undoing } = open();
  await changes.commit(tab, 'Fix', false);
  tab.message = 'Something else';
  assert.match((await undoing.undo(tab)).said, /the commit box keeps what you typed\.$/);
  await undoing.redo(tab);
  assert.equal(tab.message, 'Something else');
});

test('an amend and a reword bring no message back, and offer no revert', async () => {
  const { git, tab, changes, rewriting, undoing } = open();
  await changes.commit(tab, 'Fix', true);
  await rewriting.reword(tab, git.head, 'Say more');
  assert.deepEqual(labels(tab.steps.done), ['amend “Fix”', 'reword “Say more”']);
  git.refusal = { why: 'pushed', message: 'The commit is on the remote.' };
  assert.deepEqual(await undoing.undo(tab).then(({ refused, said, revert }) => ({ refused, said, revert })), { refused: true, said: 'The commit is on the remote.', revert: null });
  assert.equal(tab.message, '');
});

test('an undo that is refused changes nothing; the history goes when the repository moved', async () => {
  const { git, tab, changes, undoing } = open();
  await changes.commit(tab, 'Fix', false);
  const commit = git.head;
  git.refusal = { why: 'pushed', message: 'The commit is on the remote.' };
  const refused = await undoing.undo(tab);
  assert.deepEqual([refused.said, refused.revert], ['The commit is on the remote. To take it back, revert it.', commit]);
  git.refusal = { why: 'changes', message: 'Your changes would be overwritten.' };
  assert.equal((await undoing.undo(tab)).revert, null);
  assert.deepEqual([tab.steps.done.length, tab.message, git.undone.length], [1, '', 0]);
  git.refusal = { why: 'moved', message: 'main has moved.' };
  await undoing.undo(tab);
  assert.deepEqual(tab.steps, { done: [], undone: [] });
});

test('what a notification offers after an undo or a redo no longer applies once another action is next', async () => {
  const { tab, changes, undoing } = open();
  await changes.commit(tab, 'Fix', false);
  const { entry } = await undoing.undo(tab);
  assert.deepEqual([isNext(tab.steps, entry, true), isNext(tab.steps, entry, false)], [true, false]);
  await undoing.redo(tab);
  assert.deepEqual([isNext(tab.steps, entry, true), isNext(tab.steps, entry, false)], [false, true]);
  // "Undo" would take back the new commit, not the one the notification names.
  await changes.commit(tab, 'Fix more', false);
  assert.equal(isNext(tab.steps, entry, false), false);
  // A pull, then a new action, leave nothing to redo.
  const next = (await undoing.undo(tab)).entry;
  assert.equal(isNext(tab.steps, next, true), true);
  await changes.sync(tab, 'pull', 'ff-only');
  assert.equal(isNext(tab.steps, next, true), false);
  await changes.commit(tab, 'Fix again', false);
  const last = (await undoing.undo(tab)).entry;
  await changes.commit(tab, 'Fix otherwise', false);
  assert.equal(isNext(tab.steps, last, true), false);
});

test('a commit that fails, or that leaves the branch where it was, adds nothing', async () => {
  const { git, tab, changes } = open();
  git.fails.set('commit', 'A hook refused it.');
  await assert.rejects(changes.commit(tab, 'Fix', false), new Error('A hook refused it.'));
  git.fails.clear();
  // The state could not be read: the commit is made all the same.
  git.fails.set('mark', 'No.');
  await changes.commit(tab, 'Fix', false);
  assert.deepEqual([tab.steps.done.length, git.asked.filter((a) => a === 'commit Fix').length], [0, 2]);
});

test('the history holds 50 actions, and a new one empties what could be redone', () => {
  const history = { done: [], undone: [{ label: 'undone' }] };
  for (let i = 0; i < 51; i++) add(history, { label: `${i}` });
  assert.deepEqual([history.done.length, history.done[0].label, history.undone.length], [50, '1', 0]);
  assert.equal(subject(`  ${'a'.repeat(51)}\nmore`), `${'a'.repeat(49)}…`);
});

test('a discard copies the changes first, and does nothing without the copy', async () => {
  const { git, tab, changes } = open();
  const files = [file('a.txt'), file('new.txt', 'untracked')];
  assert.deepEqual(Object.keys(await changes.discard(tab, files)), ['status']);
  assert.deepEqual(git.asked, ['snapshot a.txt new.txt', 'discard a.txt new.txt']);
  assert.deepEqual(commands(tab), ['git snapshot unnamed', 'git discard']);
  const [{ label, step }] = tab.steps.done;
  assert.equal(label, 'discard changes to 2 files');
  assert.deepEqual(step.files.map((f) => [f.path, f.tracked]), [['a.txt', true], ['new.txt', false]]);

  git.fails.set('snapshot', 'The disk is full.');
  git.asked.length = 0;
  assert.deepEqual(await changes.discard(tab, [file('a.txt')]), { refused: 'The disk is full.' });
  assert.deepEqual([git.asked, tab.steps.done.length], [['snapshot a.txt'], 1]);
});

test('unstaging a rename concerns both its paths', async () => {
  const { git, tab, changes } = open();
  const files = [file('new.txt', 'renamed', 'old.txt'), file('a.txt')];
  await changes.stage(tab, files);
  await changes.unstage(tab, files);
  assert.deepEqual(git.asked, ['stage new.txt a.txt', 'unstage old.txt new.txt a.txt']);
});

test('what changes the branches can be undone, each its way', async () => {
  const { git, tab, changes } = open();
  git.upstreams.set('fix', 'origin/fix');
  const at = git.head;
  await changes.changeRefs(tab, { op: 'branch-create', name: 'fix', start: 'main', switch: true });
  await changes.changeRefs(tab, { op: 'switch', name: 'main' });
  await changes.changeRefs(tab, { op: 'branch-delete', name: 'fix', force: false });
  await changes.changeRefs(tab, { op: 'branch-rename', name: 'main', newName: 'trunk' });
  assert.deepEqual(tab.steps.done.map((e) => e.step), [
    { kind: 'branch-create', name: 'fix', sha: at, from: { branch: 'main', sha: at } },
    { kind: 'switch', from: { branch: 'fix', sha: at }, to: { branch: 'main', sha: at } },
    { kind: 'branch-delete', name: 'fix', sha: at, upstream: 'origin/fix' },
    { kind: 'branch-rename', from: 'main', to: 'trunk' },
  ]);
  assert.equal(tab.steps.done[0].undone, 'fix is deleted, and you are back on main.');
  assert.equal(tab.steps.done[1].undone, 'Back on fix.');
});

test('a switch to a remote branch creates the local one, unless it was there', async () => {
  const { git, tab, changes } = open();
  const from = { branch: 'main', sha: git.head };
  await changes.changeRefs(tab, { op: 'switch-remote', name: 'origin/feat/export' });
  assert.deepEqual(tab.steps.done[0].step, { kind: 'branch-create', name: 'feat/export', sha: git.head, from });
  await changes.changeRefs(tab, { op: 'switch-remote', name: 'origin/main' });
  assert.equal(tab.steps.done[1].step.kind, 'switch');
});

test('a tag, a stash or a switch to where one is adds nothing, and is not marked', async () => {
  const { git, tab, changes } = open();
  assert.equal(await changes.changeRefs(tab, { op: 'tag-create', name: 'v1', sha: git.head, message: '' }), 'done');
  await changes.changeRefs(tab, { op: 'stash-push', message: '' });
  assert.deepEqual(git.asked, ['tag-create', 'stash-push']);
  await changes.changeRefs(tab, { op: 'switch', name: 'main' });
  assert.deepEqual(tab.steps.done, []);
});

test('a reset keeps what its mode takes away', async () => {
  const { git, tab, changes } = open();
  const target = git.head;
  git.unstaged = [file('a.txt')];
  for (const mode of ['soft', 'mixed', 'hard']) {
    const before = git.advance();
    await changes.changeHistory(tab, { op: 'reset', sha: target, mode });
    assert.deepEqual([tab.steps.done.at(-1).step.before, tab.steps.done.at(-1).step.after], [before, target]);
  }
  const [soft, mixed, hard] = tab.steps.done;
  assert.deepEqual([soft.step.kind, mixed.step.kind, mixed.step.index, hard.step.kind, hard.step.snapshot], ['move', 'reset-mixed', 'index', 'reset-hard', 'snapshot']);
  assert.deepEqual([soft, mixed, hard].map((e) => e.undone.split(', ')[1]), [undefined, 'with your staged changes.', 'with your changes.']);
  git.unstaged = [];
  await changes.changeHistory(tab, { op: 'reset', sha: target, mode: 'hard' });
  assert.equal(tab.steps.done.at(-1).undone, 'main is back at 0000001.');
});

test('a pull, a merge, a rebase or the end of an operation empties the history, unless it failed', async () => {
  const { git, tab, changes, rewriting } = open();
  const ways = [
    ['pull', () => changes.sync(tab, 'pull', 'rebase')],
    ['merge', () => changes.changeHistory(tab, { op: 'merge', target: 'fix' })],
    ['abort', () => changes.resume(tab, 'abort')],
    ['rebase', () => rewriting.rebase(tab, null, [])],
  ];
  for (const [name, run] of ways) {
    await changes.commit(tab, 'Fix', false);
    git.fails.set(name, 'No.');
    await assert.rejects(run);
    assert.equal(tab.steps.done.length, 1, name);
    git.fails.clear();
    await run();
    assert.equal(tab.steps.done.length, 0, name);
  }
  await changes.commit(tab, 'Fix', false);
  await changes.sync(tab, 'push', 'rebase');
  assert.equal(tab.steps.done.length, 1);
});

test('branches are deleted as one action; one that moved is kept', async () => {
  const { git, tab, changes } = open();
  const [a, b] = ['a', 'b'].map((name) => (git.branches.set(name, git.head), { name, sha: git.head, upstream: null }));
  await changes.deleteBranches(tab, [a, b]);
  assert.deepEqual([tab.steps.done[0].label, tab.steps.done[0].undone], ['delete 2 branches', 'The 2 branches are back: a, b.']);
  git.branches.set('c', 'elsewhere');
  const { deleted, kept } = await changes.deleteBranches(tab, [{ name: 'c', sha: git.head, upstream: null }]);
  assert.deepEqual([deleted.length, kept.length, tab.steps.done.length], [0, 1, 1]);
});

test('a push the remote rejects says what to do; any other failure is an error', async () => {
  const { git, tab, changes } = open();
  const push = () => changes.sync(tab, 'push', 'ff-only');
  git.fails.set('push', '! [rejected] main -> main (non-fast-forward)');
  assert.deepEqual(await push(), { rejected: 'diverged' });
  git.fails.set('push', '! [rejected] main -> main (fetch first)');
  assert.deepEqual(await push(), { rejected: 'unfetched' });
  git.fails.set('push', 'Permission denied.');
  await assert.rejects(push, new Error('Permission denied.'));
  git.fails.set('push-force', '(non-fast-forward)');
  await assert.rejects(changes.sync(tab, 'push-force', 'ff-only'));
});

test('a fetch says when it was, and whether it brought something', async () => {
  const { git, clock, tab, changes } = open();
  await changes.sync(tab, 'fetch', 'ff-only');
  assert.deepEqual(tab.lastFetch, { at: clock.now(), ok: true });
  assert.equal(await changes.fetchQuietly(tab), false);
  git.output = 'main -> origin/main';
  assert.equal(await changes.fetchQuietly(tab), true);
  await clock.pass(1000);
  git.fails.set('fetch', 'No network.');
  assert.equal(await changes.fetchQuietly(tab), false);
  assert.deepEqual(tab.lastFetch, { at: clock.now(), ok: false });
  assert.deepEqual(commands(tab).slice(1), ['git fetch unnamed', 'git fetch unnamed', 'git fetch failed unnamed']);
});

test('the automatic fetch waits for its time, counted from the last fetch, made here or not', async () => {
  const { git, clock, tab, changes } = open();
  assert.equal(await changes.fetchIsDue(tab, 5), true);
  assert.equal(await changes.fetchIsDue(tab, 0), false);
  assert.equal(await changes.fetchIsDue({ ...tab, refs: { branches: [], remoteNames: [] } }, 5), false);
  // Fetched outside Ramure two minutes ago.
  git.fetched = { at: clock.now(), ok: true };
  await clock.pass(2 * 60_000);
  assert.equal(await changes.fetchIsDue(tab, 5), false);
  assert.deepEqual(tab.lastFetch, git.fetched);
  await clock.pass(3 * 60_000);
  assert.equal(await changes.fetchIsDue(tab, 5), true);
});

// --- The history that is loaded

const commit = (sha, parents = [], rest = {}) => ({ sha, parents, wip: false, localOnly: true, refs: [], subject: sha, ...rest });
const clean = { head: 'd', branch: 'main', operation: null, staged: [], unstaged: [] };
/** d → c → b → a, and `side` apart. */
const line = [commit('d', ['c']), commit('c', ['b']), commit('side', ['a']), commit('b', ['a']), commit('a')];
const known = (commits, rest = {}) => ({ commits, status: clean, branch: 'main', head: commits[0], onBranch: reachable('d', bySha(commits)), hasRemote: true, ...rest });

test('the selected commit is found again; the changes stay selected while there are some', () => {
  const wip = { sha: '', wip: true };
  assert.equal(placeAgain(line[1], [commit('e', ['d']), ...line]), 2);
  assert.equal(placeAgain(line[1], [commit('e')]), -1);
  assert.equal(placeAgain(wip, [wip, ...line]), 0);
  assert.equal(placeAgain(wip, line), -1);
  assert.equal(placeAgain(null, line), -1);
});

test('the history is out of date once HEAD moved, or the changes came or went', () => {
  assert.equal(outdated(clean, 'd', line), false);
  assert.equal(outdated(clean, 'c', line), true);
  assert.equal(outdated({ ...clean, unstaged: [file('a')] }, 'd', line), true);
  assert.equal(outdated({ ...clean, staged: [file('a')] }, 'd', [{ wip: true }, ...line]), false);
  // Before the first commit: HEAD is nowhere, and the changes are the only row.
  assert.equal(outdated({ ...clean, head: null, unstaged: [file('a', 'untracked')] }, null, [{ wip: true }]), false);
  assert.equal(outdated({ ...clean, head: null }, null, [{ wip: true }]), true);
  assert.equal(outdated({ ...clean, head: 'a' }, null, [{ wip: true }]), true);
});

test('a commit of the branch can be reworded, those after it are replayed', () => {
  assert.deepEqual(rewordCheck(line[3], known(line)), { reason: '', head: false, replayed: 2, pushed: false });
  assert.deepEqual(rewordCheck({ ...line[0], localOnly: false }, known(line, { status: { ...clean, staged: [file('a')] } })), { reason: '', head: true, replayed: 0, pushed: true });
  // A file that git does not follow is not in the way.
  assert.equal(rewordCheck(line[3], known(line, { status: { ...clean, unstaged: [file('a', 'untracked')] } })).reason, '');
});

test('why a commit cannot be reworded', () => {
  const merged = [commit('d', ['c']), commit('c', ['b', 'side']), commit('side', ['a']), commit('b', ['a']), commit('a')];
  const why = (of, on) => rewordCheck(of, on).reason;
  assert.match(why({ ...line[0], wip: true }, known(line)), /^These changes are not committed yet/);
  assert.match(why(line[3], known(line, { status: { ...clean, operation: 'rebase' } })), /^A rebase is in progress/);
  assert.match(why(line[2], known(line)), /^This commit is not on main/);
  assert.match(why(merged[1], known(merged)), /^This commit is a merge/);
  assert.match(why(merged[3], known(merged)), /^A merge commit lies between/);
  assert.match(why(line[3], known(line, { status: { ...clean, branch: null } })), /^HEAD is detached/);
  assert.match(why(line[3], known(line, { status: { ...clean, unstaged: [file('a')] } })), /^Uncommitted changes are in the way/);
});
