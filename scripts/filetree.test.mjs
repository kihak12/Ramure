// Tests of the changed files as a tree (src/domain/git/model/fileTree.ts, guidelines 9.6). Run by
// `npm test`: Node reads the TypeScript file as it is.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { above, drawnPlaces, listRows, rowKey, treeRows } from '../src/domain/git/model/fileTree.ts';

const files = (...paths) => paths.map((path) => ({ path }));
const shape = (rows) => rows.map((r) => `${'  '.repeat(r.depth)}${r.kind === 'folder' ? `${r.open ? 'v' : '>'} ${r.name}/ (${r.files.length})` : r.name}`);

test('folders first, then files, each from A to Z with case ignored', () => {
  const { rows } = treeRows(files('b.txt', 'README.md', 'docs/guide.md', 'App.css', 'Src/x.ts'), new Set());
  assert.deepEqual(shape(rows), ['v docs/ (1)', '  guide.md', 'v Src/ (1)', '  x.ts', 'App.css', 'b.txt', 'README.md']);
});

test('a folder that holds one folder and no file is one row with it', () => {
  const { rows, folders } = treeRows(files('src/lib/git/a.ts', 'src/lib/git/b.ts', 'src/lib/ui/c.ts', 'src-tauri/src/git/mod.rs'), new Set());
  assert.deepEqual(shape(rows), ['v src/lib/ (3)', '  v git/ (2)', '    a.ts', '    b.ts', '  v ui/ (1)', '    c.ts', 'v src-tauri/src/git/ (1)', '  mod.rs']);
  assert.deepEqual([...folders].sort(), ['src-tauri/src/git', 'src/lib', 'src/lib/git', 'src/lib/ui']);
  // The path of a merged row is its deepest folder: what a fold keeps, and what an action takes.
  assert.equal(rows[0].path, 'src/lib');
  assert.equal(rows[6].path, 'src-tauri/src/git');
});

test('a folder with a file of its own is not merged with the folder it holds', () => {
  const { rows } = treeRows(files('src/main.ts', 'src/lib/a.ts'), new Set());
  assert.deepEqual(shape(rows), ['v src/ (2)', '  v lib/ (1)', '    a.ts', '  main.ts']);
});

test('a folded folder hides its rows, and is still counted among the folders', () => {
  const list = files('src/lib/git/a.ts', 'src/lib/ui/c.ts', 'README.md');
  const { rows, folders } = treeRows(list, new Set(['src/lib/git']));
  assert.deepEqual(shape(rows), ['v src/lib/ (2)', '  > git/ (1)', '  v ui/ (1)', '    c.ts', 'README.md']);
  const outer = treeRows(list, new Set(['src/lib']));
  assert.deepEqual(shape(outer.rows), ['> src/lib/ (2)', 'README.md']);
  // Folded inside a folded folder: hidden, still a folder that a fold may keep.
  assert.ok(folders.has('src/lib/git'));
  assert.ok(outer.folders.has('src/lib/ui'));
});

test('a folder row holds every file under it, at any depth', () => {
  const { rows } = treeRows(files('a/b/c.ts', 'a/d.ts', 'a/b/e/f.ts'), new Set());
  assert.deepEqual(rows[0].files.map((f) => f.path).sort(), ['a/b/c.ts', 'a/b/e/f.ts', 'a/d.ts']);
});

test('as a list, the rows keep the order of git and the whole path', () => {
  const rows = listRows(files('z.ts', 'a/b.ts'));
  assert.deepEqual(rows.map((r) => [r.kind, r.name, r.depth]), [['file', 'z.ts', 0], ['file', 'a/b.ts', 0]]);
});

test('a folder and a file never share a key', () => {
  const { rows } = treeRows(files('docs/a.md'), new Set());
  assert.deepEqual(rows.map(rowKey), ['d:docs', 'f:docs/a.md']);
});

test('the folders above a file, which a diff unfolds', () => {
  assert.deepEqual(above('src/lib/git/a.ts', ['src/lib', 'src/lib/git', 'src/lib/ui', 'src/li']).sort(), ['src/lib', 'src/lib/git']);
});

test('a long list draws the rows in view, and the current row and the open one wherever they are', () => {
  // In view, rows 100 to 159 of 50,000; the current row far below, the open one above.
  const drawn = drawnPlaces(100, 160, 50_000, [42_000, 7]);
  assert.equal(drawn.length, 62);
  assert.deepEqual(drawn.slice(0, 3), [7, 100, 101]);
  assert.deepEqual(drawn.slice(-2), [159, 42_000]);
  // A kept row in view is drawn once; -1 is none.
  assert.deepEqual(drawnPlaces(0, 3, 10, [1, -1]), [0, 1, 2]);
});

test('the rows drawn never pass the ends of the list', () => {
  assert.deepEqual(drawnPlaces(-20, 40, 3, []), [0, 1, 2]);
  assert.deepEqual(drawnPlaces(0, 40, 0, [0]), []);
  // A view below the last row, the list having shrunk: the kept rows only.
  assert.deepEqual(drawnPlaces(80, 120, 50, [49, 60]), [49]);
});

test('a tree of 50,000 files is built in well under a second', () => {
  const many = [];
  for (let i = 0; i < 50_000; i++) many.push({ path: `pkg${i % 20}/mod${Math.floor(i / 20) % 30}/part${Math.floor(i / 600) % 10}/file${i}.txt` });
  const start = performance.now();
  const { rows } = treeRows(many, new Set());
  const took = performance.now() - start;
  assert.equal(rows.filter((r) => r.kind === 'file').length, 50_000);
  // 140 ms here; a collator built at each comparison took a second (#353).
  assert.ok(took < 600, `${Math.round(took)} ms`);
});

test('case and accents are ignored, then the characters decide', () => {
  const { rows } = treeRows(files('f.txt', 'é.txt', 'e.txt', 'E.txt'), new Set());
  assert.deepEqual(shape(rows), ['E.txt', 'e.txt', 'é.txt', 'f.txt']);
});
