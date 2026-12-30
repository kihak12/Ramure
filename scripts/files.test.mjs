// Tests of the Files module (src/domain/files; guidelines, 9.24): the panes and their connections, the
// copies between them and the question about the names already there, and the files of a server opened
// in another program. The machines are those of src/secondary/memory.
// Run by `npm test`: Node reads the TypeScript files as they are.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { withException } from '../src/domain/files/model/opening.ts';
import { blank, goTo, labelOf, moves, neighbor, refusal, restored, saved, SYSTEM, visible, whyNotNext } from '../src/domain/files/model/pane.ts';
import { isOpen, runningWith } from '../src/domain/files/model/transfer.ts';
import { unsentLines, unsentSentence } from '../src/domain/files/model/watch.ts';
import { Connections } from '../src/domain/files/use_cases/connections.ts';
import { Folders } from '../src/domain/files/use_cases/folders.ts';
import { OpenedFiles } from '../src/domain/files/use_cases/openedFiles.ts';
import { Transfers } from '../src/domain/files/use_cases/transfers.ts';
import { MemoryFiles } from '../src/secondary/memory/files.ts';
import { MemoryClock, MemoryIds, settled } from '../src/secondary/memory/system.ts';

const host = (id, rest = {}) => ({ id, alias: id, protocol: 'ssh', hostname: `${id}.example.com`, port: 0, user: 'deploy', auth: 'agent', keyPath: '', proxyJump: '', color: '3', encryption: 'explicit', ...rest });

/** The module: this machine on the left, `staging` on the right, and what the user answers. */
async function open(hosts = [host('staging'), host('prod')]) {
  const files = new MemoryFiles();
  const clock = new MemoryClock();
  const ids = new MemoryIds();
  for (const path of ['/home/me/app.js', '/home/me/dist/', '/home/me/.env']) files.write(files.local, path);
  for (const { hostname } of hosts) files.serve(hostname, ['/srv/', '/srv/app.js', '/srv/logs/', '/srv/logs/today.log']);
  const answers = [];
  const said = [];
  const explorer = {
    panes: [blank(1, { location: { kind: 'local' } }), blank(2, { location: { kind: 'host', hostId: 'staging' }, path: '/srv' })],
    transfers: [],
    watches: [],
    opening: [],
    defaultUser: 'me',
    host: (pane) => hosts.find((h) => h.id === pane.location?.hostId) ?? null,
    save: () => {},
    talk: {
      replace: async (conflict) => (said.push(conflict), answers.shift() ?? null),
      replaceChanged: async (change) => (said.push(change), answers.shift() ?? null),
      saved: (watch) => said.push(`saved ${watch.name}`),
      stalled: (t) => said.push(`stalled ${t.title}`),
    },
  };
  const module = {
    files, clock, answers, said, explorer, hosts,
    connections: new Connections(files),
    folders: new Folders(files),
    transfers: new Transfers(files, clock, ids),
    copies: new OpenedFiles(files, files, clock, ids),
  };
  const [here, there] = explorer.panes;
  await module.folders.list(explorer, here, '');
  return { ...module, here, there };
}

/** The same, connected to `staging`. */
async function connected() {
  const module = await open();
  await module.connections.connect(module.explorer, module.there);
  module.files.asked.length = 0;
  return module;
}
const names = (pane) => visible(pane).map((e) => e.name);
const entry = (pane, name) => pane.entries.find((e) => e.name === name);

// --- The panes

test('the panes come back as they were left; this machine and an empty pane the first time', () => {
  let key = 0;
  const next = () => ++key;
  assert.deepEqual(restored(null, next).map((p) => [p.key, p.location?.kind ?? null, p.phase.step]), [[1, 'local', 'ready'], [2, null, 'idle']]);
  const left = [blank(9, { location: { kind: 'host', hostId: 'staging' }, path: '/srv', hidden: true, sort: { by: 'size', desc: true } })];
  const [first, second] = restored(saved(left), next);
  assert.deepEqual([first.location.hostId, first.path, first.hidden, first.sort.by, first.phase.step, second.location], ['staging', '/srv', true, 'size', 'idle', null]);
  assert.equal(restored(Array(6).fill({}), next).length, 4);
});

