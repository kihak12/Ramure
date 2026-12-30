// Tests of the open terminals (src/domain/sessions; guidelines, 9.15): the tunnels of a session, what
// runs in the local terminals, the names of the logs; and of the account a kept password belongs to
// (src/domain/hosts). The sessions are those of src/secondary/memory.
// Run by `npm test`: Node reads the TypeScript files as they are.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { lastOfAccount, passwordOf } from '../src/domain/hosts/model/account.ts';
import { fileName, header, resumed } from '../src/domain/sessions/model/log.ts';
import { freeTitle } from '../src/domain/sessions/model/session.ts';
import { changed, connectionsOf, noTunnels, pausedSentence, runningOf, tunnelsOf } from '../src/domain/sessions/model/tunnels.ts';
import { LocalTerminals } from '../src/domain/sessions/use_cases/localTerminals.ts';
import { Tunnels } from '../src/domain/sessions/use_cases/tunnels.ts';
import { MemorySessions } from '../src/secondary/memory/sessions.ts';
import { MemoryIds, settled } from '../src/secondary/memory/system.ts';

const tunnel = (id, rest = {}) => ({ id, name: '', kind: 'local', listenPort: 5432, targetHost: 'localhost', targetPort: 5432, bindAny: false, autostart: false, ...rest });

/** A session on `staging`, whose book has the tunnels `kept`. */
function open(...kept) {
  const core = new MemorySessions();
  const tunnels = new Tunnels(core, new MemoryIds());
  const host = { id: 'h', alias: 'staging', hostname: 'staging.example.com', tunnels: kept };
  const said = [];
  const session = { kind: 'ssh', host, title: 'staging', tunnels: noTunnels('g') };
  const all = {
    hosts: [host],
    sessions: [session],
    refuses: '',
    hostOf: (s) => all.hosts.find((h) => h.id === s.host.id) ?? null,
    save: async (saved) => {
      if (all.refuses) return all.refuses;
      all.hosts = all.hosts.map((h) => (h.id === saved.id ? saved : h));
      tunnels.followHost(all, saved);
      return saved;
    },
    talk: {
      failed: (group, t, why) => said.push(`failed ${group}:${t.id} ${why}`),
      settled: () => {},
      notStopped: (why) => said.push(`not stopped ${why}`),
    },
  };
  tunnels.follow(all);
  const rows = () => tunnelsOf(session, all.hostOf(session));
  const states = () => Object.fromEntries(rows().map((row) => [row.tunnel.id, row.state.state]));
  return { core, tunnels, all, session, said, rows, states };
}

test('the first connection starts the tunnels that start with the session, once', async () => {
  const { core, tunnels, all, session, states } = open(tunnel('db', { autostart: true }), tunnel('web'));
  assert.deepEqual(states(), { db: 'stopped', web: 'stopped' });
  tunnels.startAll(all, session);
  assert.equal(states().db, 'starting');
  await settled();
  tunnels.startAll(all, session);
  assert.deepEqual([core.asked, states()], [['start db for staging in g'], { db: 'listening', web: 'stopped' }]);
});

test('after a lost connection, the tunnels of the session and those stopped are as they were', async () => {
  const { core, tunnels, all, session, states } = open(tunnel('db', { autostart: true }), tunnel('web', { autostart: true }));
  tunnels.startAll(all, session);
  await tunnels.add(all, session, tunnel('tmp'), false);
  await tunnels.stop(all, session, 'web');
  tunnels.closeAll(session, true);
  assert.deepEqual([core.listening.size, session.tunnels.live, states()], [0, false, { db: 'stopped', web: 'stopped', tmp: 'stopped' }]);
  tunnels.startAll(all, session);
  await settled();
  // Another group: what is still said of the old one is not heard.
  core.say('g', 'db', { state: 'failed', error: 'Late.' });
  // Nor does saving the host start what the user stopped.
  await all.save({ ...all.hosts[0] });
  await settled();
  assert.deepEqual(states(), { db: 'listening', web: 'stopped', tmp: 'listening' });
  // The end of the session: the next one starts afresh.
  tunnels.closeAll(session, false);
  tunnels.startAll(all, session);
  await settled();
  assert.deepEqual(states(), { db: 'listening', web: 'listening' });
});

