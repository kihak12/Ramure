// Tests of how the command palette finds and orders its commands (src/primary/app/rank.ts). Run by
// `npm test`: Node reads the TypeScript file as it is.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { initials, rank, score } from '../src/primary/app/rank.ts';

const titles = (commands) => commands.map((c) => c.title);

// The groups in the order the palette lists them when nothing is typed.
const COMMANDS = [
  { group: 'Actions', title: 'Fetch' },
  { group: 'Actions', title: 'Stash changes', keywords: 'save shelve main work' },
  { group: 'Terminal', title: 'New terminal in this repository' },
  { group: 'Branches', title: 'Switch to maintenance' },
  { group: 'Branches', title: 'Switch to main' },
  { group: 'Branches', title: 'Switch to feature/main-menu' },
];

test('an exact branch name comes first, above a weaker match of an earlier group', () => {
  // "Stash changes" has "main" among its other words, and its group comes first: the branch
  // whose name is the word whole wins all the same, and Enter runs it.
  assert.deepEqual(titles(rank(COMMANDS, 'main')), [
    'Switch to main',
    'Switch to feature/main-menu',
    'Switch to maintenance',
    'Stash changes',
  ]);
});

test('letters scattered inside a word do not match', () => {
  assert.equal(initials('new terminal in this repository', 'main'), false);
  assert.equal(score({ title: 'New terminal in this repository' }, ['main']), 0);
});

test('letters at the starts of words, or following one another, match', () => {
  assert.equal(initials('new terminal in this repository', 'nt'), true);
  assert.equal(initials('switch to main', 'swm'), true);
  assert.equal(initials('switch to main', 'stoma'), true);
  assert.equal(initials('new terminal', 'nwt'), false);
  assert.equal(initials('new terminal in this repository', 'ntir'), true);
  assert.deepEqual(titles(rank(COMMANDS, 'ntir')), ['New terminal in this repository']);
});

test('from the best match to the weakest', () => {
  const points = (title, keywords) => score({ title, keywords }, ['tag']);
  // The start of the title, the start of a word, letters at the starts of words, the inside of a
  // word, the start of one of the other words.
  assert.ok(points('Tag here') > points('Go to tag v1'));
  assert.ok(points('Go to tag v1') > points('Take a guess'));
  assert.ok(points('Take a guess') > points('Go to stage'));
  assert.ok(points('Go to stage') > points('Other', 'tag'));
});

test('letters at the starts of words beat two letters inside a word', () => {
  // "nt" is inside "current": "New tab" matches better, and its group comes first.
  const commands = [
    { group: 'Branches', title: 'feature/graph (current branch)' },
    { group: 'Actions', title: 'New tab' },
  ];
  assert.deepEqual(titles(rank(commands, 'nt')), ['New tab', 'feature/graph (current branch)']);
});

test('the other words and the hint match at the start of a word', () => {
  // "nt" is inside "current", in a hint: it does not find that command.
  const commands = [
    { group: 'Branches', title: 'feature/graph', hint: 'current branch' },
    { group: 'Actions', title: 'New tab' },
  ];
  assert.deepEqual(titles(rank(commands, 'nt')), ['New tab']);
  assert.deepEqual(titles(rank(commands, 'curr')), ['feature/graph']);
  assert.ok(score({ title: 'Stash changes', keywords: 'save shelve' }, ['shel']) > 0);
});

test('every word must be found, in any order', () => {
  assert.deepEqual(titles(rank(COMMANDS, 'main switch')), ['Switch to main', 'Switch to feature/main-menu', 'Switch to maintenance']);
  assert.deepEqual(rank(COMMANDS, 'main nothing'), []);
});

test('case and accents are aside', () => {
  assert.ok(score({ title: 'Créer une branche' }, ['creer']) > 0);
  assert.deepEqual(titles(rank(COMMANDS, 'MAIN')).slice(0, 1), ['Switch to main']);
});