test('a pane shows the folders first, and the hidden files when asked for', async () => {
  const { here } = await open();
  assert.deepEqual(names(here), ['dist', 'app.js']);
  here.hidden = true;
  here.sort = { by: 'name', desc: true };
  assert.deepEqual(names(here), ['dist', 'app.js', '.env']);
});

test('the pane next to one is on its right, on its left for the last one', () => {
  const panes = [blank(1), blank(2), blank(3)];
  assert.deepEqual(panes.map((p) => neighbor(panes, p).key), [2, 3, 2]);
  assert.equal(neighbor([panes[0]], panes[0]), null);
});

test('a drop is refused where it means nothing, and moves on one place only', async () => {
  const { explorer, here, there } = await connected();
  const [other, empty] = [blank(3, { location: { kind: 'local' }, path: '/tmp' }), blank(4)];
  explorer.panes.push(other, empty);
  const rows = { paneKey: here.key, names: ['dist'] };
  assert.equal(refusal(explorer, rows, there, '/srv'), '');
  assert.equal(refusal(explorer, rows, here, '/home/me'), 'Already in this folder.');
  assert.equal(refusal(explorer, rows, other, '/home/me/dist/js'), 'A folder cannot go into itself.');
  assert.equal(refusal(explorer, rows, other, '/home/me/dist-old'), '');
  assert.equal(refusal(explorer, rows, empty, ''), 'Not connected.');
  assert.equal(refusal(explorer, { paneKey: SYSTEM, names: [] }, here, '/home/me'), 'Drop on a server pane to upload.');
  assert.equal(refusal(explorer, { paneKey: SYSTEM, names: [] }, there, '/srv'), '');
  assert.deepEqual([moves(explorer, rows, other, false), moves(explorer, rows, other, true), moves(explorer, rows, there, false)], [true, false, false]);
  assert.equal(whyNotNext(explorer, rows, empty), 'Choose a place in the pane next to this one first.');
  assert.equal(whyNotNext(explorer, rows, blank(5, { location: { kind: 'host', hostId: 'prod' } })), 'The pane next to this one is not connected yet.');
  assert.deepEqual([here, there, empty].map((p) => labelOf(p, explorer.host(p))), ['This machine', 'staging', 'Empty pane']);
});

// --- The connections

test('a pane that connects again keeps its folder; it goes home when the folder is gone', async () => {
  const { files, explorer, connections, there } = await open();
  assert.equal((await connections.connect(explorer, there)).folderRefused, null);
  assert.deepEqual([there.phase.step, there.path, names(there)], ['ready', '/srv', ['logs', 'app.js']]);
  files.cut(there.remoteId);
  there.path = '/gone';
  await connections.connect(explorer, there);
  assert.equal(there.path, '/home/deploy');
});

test('a host just chosen opens on its default folder, or at home when it cannot', async () => {
  const { explorer, connections, there, hosts } = await open();
  hosts[0].defaultFolder = ' /srv/logs ';
  goTo(there, { kind: 'host', hostId: 'staging' }, '');
  assert.equal((await connections.connect(explorer, there)).folderRefused, null);
  assert.equal(there.path, '/srv/logs');
  hosts[0].defaultFolder = '/nowhere';
  goTo(there, { kind: 'host', hostId: 'staging' }, '');
  assert.equal((await connections.connect(explorer, there)).folderRefused, '/nowhere does not exist.');
  assert.deepEqual([there.path, there.error], ['/home/deploy', '']);
});

test('why a host is not connected to, before anything is tried', async () => {
  const { files, explorer, connections, there, hosts } = await open();
  const why = async (rest) => {
    Object.assign(hosts[0], rest);
    assert.equal(await connections.connect(explorer, there), null);
    return there.phase.message;
  };
  assert.match(await why({ proxyJump: 'bastion' }), /ProxyJump/);
  assert.match(await why({ proxyJump: '', protocol: 'ftp', auth: 'password', user: ' ' }), /^This host has no user/);
  hosts.shift();
  assert.match(await why({}), /^This host is no longer in the book/);
  assert.deepEqual(files.asked, []);
});

