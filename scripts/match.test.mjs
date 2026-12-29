// Tests of what a filter field finds (src/primary/ui/match.ts, guidelines 9.3). Run by `npm test`:
// Node reads the TypeScript file as it is.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fold, isSeparator, matches, needleOf } from '../src/primary/ui/match.ts';
import { hostTexts } from '../src/domain/hosts/model/types.ts';

const finds = (typed, ...texts) => matches(needleOf(typed), ...texts);

test('a space stands for any separator of a name', () => {
  for (const name of ['add-a-modal', 'add_a_modal', 'feature/add-a-modal', 'add.a.modal', 'add a modal']) {
    assert.ok(finds('add a', name), name);
  }
  assert.ok(!finds('add a', 'add-network'));
  assert.ok(!finds('add a', 'addamodal'));
});

test('a separator typed stands for any other, and a run of them counts as one', () => {
  assert.ok(finds('feature-add', 'feature/add-x'));
  assert.ok(finds('origin/main', 'origin/main'));
  assert.ok(finds('add a', 'add--a__modal'));
  assert.ok(finds('add  -  a', 'add-a-modal'));
  assert.ok(finds('ctrl f', 'Ctrl + F'));
  assert.ok(finds('ctrl+shift+f', 'Ctrl + Shift + F'));
  assert.ok(finds('example.com', 'example.com'));
  assert.ok(finds('10.0', '10.0.0.1'));
  assert.ok(finds('main add', 'On main: Add a modal draft'));
  // Any other character is searched as it is.
  assert.ok(!finds('deploy web1', 'deploy@web1.example.com'));
  assert.ok(finds('deploy@web1', 'deploy@web1.example.com'));
});

test('case and accents are ignored, on both sides', () => {
  assert.ok(finds('equipe', 'Équipe'));
  assert.ok(finds('ÉQUIPE', 'equipe'));
  assert.ok(finds('README', 'readme.md'));
  assert.equal(fold('Ça déménage'), 'ca demenage');
});

test('the separators at both ends are left out', () => {
  assert.ok(finds('add a ', 'add-alpha'));
  assert.ok(finds('  add a', 'feature/add-a-modal'));
  assert.equal(needleOf('  add a  '), 'add a');
  // The rows do not jump while the separator before the next word is typed.
  assert.equal(needleOf('origin/'), 'origin');
  assert.equal(needleOf('-feature-'), 'feature');
});

test('nothing typed, or only separators, keeps every row', () => {
  assert.equal(needleOf(''), '');
  assert.equal(needleOf(' / - '), '');
  assert.ok(finds('', 'anything'));
  assert.ok(finds('  ', 'anything'));
});

test('a host is found by its address as it is shown', () => {
  const host = { alias: 'web-prod', user: 'deploy', hostname: 'web1.example.com', port: 2222, group: 'Production', tags: ['eu'] };
  for (const typed of ['web prod', 'deploy@web1', 'web1.example.com', 'deploy', '2222', 'production', 'EU']) {
    assert.ok(matches(needleOf(typed), ...hostTexts(host, 'root')), typed);
  }
  assert.ok(!matches(needleOf('22'), ...hostTexts({ ...host, port: 22, hostname: 'web.example.com' }, 'root')), 'port 22 is not shown');
  // A host with no user is shown, and found, with the default user.
  assert.ok(matches(needleOf('root@web1'), ...hostTexts({ ...host, user: '' }, 'root')));
  assert.ok(!matches(needleOf('deploy'), ...hostTexts({ ...host, user: '' }, 'root')));
});

test('the palette starts a word after the same separators', () => {
  for (const char of [' ', '-', '_', '/', '.', ':', '+']) assert.ok(isSeparator(char), char);
  for (const char of ['a', '@', '#', '']) assert.ok(!isSeparator(char), char);
});

test('one text of a row is enough, and the search does not run across two of them', () => {
  assert.ok(finds('prod', 'web-1', 'web1.example.com', 'deploy', 'Production'));
  assert.ok(!finds('staging', 'web-1', 'web1.example.com', 'deploy', 'Production'));
  assert.ok(!finds('fetch sync', 'Fetch', 'Sync', 'Ctrl + Shift + F'));
  assert.ok(!finds('x'));
});