test('nothing typed keeps the groups and the commands in their order', () => {
  assert.deepEqual(titles(rank(COMMANDS, '')), titles(COMMANDS));
  assert.deepEqual(titles(rank(COMMANDS, '   ')), titles(COMMANDS));
});

test('for an equal match, the shortest title, then the group order', () => {
  const commands = [
    { group: 'Sync', title: 'Pull with rebase' },
    { group: 'Actions', title: 'Pull now' },
    { group: 'Actions', title: 'Pull' },
  ];
  // All three start with "pull", the word whole: the shortest title, the most precise, puts its
  // group first, although "Sync" comes before "Actions".
  assert.deepEqual(titles(rank(commands, 'pull')), ['Pull', 'Pull now', 'Pull with rebase']);
  // Two groups whose best rows match as well, with titles as long, keep their order.
  const even = [
    { group: 'Sync', title: 'Push' },
    { group: 'Actions', title: 'Push' },
  ];
  assert.deepEqual(rank(even, 'push').map((c) => c.group), ['Sync', 'Actions']);
});

test('the groups never mix', () => {
  const groups = rank(COMMANDS, 'a').map((c) => c.group);
  const seen = groups.filter((g, i) => i === 0 || groups[i - 1] !== g);
  assert.equal(new Set(seen).size, seen.length);
});

test('the first row that can be run is the best match among those that can be', () => {
  // "Reword message" cannot be run: it stays in its group, with its reason, after the group of the
  // best match that can be run.
  const commands = [
    { group: 'Actions', title: 'Reword message', disabled: true },
    { group: 'Actions', title: 'Undo' },
    { group: 'Branches', title: 'Switch to git/reword' },
  ];
  assert.deepEqual(titles(rank(commands, 'rew')), ['Switch to git/reword', 'Reword message']);
  // In its group, a row that cannot be run keeps its place among the matches.
  const push = [
    { group: 'Actions', title: 'Force push…', disabled: true },
    { group: 'Actions', title: 'Publish branch', keywords: 'push' },
    { group: 'Branches', title: 'Switch to feature/x' },
  ];
  assert.deepEqual(titles(rank(push, 'push')), ['Force push…', 'Publish branch']);
  // A group with no row that can be run comes after the others, even with a better match.
  const none = [
    { group: 'Actions', title: 'Stash changes', disabled: true },
    { group: 'Branches', title: 'Switch to stash-fix' },
  ];
  assert.deepEqual(titles(rank(none, 'stash')), ['Switch to stash-fix', 'Stash changes']);
});

test('nothing typed keeps rows that cannot be run in their place', () => {
  const commands = [
    { group: 'Actions', title: 'Pull', disabled: true },
    { group: 'Actions', title: 'Fetch' },
    { group: 'Sync', title: 'Push', disabled: true },
  ];
  assert.deepEqual(titles(rank(commands, '')), ['Pull', 'Fetch', 'Push']);
});

test('the separators of a name cut what is typed into words', () => {
  const commands = [
    { group: 'Branches', title: 'Switch to add-a-modal' },
    { group: 'Branches', title: 'Switch to main' },
  ];
  assert.deepEqual(titles(rank(commands, 'add_a')), ['Switch to add-a-modal']);
  assert.deepEqual(titles(rank(commands, 'add/modal')), ['Switch to add-a-modal']);
  // A separator alone is nothing typed: every row stays, in its order.
  assert.deepEqual(titles(rank(commands, ' - ')), titles(commands));
});

test('a mark that is not a letter starts and ends a word', () => {
  // "(current branch)": "curr" starts a word; "Force push…": "push" is the word whole.
  assert.ok(score({ title: 'feature/x (current branch)' }, ['curr']) > score({ title: 'feature/x (recurrent)' }, ['curr']));
  assert.ok(score({ title: 'Force push…' }, ['push']) > score({ title: 'Force pushed' }, ['push']));
  // The end of a word is not the word whole: "ain" in "main" is inside a word, below letters that
  // start words.
  assert.ok(score({ title: 'Switch to main' }, ['ain']) < score({ title: 'Add info now' }, ['ain']));
});