test('a host with no user is given that of this machine, except by FTP; an anonymous one needs none', async () => {
  const { explorer, connections, there, hosts } = await open();
  hosts[0].user = '';
  assert.ok(await connections.connect(explorer, there));
  Object.assign(hosts[0], { protocol: 'ftp', auth: 'anonymous' });
  assert.ok(await connections.connect(explorer, there));
});

test('a pane asks what the server needs, and forgets a secret that did not work', async () => {
  const { files, explorer, connections, there, hosts } = await open();
  const refused = async (error, next) => {
    files.refusals = [error];
    assert.equal(await connections.connect(explorer, there, next), null);
    return there.phase;
  };
  assert.deepEqual(await refused({ kind: 'hostKeyUnknown', fingerprint: 'SHA256:a', algorithm: 'ed25519' }), { step: 'hostKey', fingerprint: 'SHA256:a', algorithm: 'ed25519' });
  assert.equal((await refused({ kind: 'needPassphrase', path: '/k', refused: 'typed' }, { keyPath: '/k', passphrase: 'no' })).error, 'This passphrase does not unlock the key.');
  assert.equal(there.attempt.passphrase, undefined);
  assert.equal((await refused({ kind: 'auth', message: 'Refused.' })).step, 'failed');
  hosts[0].auth = 'password';
  assert.deepEqual(await refused({ kind: 'auth', message: 'Refused.' }, { password: 'no' }), { step: 'password', error: 'Refused.' });
  assert.match((await refused({ kind: 'needPassword', refused: true })).error, /It has been forgotten\.$/);
  // The fingerprint accepted before is still there, the secrets go once the connection is open.
  await connections.connect(explorer, there, { password: 'yes', accept: 'SHA256:a' });
  assert.deepEqual([files.secrets, there.attempt], [[null, 'no', null, 'no', null, 'yes'], {}]);
});

test('by FTP, a certificate that cannot be verified is shown, and a new one says it changed', async () => {
  const { files, explorer, connections, there, hosts } = await open();
  Object.assign(hosts[0], { protocol: 'ftp', auth: 'password' });
  const cert = { fingerprint: 'AA', reason: 'selfSigned', previous: null };
  files.refusals = [{ kind: 'certificate', ...cert }, { kind: 'certificate', ...cert, previous: 'BB' }, { kind: 'auth', message: 'No.' }, { kind: 'auth', message: 'No.' }];
  const next = async () => (await connections.connect(explorer, there), there.phase);
  assert.deepEqual(await next(), { step: 'certificate', cert, changed: false });
  assert.equal((await next()).changed, true);
  assert.equal((await next()).step, 'password');
  hosts[0].auth = 'anonymous';
  assert.deepEqual(await next(), { step: 'failed', message: 'No.' });
});

test('a connection that opens once the pane shows another place is closed', async () => {
  const { files, explorer, connections, there } = await open();
  const connecting = connections.connect(explorer, there);
  goTo(there, { kind: 'local' }, '');
  assert.equal(await connecting, null);
  assert.deepEqual([files.asked, there.phase.step, there.remoteId], [['connect staging.example.com', 'disconnect 1'], 'ready', null]);
});

test('a pane whose connection is lost says so', async () => {
  const { files, explorer, connections, there, here } = await open();
  connections.follow(explorer);
  await connections.connect(explorer, there);
  files.cut(there.remoteId);
  assert.deepEqual([there.phase.step, there.remoteId, here.phase.step], ['lost', null, 'ready']);
});

// --- The folders

test('the selection stays in one folder, goes with it, or is what is asked for', async () => {
  const { files, explorer, folders, here } = await open();
  here.selected = ['app.js', 'dist'];
  here.current = 'app.js';
  files.local.delete('/home/me/app.js');
  await folders.list(explorer, here, '/home/me');
  assert.deepEqual([here.selected, here.current], [['dist'], null]);
  await folders.list(explorer, here, '/home/me/dist');
  assert.deepEqual(here.selected, []);
  await folders.list(explorer, here, '/home/me', { select: ['dist', 'gone'] });
  assert.deepEqual([here.selected, here.current, here.anchor], [['dist'], 'dist', 'dist']);
});

