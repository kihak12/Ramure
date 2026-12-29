// Tests of the settings (src/domain/settings/model/settings.ts, guidelines, 9.18): how what an older
// version kept is read. Run by `npm test`: Node reads the TypeScript files as they are.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { DEFAULTS, moduleAtLaunch, settingsFrom, START_MODULES } from '../src/domain/settings/model/settings.ts';

test('nothing kept: the values by default, in an object of its own', () => {
  const settings = settingsFrom(null);
  assert.deepEqual(settings, DEFAULTS);
  settings.limit = 100;
  assert.equal(DEFAULTS.limit, 10000);
});

test('a setting that did not exist yet takes its value by default, the others stay', () => {
  const kept = { limit: 0, theme: 'dark', openWith: [{ match: '.md', program: 'typora' }] };
  assert.deepEqual(settingsFrom(kept), { ...DEFAULTS, ...kept });
});

test('a color theme kept under its former name is read under its new one', () => {
  const read = (palette) => settingsFrom({ palette }).palette;
  assert.deepEqual(['ardoise', 'encre', 'sous-bois', 'braise'].map(read), ['slate', 'ink', 'undergrowth', 'ember']);
  assert.equal(read('ember'), 'ember');
});

test('a module or a style of icons that does not exist gives the value by default', () => {
  const settings = settingsFrom({ startModule: 'mail', fileIcons: 'photo' });
  assert.deepEqual([settings.startModule, settings.fileIcons], ['last', 'outline']);
  assert.deepEqual(START_MODULES.map((startModule) => settingsFrom({ startModule }).startModule), START_MODULES);
  assert.equal(settingsFrom({ fileIcons: 'solid' }).fileIcons, 'solid');
});

test('the module at launch: the one chosen, else the one shown last, else the repositories', () => {
  assert.equal(moduleAtLaunch({ startModule: 'ssh' }, 'files'), 'ssh');
  assert.equal(moduleAtLaunch({ startModule: 'last' }, 'files'), 'files');
  assert.equal(moduleAtLaunch({ startModule: 'last' }, null), 'git');
  assert.equal(moduleAtLaunch({ startModule: 'last' }, 'mail'), 'git');
});
