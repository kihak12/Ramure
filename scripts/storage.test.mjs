// Tests of what the interface keeps from one launch to the next (src/secondary/storage/settings.ts):
// what a version of Ramure wrote, the next ones read. Run by `npm test`: Node reads the TypeScript
// files as they are.
import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';
import { storage } from '../src/secondary/storage/settings.ts';

let kept;
beforeEach(() => {
  kept = new Map();
  globalThis.localStorage = { getItem: (key) => kept.get(key) ?? null, setItem: (key, text) => void kept.set(key, text) };
});

/** What Ramure 0.7.0 wrote, by key, and the value it means. */
const WRITTEN = {
  settings: ['ramure.settings', '{"limit":5000,"theme":"dark"}', { limit: 5000, theme: 'dark' }],
  keys: ['ramure.keys', '{"palette":"Ctrl+P"}', { palette: 'Ctrl+P' }],
  module: ['ramure.module', 'files', 'files'],
  files: ['ramure.files', '[{"location":{"kind":"local"},"path":"/srv"}]', [{ location: { kind: 'local' }, path: '/srv' }]],
  tabs: ['ramure.tabs', '{"paths":["/srv/app"],"active":0}', { paths: ['/srv/app'], active: 0 }],
  recents: ['ramure.recents', '[{"path":"/srv/app","name":"app","at":1}]', [{ path: '/srv/app', name: 'app', at: 1 }]],
  sidebar: ['ramure.sidebar', '["tags"]', ['tags']],
  layout: ['ramure.layout', '{"sidebar":204,"terminal":null}', { sidebar: 204, terminal: null }],
  // Plain text, not JSON.
  cloneDir: ['ramure.cloneDir', 'C:\\Users\\ada\\Projects', 'C:\\Users\\ada\\Projects'],
  repo: ['ramure.repo', '/srv/app', '/srv/app'],
};

for (const [name, [key, text, value]] of Object.entries(WRITTEN)) {
  test(`${name}: read as the version 0.7.0 wrote it, and written the same way`, () => {
    kept.set(key, text);
    assert.deepEqual(storage.read(name), value);
    kept.clear();
    storage.write(name, value);
    assert.deepEqual([...kept], [[key, text]]);
  });
}

test('nothing kept, or a value that cannot be read: null', () => {
  assert.equal(storage.read('settings'), null);
  kept.set('ramure.settings', '{"limit":');
  assert.equal(storage.read('settings'), null);
});

test('a storage that refuses: nothing is read, and a write says nothing', () => {
  const refuse = () => {
    throw new Error('denied');
  };
  globalThis.localStorage = { getItem: refuse, setItem: refuse };
  assert.equal(storage.read('module'), null);
  storage.write('module', 'git');
});
