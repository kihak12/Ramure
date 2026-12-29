// Tests of the text comparator (src/domain/compare/model/diff.ts and format.ts, guidelines 9.29).
// Run by `npm test`: Node reads the TypeScript files as they are.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { changedWords, compare } from '../src/domain/compare/model/diff.ts';
import { formatJson, looksLikeJson } from '../src/domain/compare/model/format.ts';
import { work } from '../src/domain/compare/model/work.ts';

const lines = (text) => text.split('\n');
/** The rows of the differences, as "left | right", a blank as "·". */
const shape = (c, a, b) => c.differences.map((d) => d.rows.map((r) => `${r.a === null ? '·' : a[r.a]} | ${r.b === null ? '·' : b[r.b]}`));

test('identical texts have no difference', () => {
  const c = compare(lines('a\nb'), lines('a\nb'));
  assert.equal(c.differences.length, 0);
  assert.deepEqual([c.removed, c.added, c.left, c.right], [0, 0, [], []]);
});

test('a line typed over faces the line it was, and an inserted line faces a blank', () => {
  const a = lines('host = localhost\nport = 8080\nretries = 3');
  const b = lines('host = localhost\nport = 9090\ntimeout = 30\nretries = 3');
  const c = compare(a, b);
  assert.deepEqual(shape(c, a, b), [['port = 8080 | port = 9090', '· | timeout = 30']]);
  assert.deepEqual([c.removed, c.added], [1, 2]);
  // One blank on the left, before "retries = 3", so that it stays level with its twin.
  assert.deepEqual(c.left, [{ line: 2, rows: 1 }]);
  assert.deepEqual(c.right, []);
});

test('the lines alike face one another, not those in the same place', () => {
  const a = lines('start\n  "pool": 10,\nend');
  const b = lines('start\n  "debug": true,\n  "pool": 25,\nend');
  const c = compare(a, b);
  assert.deepEqual(shape(c, a, b), [['· |   "debug": true,', '  "pool": 10, |   "pool": 25,']]);
  assert.deepEqual(c.left, [{ line: 1, rows: 1 }]);
});

test('lines only on one side, at the end, face blanks at the end of the other', () => {
  const a = lines('one\ntwo\nthree');
  const b = lines('one');
  const c = compare(a, b);
  assert.deepEqual(shape(c, a, b), [['two | ·', 'three | ·']]);
  assert.deepEqual(c.right, [{ line: 1, rows: 2 }]);
  assert.deepEqual(compare(b, a).left, [{ line: 1, rows: 2 }]);
});

test('the words that changed in a line are found, the rest left alone', () => {
  const { a, b } = changedWords('  "pool": 10,', '  "pool": 25,');
  assert.deepEqual(a, [{ from: 10, to: 12 }]);
  assert.deepEqual(b, [{ from: 10, to: 12 }]);
  const words = changedWords('SELECT id FROM users', 'SELECT id, name FROM users');
  assert.deepEqual(words.a, []);
  assert.equal('SELECT id, name FROM users'.slice(words.b[0].from, words.b.at(-1).to), ', name');
});

test('a very long line is tinted whole, its words not compared', () => {
  const long = 'x'.repeat(2001);
  assert.deepEqual(changedWords(long, long + 'y'), { a: [], b: [] });
});

test('a JSON text is indented, its values kept as written', () => {
  const text = '{"name":"shop","version":1.0,"big":9007199254740993,"tags":["a","b"],"empty":{},"none":[],"esc":"a\\"b\\u00e9","name":"twice"}';
  const done = formatJson(text);
  assert.equal(done.ok, true);
  assert.equal(
    done.text,
    [
      '{',
      '  "name": "shop",',
      '  "version": 1.0,',
      '  "big": 9007199254740993,',
      '  "tags": [',
      '    "a",',
      '    "b"',
      '  ],',
      '  "empty": {},',
      '  "none": [],',
      '  "esc": "a\\"b\\u00e9",',
      '  "name": "twice"',
      '}',
    ].join('\n'),
  );
  // Formatted again, it does not change; a text that ended with a line break keeps one.
  assert.equal(formatJson(done.text).text, done.text);
  assert.equal(formatJson('[1, 2]\n').text, '[\n  1,\n  2\n]\n');
});

