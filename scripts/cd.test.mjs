// Tests of the first commands of a terminal opened in a folder of a host
// (src/domain/sessions/model/cd.ts). Run by `npm test`.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { cdCommand, firstCommands, quoted } from '../src/domain/sessions/model/cd.ts';

test('a folder is quoted, so that nothing in its name is expanded', () => {
  assert.equal(cdCommand('/var/www'), "cd -- '/var/www'");
  assert.equal(cdCommand('/srv/my site'), "cd -- '/srv/my site'");
  assert.equal(cdCommand('/tmp/$HOME;rm -rf x'), "cd -- '/tmp/$HOME;rm -rf x'");
  assert.equal(cdCommand("/home/o'brien"), "cd -- '/home/o'\\''brien'");
});

test('the home folder keeps its tilde for the shell', () => {
  assert.equal(cdCommand('~'), 'cd ~');
  assert.equal(cdCommand('~/logs'), "cd ~/'logs'");
});

test('the cd comes before the startup command of the host', () => {
  assert.equal(firstCommands('/var/www', 'tmux attach'), "cd -- '/var/www'\ntmux attach");
  assert.equal(firstCommands('/var/www', '  '), "cd -- '/var/www'");
  assert.equal(firstCommands('', 'tmux attach'), 'tmux attach');
  assert.equal(firstCommands('', ''), null);
});

test('a quoted word with no quote stays as it is between quotes', () => {
  assert.equal(quoted('abc'), "'abc'");
});
