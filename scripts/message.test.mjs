// Tests of how the description of a commit is laid out in the detail panel
// (src/domain/git/model/message.ts). Run by `npm test`: Node reads the TypeScript file as it is.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readMessage } from '../src/domain/git/model/message.ts';

test('the lines of a paragraph cut at 72 columns are joined', () => {
  const view = readMessage('Fixing a typo took a detour: the amend\ncheckbox of the changes, or the\ninteractive rebase.\n\nSecond paragraph.');
  assert.deepEqual(view.paragraphs, [
    { text: 'Fixing a typo took a detour: the amend checkbox of the changes, or the interactive rebase.', pre: false },
    { text: 'Second paragraph.', pre: false },
  ]);
  assert.deepEqual(view.trailers, []);
});

test('a quote, a heading or an indented block is kept as written', () => {
  for (const block of ['> quoted\n> text', '\tindented\nby a tab', 'Code:\n    let x = 1;', '# Heading\ntext']) {
    assert.deepEqual(readMessage(block).paragraphs, [{ text: block, pre: true }], block);
  }
});

test('a list keeps one item per line, its sign as written', () => {
  for (const [block, signs] of [
    ['- one\n- two', ['-', '-']],
    ['* one\n* two', ['*', '*']],
    ['• one\n• two', ['•', '•']],
    ['1. one\n2. two', ['1.', '2.']],
    ['1) one\n2) two', ['1)', '2)']],
  ]) {
    assert.deepEqual(
      readMessage(block).paragraphs,
      [{ text: '', pre: false, items: [{ sign: signs[0], text: 'one', depth: 0 }, { sign: signs[1], text: 'two', depth: 0 }] }],
      block,
    );
  }
});

test('the indented lines under an item are joined to it', () => {
  const block = "- The test helper joined paths written with '/',\n  which Windows keeps: the expected paths differed.\n- The .desktop test wrote a Windows path";
  assert.deepEqual(readMessage(block).paragraphs[0].items, [
    { sign: '-', text: "The test helper joined paths written with '/', which Windows keeps: the expected paths differed.", depth: 0 },
    { sign: '-', text: 'The .desktop test wrote a Windows path', depth: 0 },
  ]);
});

test('an item indented under another one is one level deeper', () => {
  const items = readMessage('- one\n  - one a\n    goes on\n  - one b\n- two').paragraphs[0].items;
  assert.deepEqual(
    items.map((item) => [item.text, item.depth]),
    [
      ['one', 0],
      ['one a goes on', 1],
      ['one b', 1],
      ['two', 0],
    ],
  );
});

test('the lines before the first item lead the list', () => {
  const paragraph = readMessage('Changes in this\nrelease:\n- one\n- two').paragraphs[0];
  assert.equal(paragraph.text, 'Changes in this release:');
  assert.equal(paragraph.items.length, 2);
});

test('a list that is not clean is kept as written', () => {
  // A line that is not indented after an item, a quote in the list, an indented line before it.
  for (const block of ['- one\ntwo', '- one\n> quoted', 'Code:\n    x = 1\n- one']) {
    assert.deepEqual(readMessage(block).paragraphs, [{ text: block, pre: true }], block);
  }
});

test('a wrapped line that starts with an option, an issue or a sign is joined', () => {
  for (const block of ['It now passes\n--amend --only to git.', 'Fixes the bug of\n#182 and more.', 'The count goes\n-1 when it leaves.', 'A pointer, then\n*ptr is read.']) {
    assert.equal(readMessage(block).paragraphs[0].pre, false, block);
  }
});

test('a number at the start of a sentence does not make a list', () => {
  assert.equal(readMessage('1.5 times faster\nthan before.').paragraphs[0].pre, false);
});

test('the last paragraph of trailers is set apart', () => {
  const view = readMessage('Text.\n\nCloses #182.\n\nCo-Authored-By: A <a@b.c>\nClaude-Session: https://claude.ai/code/x');
  assert.deepEqual(
    view.paragraphs.map((p) => p.text),
    ['Text.', 'Closes #182.'],
  );
  assert.deepEqual(view.trailers, ['Co-Authored-By: A <a@b.c>', 'Claude-Session: https://claude.ai/code/x']);
});

test('a paragraph with one line that is not a trailer stays in the description', () => {
  const view = readMessage('Text.\n\nSigned-off-by: A <a@b.c>\nsee above');
  assert.deepEqual(view.trailers, []);
  assert.equal(view.paragraphs.length, 2);
});

test('a paragraph alone is a description, even when it reads "Area: what changes"', () => {
  // The body of a merge of GitHub: the title of the pull request.
  const title = 'Conflicts: pick the lines to keep, one by one, from both sides (#186)';
  assert.deepEqual(readMessage(title), { paragraphs: [{ text: title, pre: false }], trailers: [] });
  assert.deepEqual(readMessage('Refs: #200').trailers, []);
});

test('nothing', () => {
  assert.deepEqual(readMessage(''), { paragraphs: [], trailers: [] });
  assert.deepEqual(readMessage('\n\n  \n'), { paragraphs: [], trailers: [] });
});

test('Windows line ends and blank lines with spaces separate paragraphs', () => {
  assert.deepEqual(
    readMessage('One\r\ntwo\r\n  \r\nThree').paragraphs.map((p) => p.text),
    ['One two', 'Three'],
  );
});
