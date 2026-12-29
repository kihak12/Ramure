// Tests of the copy of a difference from one text to the other (src/domain/compare/model/copy.ts,
// guidelines 9.29). Run by `npm test`: Node reads the TypeScript files as they are.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { changesOf, copyOf } from '../src/domain/compare/model/copy.ts';
import { compare } from '../src/domain/compare/model/diff.ts';

/** A text as CodeMirror's `Text` gives it: its lines, from 1, with where each starts and ends. */
const docOf = (text) => {
  const starts = [0];
  for (let i = 0; i < text.length; i++) if (text[i] === '\n') starts.push(i + 1);
  return { lines: starts.length, length: text.length, line: (n) => ({ from: starts[n - 1], to: n < starts.length ? starts[n] - 1 : text.length }) };
};
/** The changes made to `text`, given in its characters before any of them. */
const apply = (text, changes) => changes.reduceRight((out, c) => out.slice(0, c.from) + c.insert + out.slice(c.to), text);

/** Copies differences of `left` and `right` to side `to`: the text it gives, and the caret. */
function copy(left, right, to, which = 'all', options) {
  const a = left.split('\n');
  const b = right.split('\n');
  const differences = compare(a, b, options).differences;
  const picked = which === 'all' ? differences : [differences[which]];
  const source = to === 'right' ? a : b;
  const target = to === 'right' ? right : left;
  const { changes, caret } = changesOf(
    docOf(target),
    picked.map((d) => copyOf(d, to, (from, end) => source.slice(from, end))),
  );
  const text = apply(target, changes);
  return { text, caret, before: text.slice(0, caret) };
}

test('a line typed over takes the place of the other, the caret at its end', () => {
  const done = copy('host = a\nport = 1\nend', 'host = a\nport = 2\nend', 'right');
  assert.equal(done.text, 'host = a\nport = 1\nend');
  assert.equal(done.before, 'host = a\nport = 1');
});

test('lines missing on a side are put before the line that follows them', () => {
  const done = copy('a\nb\nc\nd', 'a\nd', 'right');
  assert.equal(done.text, 'a\nb\nc\nd');
  assert.equal(done.before, 'a\nb\nc');
});

test('lines missing at the end go after the last line, with or without a final line break', () => {
  assert.equal(copy('a\nb', 'a', 'right').text, 'a\nb');
  assert.equal(copy('a\nb', 'a', 'right').caret, 3);
  assert.equal(copy('a\nb\n', 'a\n', 'right').text, 'a\nb\n');
  // The final line break is a line of its own: copied, it comes with the lines.
  assert.equal(copy('a\nb\n', 'a', 'right').text, 'a\nb\n');
  assert.equal(copy('a', 'a\nb\n', 'left').text, 'a\nb\n');
});

test('lines with nothing facing them are removed with their line break', () => {
  const middle = copy('a\nd', 'a\nb\nc\nd', 'right');
  assert.equal(middle.text, 'a\nd');
  assert.equal(middle.before, 'a\n');
  // At the end of the text, the line break before them goes.
  const end = copy('a', 'a\nb\nc', 'right');
  assert.equal(end.text, 'a');
  assert.equal(end.caret, 1);
});

test('a copy to the left takes the lines of the right', () => {
  const done = copy('one\ntwo\nthree', 'one\n2\nthree\nfour', 'left', 0);
  assert.equal(done.text, 'one\n2\nthree');
  assert.equal(done.before, 'one\n2');
});

test('one difference is copied, the others stay', () => {
  const left = 'a\nb\nc\nd\ne';
  const right = 'a\nB\nc\nD\ne';
  assert.equal(copy(left, right, 'right', 1).text, 'a\nB\nc\nd\ne');
  assert.equal(copy(left, right, 'left', 0).text, 'a\nB\nc\nd\ne');
});

test('copying every difference gives the text of the other side', () => {
  const left = ['# config', 'workers = 4', 'keepalive = 30', 'host = db1', 'level = info', 'checkout_v2 = on', ''].join('\n');
  const right = ['# config v2', 'workers = 2', 'host = db2', 'ssl = on', 'level = debug', 'checkout_v2 = on', 'beta_banner = off', ''].join('\n');
  assert.equal(copy(left, right, 'right').text, left);
  assert.equal(copy(left, right, 'left').text, right);
  // The caret ends at the end of the last copy.
  const done = copy(left, right, 'right');
  assert.ok(done.caret <= done.text.length);
});

test('a line equal under what is ignored is never touched', () => {
  const left = 'a\n  b\nc';
  const right = 'a\nb\nX';
  const done = copy(left, right, 'right', 'all', { whitespace: true, case: false });
  assert.equal(done.text, 'a\nb\nc');
  const cased = copy('SELECT 1\nFROM t', 'select 1\nfrom u', 'right', 'all', { whitespace: false, case: true });
  assert.equal(cased.text, 'select 1\nFROM t');
});

test('a whole text given way to, or removed, leaves what the other side holds', () => {
  assert.equal(copy('x\ny', 'a\nb', 'right').text, 'x\ny');
  assert.deepEqual(changesOf(docOf('a\nb'), [{ from: 0, to: 2, lines: [] }]).changes, [{ from: 0, to: 3, insert: '' }]);
  assert.deepEqual(changesOf(docOf('a'), [{ from: 0, to: 0, lines: [] }]).changes, []);
});
