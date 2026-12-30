// Tests of what the interface asks of the core (src/secondary/tauri): each method of an adapter
// calls a command that exists, with its arguments, and each event listened to is one the core sends.
// The core writes the list in src-tauri/frozen/interface.txt, which `cargo test` keeps right.
// Run by `npm test`: Node reads the TypeScript files as they are.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { desktop } from '../src/secondary/tauri/desktop.ts';
import { files } from '../src/secondary/tauri/files.ts';
import { forge } from '../src/secondary/tauri/forge.ts';
import { git } from '../src/secondary/tauri/git.ts';
import { hosts } from '../src/secondary/tauri/hosts.ts';
import { sessions } from '../src/secondary/tauri/sessions.ts';

const frozen = readFileSync(new URL('../src-tauri/frozen/interface.txt', import.meta.url), 'utf8').replaceAll('\r\n', '\n');
const [commandLines, eventLines] = frozen.split('\nEvents\n').map((part) => part.split('\n').filter((line) => line && line !== 'Commands'));

/** The commands of the core: for each argument, as the interface writes it, whether it may be left out. */
const commands = new Map(
  commandLines.map((line) => {
    const [, name, args] = line.match(/^(\w+)\((.*?)\)(?: -> .*)?$/);
    const list = args.split(/, (?=\w+: )/).filter(Boolean).map((arg) => arg.split(': '));
    return [name, new Map(list.map(([arg, type]) => [arg.replace(/_(\w)/g, (_, c) => c.toUpperCase()), type.startsWith('Option<')]))];
  }),
);

/** What the adapters ask of Tauri, in order. */
let asked = [];
globalThis.window = {
  __TAURI_INTERNALS__: {
    transformCallback: (run) => (heard.push(run), heard.length),
    invoke: async (command, args) => (asked.push({ command, args }), command === 'ssh_defaults' ? { user: 'ada' } : null),
  },
  __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener() {} },
};
/** What Tauri can call back: the channels, and who listens to the events. */
let heard = [];

const place = { kind: 'local' };
const none = () => {};
/** A call of each method of each adapter. */
const CALLS = {
  git: {
    adapter: git,
    calls: { init: ['/srv/app'], clone: ['https://example.org/app.git', '/srv/app', none], cancelClone: [] },
    // Tested below: its methods are those of a repository.
    apart: ['at'],
  },
  repository: {
    adapter: git.at('/srv/app'),
    calls: {
      log: [100],
      status: [],
      refs: [],
      lastFetch: [],
      commitDetail: ['1de100d', null],
      fileDiff: [{ path: 'a', oldPath: null, kind: 'untracked' }, false],
      commitDiff: ['1de100d', null, { path: 'a', oldPath: 'b', kind: 'renamed' }],
      stashDiff: [0],
      headMessage: [],
      stage: [['a']],
      unstage: [['a']],
      applyLines: ['@@', [1], false],
      discard: [['a'], ['b']],
      commit: ['Add a page', false],
      conflict: ['a'],
      writeConflict: ['a', 'text', '1 2 3'],
      resolve: ['a', 'ours'],
      sync: ['pull', 'rebase'],
      refOp: [{ op: 'switch', name: 'main' }],
      remoteRelation: ['origin/main'],
      switchBlockers: ['main', false],
      history: [{ op: 'merge', target: 'topic' }],
      operate: ['continue'],
      auditBranches: [null],
      deleteBranches: [[]],
      rebasePlan: ['1de100d'],
      rebaseInteractive: [null, []],
      reword: ['1de100d', 'Add a page'],
      mark: [{ index: false, snapshot: false, name: null }],
      snapshot: [['a'], ['b']],
      undo: [{ kind: 'discard', files: [] }, false],
    },
  },
  hosts: {
    adapter: hosts,
    calls: {
      list: [],
      save: [{}],
      delete: ['h1'],
      defaultUser: [],
      importConfig: [],
      previewImport: ['putty', '/sessions'],
      applyImport: [[0], true],
      exportFile: [['h1'], '/hosts.json'],
      previewExport: [null],
      exportConfig: [['h1']],
      undoExport: [{ count: 1, backup: null, written: 'Host web' }],
      keys: [],
      generateKey: ['id_ed25519', '', 'ada'],
      importKey: ['/id_ed25519'],
      keyringAvailable: [],
      secretsHeld: [[]],
      forgetSecret: [{ kind: 'passphrase', path: '/id_ed25519' }],
      certificateTrusted: ['example.org', 21],
      forgetCertificate: ['example.org', 21],
    },
  },
  sessions: {
    adapter: sessions,
    calls: {
      connect: [{}, none],
      test: [{}],
      openLocal: [{ cols: 80, rows: 24, cwd: null, journal: null }, none],
      busy: [[1]],
      journalFolder: [],
      openJournalFolder: ['/logs'],
      startJournal: ['local:1', {}],
      stopJournal: ['local:1'],
      startTunnel: ['tab-1', 'web', {}],
      stopTunnel: ['tab-1', 't1'],
      closeTunnels: ['tab-1'],
      onTunnel: [none],
    },
    apart: ['local', 'remote'],
  },
  'local terminals': { adapter: sessions.local, calls: { write: [1, 'ls'], resize: [1, 80, 24], close: [1], onClosed: [none] } },
  'remote terminals': { adapter: sessions.remote, calls: { write: [1, 'ls'], resize: [1, 80, 24], close: [1], onClosed: [none] } },
  files: {
    adapter: files,
    calls: {
      connectSftp: [{}],
      connectFtp: [{}],
      testFtp: [{}, ''],
      disconnect: [1],
      onClosed: [none],
      home: [place],
      list: [place, '/srv'],
      existing: [place, '/srv', ['a']],
      stamp: [place, '/srv/a'],
      createFolder: [place, '/srv', 'b'],
      createFile: [place, '/srv', 'a'],
      rename: [place, '/srv/a', 'b'],
      move: [place, ['/srv/a'], '/tmp'],
      remove: [place, ['/srv/a']],
      transfer: [{}],
      cancelTransfer: [7],
      dragged: [],
      onDragged: [none],
      onDropped: [none],
    },
  },
  forge: {
    adapter: forge,
    calls: { instances: [], tokenPage: ['git.example.org'], connect: [{}], cancel: [], disconnect: ['https://git.example.org'] },
  },
  desktop: {
    adapter: desktop,
    calls: {
      openFolder: ['/srv'],
      openFile: ['/srv/a', null, 'code'],
      openWeb: ['https://git.example.org'],
      programFound: ['code'],
      ides: [],
      ideAt: ['/usr/bin/code'],
      openInIde: [['code', '{folder}'], '/srv'],
      newCopyFolder: [],
      cleanCopies: [['/tmp/copy']],
      fileStamp: ['/tmp/copy/a'],
      clipboardText: [],
      icon: [],
      readImage: ['/logo.png'],
      setIcon: ['logo.png', []],
      clearIcon: [true],
      restoreIcon: [],
      updateInfo: [],
      checkUpdate: [],
      downloadUpdate: [none],
      cancelUpdate: [],
      installUpdate: [],
    },
    // Not commands of the core: the paths of Tauri.
    apart: ['homeFolder', 'pathIn'],
  },
};