test('a tunnel that fails is said once, and again after a new start', async () => {
  const { core, tunnels, all, session, said, states } = open(tunnel('db'));
  core.fails.set('start db', 'The port is taken.');
  tunnels.startAll(all, session);
  await tunnels.start(all, session, tunnel('db'));
  core.say('g', 'db', { state: 'failed', error: 'The port is taken.' });
  assert.deepEqual([said, states().db], [['failed g:db The port is taken.'], 'failed']);
  await tunnels.start(all, session, tunnel('db'));
  assert.equal(said.length, 2);
});

test('what the core says late of a tunnel stopped or removed is not heard', async () => {
  const { core, tunnels, all, session, states } = open(tunnel('db', { autostart: true }));
  tunnels.startAll(all, session);
  await tunnels.add(all, session, tunnel('tmp'), false);
  await settled();
  await tunnels.stop(all, session, 'db');
  core.say('g', 'db', { state: 'listening', connections: 2 });
  await tunnels.remove(all, session, 'tmp');
  core.say('g', 'tmp', { state: 'stopped' });
  assert.deepEqual([states(), Object.keys(session.tunnels.states), session.tunnels.stopped], [{ db: 'stopped' }, ['db'], ['db']]);
});

test('a tunnel that cannot be stopped is said', async () => {
  const { core, tunnels, all, session, said } = open(tunnel('db', { autostart: true }));
  tunnels.startAll(all, session);
  core.fails.set('stop db', 'No answer.');
  await tunnels.stop(all, session, 'db');
  assert.deepEqual(said, ['not stopped No answer.']);
});

test('a tunnel added is saved on the host when asked, and started once', async () => {
  const { core, tunnels, all, session, rows } = open();
  tunnels.startAll(all, session);
  assert.equal(await tunnels.add(all, session, tunnel('db', { autostart: true }), true), null);
  assert.deepEqual([core.asked, rows().map((r) => [r.tunnel.id, r.own])], [['start db for staging in g'], [['db', false]]]);
  all.refuses = 'The host could not be saved.';
  assert.equal(await tunnels.add(all, session, tunnel('web'), true), 'The host could not be saved.');
  assert.equal(rows().length, 1);
  // Not connected yet: it starts with the session.
  const other = open();
  await other.tunnels.add(other.all, other.session, tunnel('db'), false);
  assert.deepEqual([other.core.asked, other.rows()[0].own], [[], true]);
});

test('a tunnel changed starts again if it has to, and stays stopped if it was', async () => {
  const { core, tunnels, all, session, rows } = open();
  tunnels.startAll(all, session);
  await tunnels.add(all, session, tunnel('db'), false);
  await tunnels.change(all, session, tunnel('db', { name: 'Database' }), false);
  assert.equal(core.asked.length, 1);
  await tunnels.change(all, session, tunnel('db', { listenPort: 5433 }), false);
  assert.equal(core.asked.length, 2);
  await tunnels.stop(all, session, 'db');
  await tunnels.change(all, session, tunnel('db', { listenPort: 5434 }), false);
  assert.deepEqual([core.asked.length, rows()[0].tunnel.listenPort], [3, 5434]);
  // It moves to the host.
  await tunnels.change(all, session, tunnel('db'), true);
  assert.deepEqual([rows().map((r) => r.own), session.tunnels.own], [[false], []]);
  assert.equal(changed(tunnel('db'), tunnel('db', { autostart: true, name: 'x' })), false);
});

