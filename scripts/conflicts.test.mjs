// Tests of the order of the lines kept from a conflict (src/domain/git/model/conflicts.ts). Run by
// `npm test`: Node reads the TypeScript file as it is.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { anotherConflict, choose, emptyPick, fileAfter, isDecided, keepSide, lineBreak, locate, parseConflicts, resolved, setAside, sideStatus, splitLines } from '../src/domain/git/model/conflicts.ts';

test('a file in conflict for another commit is told from the one shown', () => {
  const conflict = (path, versions) => ({ path, oldPath: null, kind: 'conflict', versions });
  const unstaged = [{ path: 'page.html', oldPath: null, kind: 'modified' }, conflict('stock.txt', '7 8 9'), conflict('price.txt', '1 2 4')];
  // Skipped, the next commit stops on the same file.
  assert.equal(anotherConflict({ unstaged }, 'price.txt', '1 2 3'), unstaged[2]);
  // The status read again for another reason: the choices made stay.
  assert.equal(anotherConflict({ unstaged }, 'price.txt', '1 2 4'), null);
  // Resolved from elsewhere, or modified only.
  assert.equal(anotherConflict({ unstaged }, 'gone.txt', '1 2 3'), null);
  assert.equal(anotherConflict({ unstaged }, 'page.html', '1 2 3'), null);
});

const settings = {
  ours: ['port = 8443', 'workers = 8'],
  theirs: ['port = 9090', 'workers = 16', 'timeout = 60'],
};
const lines = (block, pick) => resolved(block, pick).map((r) => r.line);

test('a side kept with its arrow gives all its lines', () => {
  const pick = keepSide(emptyPick(), 'theirs');
  assert.deepEqual(lines(settings, pick), settings.theirs);
  assert.deepEqual(resolved(settings, pick).map((r) => r.side), ['theirs', 'theirs', 'theirs']);
  assert.equal(sideStatus(pick, 'theirs'), 'kept');
  assert.equal(sideStatus(pick, 'ours'), 'open');
});

test('both sides kept come in the order of the arrows', () => {
  assert.deepEqual(lines(settings, keepSide(keepSide(emptyPick(), 'ours'), 'theirs')), [...settings.ours, ...settings.theirs]);
  assert.deepEqual(lines(settings, keepSide(keepSide(emptyPick(), 'theirs'), 'ours')), [...settings.theirs, ...settings.ours]);
  // A second arrow on a side already kept changes nothing.
  const once = keepSide(emptyPick(), 'ours');
  assert.equal(keepSide(once, 'ours'), once);
});

test('the cross lets a kept side go, or sets an open one aside', () => {
  const kept = keepSide(emptyPick(), 'ours');
  const gone = setAside(kept, 'ours');
  assert.deepEqual(lines(settings, gone), []);
  assert.equal(sideStatus(gone, 'ours'), 'aside');
  assert.equal(isDecided(gone), false, 'one side aside, the other open: still to decide');
  // The arrow takes a side back from aside.
  assert.equal(sideStatus(keepSide(gone, 'ours'), 'ours'), 'kept');
});

test('a conflict is decided once a side is kept, or both are set aside', () => {
  assert.equal(isDecided(emptyPick()), false);
  assert.equal(isDecided(keepSide(emptyPick(), 'theirs')), true);
  const neither = setAside(setAside(emptyPick(), 'ours'), 'theirs');
  assert.equal(isDecided(neither), true);
  assert.deepEqual(lines(settings, neither), []);
});

test('the buttons of the bar: side 1, the one on the left, first in "Keep both"', () => {
  assert.deepEqual(lines(settings, choose('both')), [...settings.ours, ...settings.theirs]);
  assert.deepEqual(lines(settings, choose('both', 'theirs')), [...settings.theirs, ...settings.ours], 'in a rebase, side 1 is theirs');
  assert.deepEqual(lines(settings, choose('both-reversed', 'theirs')), [...settings.ours, ...settings.theirs]);
  assert.deepEqual(lines(settings, choose('ours')), settings.ours);
  assert.equal(isDecided(choose('neither')), true);
  assert.deepEqual(lines(settings, choose('neither')), []);
});

test('the markers of git are read, with or without the common ancestor', () => {
  const text = ['a', '<<<<<<< HEAD', 'one', '||||||| base', 'zero', '=======', 'two', '>>>>>>> topic', 'b'];
  const [block] = parseConflicts(text);
  assert.deepEqual([block.ours, block.base, block.theirs, block.start, block.end], [['one'], ['zero'], ['two'], 1, 7]);
  const [plain] = parseConflicts(['<<<<<<< HEAD', 'one', '=======', '>>>>>>> topic']);
  assert.deepEqual([plain.ours, plain.base, plain.theirs], [['one'], null, []]);
});

test('a side in LF is found in a file in CRLF, as core.autocrlf leaves them', () => {
  // The file of the working tree, in CRLF; the side from the index, in LF (guidelines, 9.26).
  const merged = ['fn main() {', '<<<<<<< HEAD', '    run(8443);', '=======', '    run(9090);', '>>>>>>> 1a2b3c4 (Port)', '}', ''].join('\r\n');
  const ours = ['fn main() {', '    run(8443);', '}', ''].join('\n');
  assert.equal(lineBreak(merged), '\r\n');
  assert.equal(lineBreak(ours), '\n');
  assert.equal(lineBreak(null), '\n');
  const [block] = parseConflicts(splitLines(merged, lineBreak(merged)));
  const side = splitLines(ours, lineBreak(ours));
  assert.deepEqual(side, ['fn main() {', '    run(8443);', '}', '']);
  assert.equal(locate(side, block.ours, block.start), 1);
  // Cut at the break of the file instead, the side would be one line, and its conflict lost.
  assert.equal(locate(splitLines(ours, '\r\n'), block.ours, block.start), -1);
});

test('the editor of a conflict closes on its file, or on the one that took its place', () => {
  // Closed without saving: still in conflict.
  assert.equal(fileAfter(['a', 'b', 'c'], 'b', 1), 'b');
  // Saved: the next file, or the last one when it was the last.
  assert.equal(fileAfter(['b', 'c'], 'a', 0), 'b');
  assert.equal(fileAfter(['a', 'c'], 'b', 1), 'c');
  assert.equal(fileAfter(['a', 'b'], 'c', 2), 'b');
  // No conflict left: the file itself, wherever it went.
  assert.equal(fileAfter([], 'a', 0), 'a');
});
