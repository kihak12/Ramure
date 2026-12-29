// Tests of the icon chosen in the settings (src/primary/settings/appIcon.ts, guidelines 13.7): how
// an image goes in its square. Run by `npm test`: Node reads the TypeScript files as they are.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { EXTENSIONS, fileName, fit, SIZES } from '../src/primary/settings/appIcon.ts';

test('a square image fills the square', () => {
  assert.deepEqual(fit(300, 300, 64), { x: 0, y: 0, w: 64, h: 64 });
});

test('a wide image keeps its proportions, centered from top to bottom', () => {
  assert.deepEqual(fit(400, 200, 64), { x: 0, y: 16, w: 64, h: 32 });
});

test('a tall image keeps its proportions, centered from left to right', () => {
  assert.deepEqual(fit(100, 400, 512), { x: 192, y: 0, w: 128, h: 512 });
});

test('a small image grows to the square, never cropped', () => {
  const at = fit(16, 8, 256);
  assert.equal(at.w, 256);
  assert.equal(at.h, 128);
  assert.ok(at.x >= 0 && at.y >= 0 && at.x + at.w <= 256 && at.y + at.h <= 256);
});

test('an image with no size of its own, an SVG without one, fills the square', () => {
  assert.deepEqual(fit(0, 0, 32), { x: 0, y: 0, w: 32, h: 32 });
  assert.deepEqual(fit(Number.NaN, 10, 32), { x: 0, y: 0, w: 32, h: 32 });
});

test('the name of the file, from a Windows or a Linux path', () => {
  assert.equal(fileName('/home/camille/Pictures/deer.png'), 'deer.png');
  assert.equal(fileName('C:\\Users\\camille\\Pictures\\deer.svg'), 'deer.svg');
  assert.equal(fileName('deer.webp'), 'deer.webp');
});

test('the sizes are those of the core, from the largest, and the picker offers the common formats', () => {
  assert.deepEqual([...SIZES], [512, 256, 128, 64, 48, 32, 16]);
  for (const format of ['png', 'jpg', 'jpeg', 'svg', 'webp']) assert.ok(EXTENSIONS.includes(format), format);
});