test('the open sessions follow their host once it is saved', async () => {
  const { core, tunnels, all, session, states } = open(tunnel('gone', { autostart: true }), tunnel('moved', { autostart: true }), tunnel('same', { autostart: true }));
  tunnels.startAll(all, session);
  await settled();
  core.asked.length = 0;
  await all.save({ ...all.hosts[0], tunnels: [tunnel('moved', { listenPort: 1, autostart: true }), tunnel('same', { autostart: true }), tunnel('new', { autostart: true }), tunnel('idle')] });
  await settled();
  assert.deepEqual(core.asked, ['stop gone in g', 'start moved for staging in g', 'start new for staging in g']);
  assert.deepEqual([states(), session.tunnels.stopped], [{ moved: 'listening', same: 'listening', new: 'listening', idle: 'stopped' }, []]);
});

test('what a lost connection or a closing tab stops', () => {
  const row = (state, connections = 0) => ({ state: { state, connections } });
  const rows = [row('listening', 2), row('waiting', 1), row('stopped'), row('failed')];
  assert.deepEqual([connectionsOf(rows), runningOf(rows).length], [3, 2]);
  assert.equal(pausedSentence(rows), '2 tunnels are paused. Connections in progress are cut.');
  assert.equal(pausedSentence(rows.slice(1)), '1 tunnel is paused. Connections in progress are cut.');
  assert.equal(pausedSentence(rows.slice(2)), '');
  // The host left the book: the session keeps the tunnels it opened with.
  assert.deepEqual(tunnelsOf({ kind: 'ssh', host: { tunnels: [tunnel('db')] }, tunnels: noTunnels('g') }, null).map((r) => r.tunnel.id), ['db']);
  assert.deepEqual(tunnelsOf({ kind: 'local', host: {} }, null), []);
});

test('what runs in the local terminals, when it can be known', async () => {
  const core = new MemorySessions();
  const terminals = new LocalTerminals(core);
  core.programs = new Map([[1, true], [2, false], [3, null]]);
  const sessions = [1, 2, 3].map((localId) => ({ kind: 'local', localId }));
  assert.deepEqual(await terminals.running([...sessions, { kind: 'local' }, { kind: 'ssh' }]), { programs: 1, unknown: 1 });
  core.fails.set('busy', 'No answer.');
  assert.deepEqual(await terminals.running(sessions), { programs: 0, unknown: 3 });
  assert.deepEqual(await terminals.running([{ kind: 'ssh' }]), { programs: 0, unknown: 0 });
});

test('a new local terminal takes the smallest free number', () => {
  const local = (title) => ({ kind: 'local', title });
  assert.equal(freeTitle([]), 'Terminal');
  assert.equal(freeTitle([local('Terminal'), local('Terminal 3')]), 'Terminal 2');
  assert.equal(freeTitle([{ kind: 'ssh', title: 'Terminal' }]), 'Terminal');
});

test('the file of a log, its first line, and the line of a connection that came back', () => {
  const at = new Date(2026, 10, 9, 23, 5, 7);
  assert.equal(fileName('test server/1', at), 'test_server_1_2026-11-09_23-05-07.log');
  assert.equal(fileName('..', at), 'session_2026-11-09_23-05-07.log');
  assert.equal(header('Log of staging', at), 'Log of staging, started Nov 9, 2026 at 11:05 PM');
  assert.equal(resumed(new Date(2026, 10, 9, 0, 5)), '— connection lost, resumed at 12:05 AM —');
});

test('a kept password goes with the last host of its account', () => {
  const host = (id, rest) => ({ id, protocol: 'ssh', hostname: 'h', port: 0, user: '', encryption: 'explicit', ...rest });
  assert.deepEqual(passwordOf(host('a'), 'me'), { kind: 'password', user: 'me', host: 'h', port: 22 });
  assert.deepEqual(passwordOf(host('a', { protocol: 'ftp', encryption: 'none' }), 'me'), { kind: 'ftpPassword', user: '', host: 'h', port: 21, tls: false });
  const book = [host('a'), host('b', { user: 'me', port: 22 }), host('c', { protocol: 'ftp' }), host('d', { protocol: 'ftp', encryption: 'none' })];
  assert.deepEqual(book.map((h) => lastOfAccount(h, book, 'me')), [false, false, true, true]);
});