test('a folder that cannot be opened is said in the pane, or to the one who typed it', async () => {
  const { explorer, folders, here } = await open();
  assert.equal(await folders.list(explorer, here, '/nope', { keep: true }), '/nope does not exist.');
  assert.deepEqual([here.path, here.error, here.loading], ['/home/me', '', false]);
  assert.equal(await folders.list(explorer, here, '/nope'), null);
  assert.deepEqual([here.path, here.error, here.entries], ['/nope', '/nope does not exist.', []]);
});

test('an answer that comes after a newer one is dropped', async () => {
  const { files, explorer, folders, here } = await open();
  const { list } = files;
  let release;
  files.list = async (place, path) => (await new Promise((resolve) => (release = resolve)), list(place, path));
  const slow = folders.list(explorer, here, '/home/me/dist');
  files.list = list;
  await folders.list(explorer, here, '/home/me');
  release();
  await slow;
  assert.deepEqual([here.path, here.loading], ['/home/me', false]);
});

// --- The copies

test('a copy goes to the other pane, which lists it and selects it', async () => {
  const { files, explorer, transfers, here, there, said } = await connected();
  await transfers.copy(explorer, here, there, ['dist'], '/srv');
  const [t] = explorer.transfers;
  assert.deepEqual([t.title, t.route, t.state, t.relayed, t.to.color, said], ['dist', 'This machine → staging', 'done', false, '3', []]);
  assert.deepEqual([there.selected, files.asked], [['dist'], ['transfer skip']]);
});

test('a name already there is asked about, with its two versions', async () => {
  const { files, explorer, transfers, here, there, said, answers } = await connected();
  // Written again since the pane listed it.
  files.write(files.local, '/home/me/app.js', { size: 25, modified: 200 });
  answers.push('keepBoth');
  await transfers.copy(explorer, here, there, ['app.js', 'dist'], '/srv');
  assert.deepEqual(said[0], {
    taken: [{ name: 'app.js', dir: false }],
    others: 1,
    dest: '/srv',
    label: 'staging',
    onServer: true,
    example: 'app (1).js',
    versions: {
      there: { folder: '/srv', path: '/srv/app.js', label: 'staging', size: 10, modified: 100 },
      copied: { folder: '/home/me', path: '/home/me/app.js', label: 'This machine', size: 25, modified: 200 },
      age: 'newer',
    },
  });
  // Kept beside the one there: the selection has its new name.
  assert.deepEqual(there.selected, ['app (1).js', 'dist']);
});

test('no free name is promised for a folder the pane does not show', async () => {
  const { explorer, transfers, here, there, said } = await connected();
  there.path = '/srv/logs';
  await transfers.copy(explorer, here, there, ['app.js'], '/srv');
  assert.equal(said[0].example, null);
});

test('several names already there are listed; nothing starts when it is given up, or all skipped', async () => {
  const { files, explorer, transfers, here, there, said, answers } = await connected();
  files.write(files.servers.get('staging.example.com'), '/srv/dist');
  await transfers.copy(explorer, here, there, ['app.js', 'dist'], '/srv');
  // A folder on one side at least.
  assert.deepEqual([said[0].taken, said[0].versions, said[0].others], [[{ name: 'app.js', dir: false }, { name: 'dist', dir: true }], null, 0]);
  answers.push('skip');
  await transfers.copy(explorer, here, there, ['app.js', 'dist'], '/srv');
  assert.deepEqual([explorer.transfers, files.asked], [[], []]);
  answers.push('skip');
  await transfers.copy(explorer, here, there, ['app.js', '.env'], '/srv');
  assert.deepEqual(explorer.transfers[0].summary.skipped, ['app.js']);
});