/** What a call asked of Tauri. */
async function asks(adapter, method, args) {
  asked = [];
  heard = [];
  await adapter[method](...args);
  assert.equal(asked.length, 1, `${method} asks one thing`);
  return asked[0];
}

const used = { commands: new Set(), events: new Set() };

for (const [name, { adapter, calls, apart = [] }] of Object.entries(CALLS)) {
  test(`${name}: every method is one of this list`, () => {
    assert.deepEqual(Object.keys(adapter).filter((method) => !apart.includes(method)).sort(), Object.keys(calls).sort());
  });
  for (const [method, args] of Object.entries(calls)) {
    test(`${name}: ${method} is what the core expects`, async () => {
      const { command, args: given } = await asks(adapter, method, args);
      if (command === 'plugin:event|listen') {
        used.events.add(given.event);
        assert.ok(eventLines.includes(given.event), `the core sends no event ${given.event}`);
        return;
      }
      used.commands.add(command);
      const expected = commands.get(command);
      assert.ok(expected, `the core has no command ${command}`);
      for (const arg of Object.keys(given ?? {})) assert.ok(expected.has(arg), `${command} takes no ${arg}`);
      for (const [arg, optional] of expected) assert.ok(optional || given?.[arg] !== undefined, `${command} needs ${arg}`);
    });
  }
}

test('every command and every event of the core is used', () => {
  assert.deepEqual([...commands.keys()].filter((name) => !used.commands.has(name)), []);
  assert.deepEqual(eventLines.filter((name) => !used.events.has(name)), []);
});

test('an optional argument keeps its name: an unknown one would be ignored without a word', async () => {
  const args = async (method, ...given) => (await asks(git.at('/srv/app'), method, given)).args;
  assert.deepEqual(await args('sync', 'pull', 'rebase'), { repo: '/srv/app', action: 'pull', pullMode: 'rebase' });
  assert.deepEqual(await args('fileDiff', { path: 'a', oldPath: 'b', kind: 'renamed' }, true), { repo: '/srv/app', path: 'a', oldPath: 'b', staged: true, untracked: false });
  assert.equal((await args('fileDiff', { path: 'a', oldPath: null, kind: 'untracked' }, false)).untracked, true);
  const undone = async (backup) => (await asks(hosts, 'undoExport', [{ count: 1, backup, written: 'Host web' }])).args;
  assert.deepEqual([await undone(null), await undone('/config.bak')], [{ written: 'Host web', hadBackup: false }, { written: 'Host web', hadBackup: true }]);
  assert.equal(await hosts.defaultUser(), 'ada');
});

test('what the core sends reaches who asked, without the envelope of Tauri', async () => {
  const said = [];
  const say = (what) => said.push(what);
  /** What the core would send on the channel, or as the event. */
  const send = async (adapter, method, args, message) => {
    await asks(adapter, method, args);
    heard.at(-1)(message);
  };
  await send(files, 'onClosed', [say], { event: 'sftp-closed', payload: { id: 3 } });
  await send(files, 'onDropped', [say], { event: 'files-dropped', payload: ['/a'] });
  await send(sessions, 'onTunnel', [say], { event: 'tunnel-state', payload: { group: 'tab-1' } });
  await send(sessions.local, 'onClosed', [say], { event: 'local-closed', payload: { id: 1 } });
  assert.deepEqual(said.splice(0), [3, ['/a'], { group: 'tab-1' }, { id: 1 }]);

  await send(git, 'clone', ['url', '/srv/app', say], { index: 0, message: 'Receiving objects: 4%' });
  await send(files, 'transfer', [{}, say], { index: 0, message: { filesDone: 1 } });
  assert.deepEqual(said.splice(0), ['Receiving objects: 4%', { filesDone: 1 }]);

  // A terminal writes raw bytes, or a list of numbers when there are few.
  await send(sessions, 'connect', [{}, say], { index: 0, message: new Uint8Array([108, 115]).buffer });
  await send(sessions, 'openLocal', [{}, say], { index: 0, message: [108, 115] });
  assert.deepEqual(said.splice(0), [new Uint8Array([108, 115]), new Uint8Array([108, 115])]);
});
