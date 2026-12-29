// Tests of the dates and the times (src/primary/ui/dates.ts, guidelines, 9.18 and 12): they follow
// the format chosen, which the settings give to the shared components (src/primary/ui/look.ts). Run
// by `npm test`: Node reads the TypeScript files as they are.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { ago, date, dateTime, fullDateTime, time } from '../src/primary/ui/dates.ts';
import { followLook } from '../src/primary/ui/look.ts';

const AFTERNOON = new Date(2026, 10, 25, 14, 30, 5).getTime();
const MIDNIGHT = new Date(2026, 0, 2, 0, 5, 9).getTime();

test('a date is written in the format chosen, at once when it changes', () => {
  assert.equal(dateTime(AFTERNOON), '11-25-2026 14:30:05');
  const chosen = { dateFormat: 'dmy', clock: '12', fileIcons: 'outline' };
  followLook(chosen);
  assert.equal(dateTime(AFTERNOON), '25-11-2026 2:30:05\u00a0PM');
  chosen.dateFormat = 'text';
  chosen.clock = '24';
  assert.equal(dateTime(AFTERNOON), 'Nov 25, 2026, 14:30:05');
  assert.equal(fullDateTime(AFTERNOON), 'Wednesday, November 25, 2026 at 14:30:05');
});

test('a format can be asked for, whatever the one chosen: the list of the settings shows them all', () => {
  assert.deepEqual(['mdy', 'dmy', 'ymd', 'text'].map((format) => date(MIDNIGHT, format)), ['01-02-2026', '02-01-2026', '2026-01-02', 'Jan 2, 2026']);
  assert.deepEqual(['24', '12'].map((clock) => time(MIDNIGHT, clock)), ['00:05:09', '12:05:09\u00a0AM']);
});

test('how long ago, in the largest unit that fits', () => {
  const minute = 60_000;
  assert.deepEqual([0, 5, 60, 47 * 60].map((n) => ago(AFTERNOON - n * minute, AFTERNOON)), ['just now', '5 min ago', '1 h ago', '1 d ago']);
});