test('files dropped from the system are copied from where they are, but not two of one name', async () => {
  const { files, explorer, transfers, there, said, answers } = await connected();
  files.write(files.local, '/tmp/app.js', { modified: 50 });
  assert.equal(await transfers.upload(explorer, there, ['/tmp/app.js', '/home/me/app.js'], '/srv'), 'app.js');
  assert.deepEqual(explorer.transfers, []);
  answers.push('replace');
  assert.equal(await transfers.upload(explorer, there, ['/tmp/app.js', '/home/me/dist'], '/srv'), null);
  assert.deepEqual([said[0].versions.copied.path, said[0].versions.age, explorer.transfers[0].title], ['/tmp/app.js', 'older', '2 items']);
  // Again, from where they were: the names are asked about again.
  answers.push('replace');
  await transfers.retry(explorer, explorer.transfers[0]);
  assert.deepEqual([said.length, explorer.transfers.length, explorer.transfers[0].from.paneKey], [2, 1, SYSTEM]);
});

test('the pace is written once a second, and a copy that stalls is said once', async () => {
  const { files, clock, explorer, transfers, here, there, said } = await connected();
  files.held = true;
  const copying = transfers.copy(explorer, here, there, ['dist'], '/srv');
  await settled();
  const [t] = explorer.transfers;
  assert.deepEqual([t.state, runningWith(explorer.transfers, there), runningWith(explorer.transfers, blank(9))], ['counting', [t], []]);
  files.report({ bytesTotal: 10_000 });
  assert.equal(t.state, 'copying');
  await clock.pass(1000);
  files.report({ bytesTotal: 10_000, bytesDone: 1000 });
  await clock.pass(1000);
  assert.equal(t.pace.rate, 500);
  await clock.pass(6000);
  assert.deepEqual([t.pace.stalled, said], [true, ['stalled dist']]);
  files.finish();
  await copying;
  assert.deepEqual([t.state, t.pace, t.average, clock.running], ['done', undefined, { rate: 125, ms: 8000 }, 0]);
});

test('how a copy that fails says it, and how it is run again', async () => {
  const { files, explorer, connections, transfers, here, there } = await connected();
  files.held = true;
  const end = async (why) => {
    const copying = transfers.copy(explorer, here, there, ['dist'], '/srv');
    await settled();
    files.finish(why);
    await copying;
    return explorer.transfers.at(-1);
  };
  assert.equal((await end({ kind: 'canceled' })).state, 'canceled');
  assert.equal((await end({ kind: 'other', message: 'The disk is full.' })).error, 'The disk is full.');
  const lost = await end({ kind: 'lost' });
  assert.deepEqual([lost.state, lost.error], ['failed', 'The connection to staging was lost. Connect again, then retry.']);
  assert.equal(explorer.transfers.filter(isOpen).length, 0);

  files.held = false;
  // From the folder it came from, whatever the pane shows now.
  here.path = '/home/me/dist';
  await transfers.retry(explorer, lost);
  assert.deepEqual([here.path, explorer.transfers.length, explorer.transfers.at(-1).state], ['/home/me', 3, 'done']);
  connections.disconnect(there);
  await assert.rejects(transfers.retry(explorer, explorer.transfers.at(-1)), new Error('Connect both panes first.'));
});

test('a copy that cannot start says why', async () => {
  const { files, explorer, transfers, here, there } = await connected();
  files.cut(there.remoteId);
  await assert.rejects(transfers.copy(explorer, here, there, ['dist'], '/srv'), new Error('The connection to the host was lost.'));
  assert.deepEqual(explorer.transfers, []);
});

test('a move leaves what the folder has already, and every pane there is listed again', async () => {
  const { files, explorer, folders, transfers, here } = await open();
  files.write(files.local, '/home/me/dist/app.js');
  const other = blank(3, { location: { kind: 'local' } });
  explorer.panes.push(other);
  await folders.list(explorer, other, '/home/me/dist');
  assert.deepEqual(await transfers.move(explorer, here, ['app.js', '.env'], '/home/me/dist'), ['app.js']);
  assert.deepEqual([here.entries.map((e) => e.name).sort(), other.selected], [['app.js', 'dist'], ['app.js', '.env']]);
  await assert.rejects(transfers.move(explorer, here, ['app.js'], '/nope'), new Error('/nope does not exist.'));
});

// --- The files opened in another program

const how = { rules: [{ match: '.log', program: 'code' }], editor: 'notepad' };

