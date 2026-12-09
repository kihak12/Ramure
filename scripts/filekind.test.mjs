// Tests of the icon of a file told by its name (src/lib/ui/fileKind.ts). Run by `npm test`.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readdirSync, readFileSync } from 'node:fs';
import { fileIcon, known } from '../src/lib/ui/fileKind.ts';

const folder = (style) => new URL(`../src/lib/ui/file-icons/${style}/`, import.meta.url);
const icons = (style) => readdirSync(folder(style)).filter((n) => n.endsWith('.svg')).map((n) => n.slice(0, -4)).sort();

test('an extension with an icon of its own takes it, whatever its case', () => {
  assert.equal(fileIcon('report.pdf'), 'pdf');
  assert.equal(fileIcon('Photo.JPG'), 'jpg');
  assert.equal(fileIcon('index.htm'), 'html');
  assert.equal(fileIcon('scan.tif'), 'tiff');
  assert.equal(fileIcon('main.mjs'), 'js');
  assert.equal(fileIcon('dump.sql'), 'sql');
});

test('another extension takes the icon of its family, with no word on it', () => {
  assert.equal(fileIcon('main.rs'), 'code');
  assert.equal(fileIcon('module.d.ts'), 'code');
  assert.equal(fileIcon('notes.md'), 'document');
  assert.equal(fileIcon('shot.heic'), 'image');
  assert.equal(fileIcon('clip.mov'), 'video');
  assert.equal(fileIcon('song.flac'), 'audio');
  assert.equal(fileIcon('sheet.ods'), 'spreadsheets');
});

test('the last extension tells the kind; one of no kind known takes the empty sheet', () => {
  assert.equal(fileIcon('backup.tar.zip'), 'zip');
  assert.equal(fileIcon('backup.tar.gz'), 'zip');
  assert.equal(fileIcon('backup.7z'), 'zip');
  assert.equal(fileIcon('data.unknown'), 'empty');
});

test('a name with no extension is known by its whole name, or takes the empty sheet', () => {
  assert.equal(fileIcon('Makefile'), 'code');
  assert.equal(fileIcon('README'), 'document');
  assert.equal(fileIcon('notes'), 'empty');
});

test('a dotfile is known by its name', () => {
  assert.equal(fileIcon('.gitignore'), 'code');
  assert.equal(fileIcon('.bashrc'), 'code');
  assert.equal(fileIcon('.env'), 'code');
  assert.equal(fileIcon('.env.production'), 'code');
  assert.equal(fileIcon('.DS_Store'), 'empty');
});

test('a path is read by its last name, with either separator', () => {
  assert.equal(fileIcon('src/lib/ui/Icon.svelte'), 'code');
  assert.equal(fileIcon('C:\\Users\\me\\Music\\a.mp3'), 'mp3');
  assert.equal(fileIcon('docs.d/README'), 'document');
});

test('no extension and no name is given two icons, and each is written in lower case', () => {
  const seen = new Map();
  for (const [word, icon] of known()) {
    assert.ok(!seen.has(word), `${word}: ${seen.get(word)} and ${icon}`);
    assert.equal(word, word.toLowerCase());
    seen.set(word, icon);
  }
});

test('every icon given exists in both styles, and the two styles hold the same icons', () => {
  assert.deepEqual(icons('outline'), icons('solid'));
  const drawn = new Set(icons('solid'));
  for (const [word, icon] of [...known(), ['', 'empty']]) assert.ok(drawn.has(icon), `${word}: no icon ${icon}.svg`);
});

test('an icon holds a drawing only, its sheet in the color of its root, which the theme can replace', () => {
  for (const style of ['outline', 'solid']) {
    for (const icon of icons(style)) {
      const svg = readFileSync(new URL(`${icon}.svg`, folder(style)), 'utf8');
      // Written into the page: no script, no link, and no id that two icons of a list would share.
      assert.doesNotMatch(svg, /<script|<foreignObject|href|\son\w+=|\sid=/i, `${style}/${icon}.svg`);
      assert.match(svg, /^<svg [^>]*\scolor="#[0-9A-Fa-f]{6}"/, `${style}/${icon}.svg: no color on its root`);
      assert.match(svg, /currentColor/, `${style}/${icon}.svg: no sheet in currentColor`);
    }
  }
});