test('a text that is not valid JSON says where, and nothing is formatted', () => {
  const bad = formatJson('{\n  "a": 1,\n  "b": 2,\n}');
  assert.equal(bad.ok, false);
  assert.equal(bad.message, 'unexpected “}” at line 4, column 1');
  assert.equal(bad.offset, 22);
  assert.equal(formatJson('{"a": [1, 2').message, 'unexpected end of text at line 1, column 12');
  assert.equal(formatJson('{"a": tru}').message, 'unexpected “t” at line 1, column 7');
  assert.equal(formatJson('{"a": "x\ny"}').message, 'unexpected line break in a string at line 1, column 9');
  assert.equal(formatJson('[1] [2]').message, 'unexpected “[” at line 1, column 5');
});

test('only an object or an array is offered to the formatter', () => {
  assert.equal(looksLikeJson('  \n {"a":1}'), true);
  assert.equal(looksLikeJson('[1]'), true);
  assert.equal(looksLikeJson('SELECT 1'), false);
  assert.equal(looksLikeJson(''), false);
});

test('ignoring whitespace, its ends and its runs do not count, a space where there was none does', () => {
  const a = lines('host = localhost\n  port = 8080\nname = a b');
  const b = lines('host = localhost   \n\tport  =  8080\nname = ab');
  assert.equal(compare(a, b).differences.length, 1);
  const c = compare(a, b, { whitespace: true, case: false });
  assert.deepEqual(shape(c, a, b), [['name = a b | name = ab']]);
});

test('ignoring case, a keyword in capitals is the same', () => {
  const a = lines('SELECT id FROM users\nWHERE id = 1');
  const b = lines('select id from users\nwhere id = 2');
  const c = compare(a, b, { whitespace: false, case: true });
  assert.deepEqual(shape(c, a, b), [['WHERE id = 1 | where id = 2']]);
  // Its words: only the number, not the keyword in another case.
  const { a: wa, b: wb } = changedWords(a[1], b[1], { whitespace: false, case: true });
  assert.deepEqual([wa.map((s) => a[1].slice(s.from, s.to)), wb.map((s) => b[1].slice(s.from, s.to))], [['1'], ['2']]);
});

test('ignoring whitespace, the spaces of a changed line are not marked', () => {
  const { a, b } = changedWords('  pool = 10  ', 'pool  =  25', { whitespace: true, case: false });
  assert.deepEqual(a.map((s) => '  pool = 10  '.slice(s.from, s.to)), ['10']);
  assert.deepEqual(b.map((s) => 'pool  =  25'.slice(s.from, s.to)), ['25']);
  // Counted, they are.
  assert.ok(changedWords('  pool = 10', 'pool = 10').a.length > 0);
});

test('thousands of changes in a long text stay apart, cut at the lines found once on each side', () => {
  const a = Array.from({ length: 30_000 }, (_, i) => `line ${i}`);
  const b = a.map((line, i) => (i % 10 === 5 ? `${line} changed` : line));
  const c = compare(a, b);
  // 3,000 changes: past the 2,000 edits of the line diff, which would make them one block.
  assert.equal(c.differences.length, 3_000);
  assert.ok(c.differences.every((d) => d.toA - d.fromA === 1 && d.toB - d.fromB === 1));
  assert.deepEqual([c.removed, c.added], [3_000, 3_000]);
});

test('lines that repeat are no anchors, and an insertion still faces its blank', () => {
  const a = lines('}\n}\nx = 1\n}\n}');
  const b = lines('}\n}\nnew\nx = 1\n}\n}');
  const c = compare(a, b);
  assert.deepEqual(shape(c, a, b), [['· | new']]);
  assert.deepEqual(c.left, [{ line: 2, rows: 1 }]);
});

test('the answer of a comparison says who faces whom, and what alone differs', () => {
  const left = lines('host = a\nport = 1\nsame');
  const right = lines('host  =  a\nport = 2\nsame');
  const answer = work({ id: 7, left, right, options: { whitespace: false, case: false }, size: 40 });
  assert.equal(answer.id, 7);
  // Line 0 differs by its spaces, line 1 by its value; line 2 is the same.
  assert.deepEqual([...answer.partners.left], [0, 1, -2]);
  assert.equal(answer.onlyDiffers, null);
  const spaces = work({ id: 8, left, right: lines('host  =  a\nport = 1\nsame'), options: { whitespace: false, case: false }, size: 40 });
  assert.equal(spaces.onlyDiffers, 'whitespace');
  // Ignored, the same: not "exact", the characters differ.
  const ignored = work({ id: 9, left, right: lines('host  =  a\nport = 1\nsame'), options: { whitespace: true, case: false }, size: 40 });
  assert.deepEqual([ignored.comparison.differences.length, ignored.exact], [0, false]);
});