/** `app.js` of the server, opened. */
async function edited() {
  const module = await connected();
  await module.copies.open(module.explorer, module.there, entry(module.there, 'app.js'), how);
  const [watch] = module.explorer.watches;
  /** Saves the copy, and lets the time go by. */
  const save = async (size) => {
    module.files.write(module.files.local, watch.copy, { size, modified: size });
    await module.clock.pass(3000);
  };
  return { ...module, watch, save, server: module.files.servers.get('staging.example.com') };
}

test('a file opens in its program: of this machine where it is, of a server from a copy', async () => {
  const { files, explorer, copies, here, there } = await connected();
  await copies.open(explorer, here, entry(here, 'app.js'), how);
  await copies.open(explorer, here, entry(here, 'app.js'), { ...how, program: 'vim' });
  await copies.open(explorer, there, entry(there, 'app.js'), how);
  assert.deepEqual(files.opened, ['/home/me/app.js in notepad', '/home/me/app.js in vim', '/copies/1/app.js in notepad']);
  assert.deepEqual([explorer.watches.length, explorer.opening, explorer.transfers], [1, [], []]);
  await assert.rejects(copies.open(explorer, here, entry(here, 'app.js'), { ...how, program: 'missing' }), new Error('No program named missing was found.'));
});

test('a file being downloaded is not downloaded twice, and one whose connection is lost says so', async () => {
  const { files, explorer, copies, there } = await connected();
  const app = entry(there, 'app.js');
  files.held = true;
  const opening = copies.open(explorer, there, app, how);
  await settled();
  assert.deepEqual(explorer.opening, ['2:/srv/app.js']);
  await copies.open(explorer, there, app, how);
  files.finish({ kind: 'lost' });
  await assert.rejects(opening, new Error('The connection to staging was lost. Connect again, then open it again.'));
  assert.deepEqual([files.asked.length, explorer.opening, explorer.watches], [1, [], []]);
});

test('a save waits to be sent, asked about once it is over', async () => {
  const { files, clock, explorer, copies, there, watch, save, said } = await edited();
  await clock.pass(5000);
  assert.deepEqual([said, watch.pending], [[], false]);
  files.write(files.local, watch.copy, { size: 20 });
  await clock.pass(1000);
  assert.deepEqual(said, []);
  await clock.pass(5000);
  assert.deepEqual([said, watch.pending, explorer.transfers.map((t) => [t.state, t.route, t.dest])], [['saved app.js'], true, [['waiting', 'This machine → staging', '/srv']]]);
  // Saved again: asked again, in the same row.
  await save(30);
  assert.deepEqual([said.length, explorer.transfers.length], [2, 1]);
  // Opened again: from the copy that holds the changes.
  await copies.open(explorer, there, entry(there, 'app.js'), how);
  assert.deepEqual(files.asked, ['transfer replace']);
});

test('the changes are sent to the server, and the next ones wait again', async () => {
  const { explorer, copies, server, watch, save, said } = await edited();
  await save(20);
  const [t] = explorer.transfers;
  assert.equal(await copies.send(explorer, t), true);
  assert.deepEqual([t.state, server.get('/srv/app.js').size, watch.pending], ['done', 20, false]);
  await save(30);
  assert.deepEqual([watch.pending, explorer.transfers.length], [true, 2]);
  await copies.send(explorer, explorer.transfers[1]);
  // What was sent is what the server holds: no question.
  assert.deepEqual([server.get('/srv/app.js').size, said], [30, ['saved app.js', 'saved app.js']]);
});

test('a file that changed on the server is asked about before it is replaced', async () => {
  const { files, explorer, copies, server, watch, save, said, answers } = await edited();
  await save(20);
  files.write(server, '/srv/app.js', { size: 99, modified: 500 });
  const [t] = explorer.transfers;
  // Given up: the changes still wait.
  assert.equal(await copies.send(explorer, t), false);
  assert.deepEqual([said.at(-1), t.state, watch.pending], [{ watch, unread: false, when: 500 }, 'waiting', true]);
  answers.push('keepBoth');
  await copies.send(explorer, t);
  assert.deepEqual([server.get('/srv/app.js').size, server.get('/srv/app (1).js').size, watch.pending], [99, 20, false]);
  // The file there is still not the one opened: asked again.
  await save(30);
  answers.push('replace');
  await copies.send(explorer, explorer.transfers[1]);
  assert.deepEqual([said.at(-1).when, server.get('/srv/app.js').size], [500, 30]);
});

test('a file that cannot be read is asked about, one that is gone is not', async () => {
  const { files, explorer, copies, server, save, said, answers } = await edited();
  await save(20);
  files.unreadable.add('/srv/app.js');
  await copies.send(explorer, explorer.transfers[0]);
  assert.deepEqual([said.at(-1).unread, said.at(-1).when], [true, null]);
  files.unreadable.clear();
  server.delete('/srv/app.js');
  await copies.send(explorer, explorer.transfers[0]);
  assert.deepEqual([said.length, answers, server.get('/srv/app.js').size], [2, [], 20]);
});

test('a send that is stopped waits again, whether it had started copying or not', async () => {
  const { files, explorer, copies, save } = await edited();
  await save(20);
  const [t] = explorer.transfers;
  const checking = copies.send(explorer, t);
  assert.equal(t.state, 'counting');
  assert.equal(copies.interrupt(t), true);
  await checking;
  assert.deepEqual([t.state, files.asked], ['waiting', ['transfer replace']]);
  files.held = true;
  const sending = copies.send(explorer, t);
  await settled();
  assert.equal(copies.interrupt(t), false);
  await files.cancelTransfer(t.id);
  await sending;
  assert.equal(t.state, 'waiting');
});

test('a send without its connection fails, and is sent again once it is back', async () => {
  const { files, explorer, connections, copies, there, server, save } = await edited();
  await save(20);
  connections.disconnect(there);
  const [t] = explorer.transfers;
  await copies.send(explorer, t);
  assert.deepEqual([t.state, t.error], ['failed', 'The connection to staging was lost. Connect again, then retry.']);
  await connections.connect(explorer, there);
  await copies.send(explorer, t);
  assert.deepEqual([t.state, t.error, server.get('/srv/app.js').size, files.held], ['done', '', 20, false]);
});

test('a file is no longer watched: its row goes, and the copy with changes stays on quitting', async () => {
  const { files, clock, explorer, copies, there, watch, save } = await edited();
  files.write(files.servers.get('staging.example.com'), '/srv/b.log');
  await copies.open(explorer, there, { name: 'b.log', dir: false }, how);
  assert.equal(files.opened.at(-1), '/copies/2/b.log in code');
  await save(20);
  copies.stop(explorer, [watch]);
  assert.deepEqual([explorer.watches.map((w) => w.name), explorer.transfers], [['b.log'], []]);
  await copies.clean(explorer);
  assert.deepEqual([files.local.has('/copies/1/app.js'), files.local.has('/copies/2/b.log')], [true, false]);
  // Nothing to watch: the copies are not read any more.
  copies.stop(explorer, explorer.watches);
  await clock.pass(2000);
  assert.equal(clock.running, 0);
});

test('what is said of the changes not sent', () => {
  const w = (name) => ({ name, label: 'staging', copy: `/copies/${name}`, pending: true });
  assert.equal(unsentSentence([w('a')], 'Leaving stops watching'), 'a was changed and not sent to staging. Leaving stops watching it; your copy stays at /copies/a.');
  assert.equal(unsentSentence([w('a'), w('b')], 'Leaving stops watching').split('\n').length, 3);
  assert.equal(unsentSentence([], ''), '');
  assert.deepEqual(unsentLines([w('a'), { ...w('b'), pending: false }]), ['Changes to a were not sent to staging. Your copy stays at /copies/a.']);
});

test('“Always open … with it” replaces the exception where it stands', () => {
  const rules = [{ match: 'conf', program: 'vim' }, { match: '.log', program: 'less' }];
  assert.deepEqual(withException(rules, '.conf', 'code'), [{ match: 'conf', program: 'code' }, rules[1]]);
  assert.deepEqual(withException(rules, 'Dockerfile', 'code').at(-1), { match: 'Dockerfile', program: 'code' });
});
