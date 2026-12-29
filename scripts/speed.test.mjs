// Tests of the speed of a transfer and its time left (src/domain/files/model/speed.ts). Run by
// `npm test`.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Meter, speed, spokenPace, spokenSpeed, timeLeft, took } from '../src/domain/files/model/speed.ts';
import { size } from '../src/domain/files/model/sizes.ts';

/** A copy at a steady `perSecond`, sampled every 100 ms from `from` to `to` (ms). */
function steady(meter, perSecond, from, to, bytes = 0) {
  for (let at = from; at <= to; at += 100) meter.add(at, bytes + Math.round(((at - from) / 1000) * perSecond), 0);
  return bytes + Math.round(((to - from) / 1000) * perSecond);
}

test('no speed during the first second of a copy, nor before it', () => {
  const meter = new Meter();
  assert.deepEqual(meter.pace(0, 1000), { rate: null, stalled: false, left: null });
  steady(meter, 1_000_000, 0, 900);
  assert.equal(meter.pace(900, 10_000_000).rate, null);
  assert.ok(meter.pace(1000, 10_000_000).rate > 0);
});

test('a steady copy has its speed, and its time left once it has run 5 seconds', () => {
  const meter = new Meter();
  steady(meter, 2_000_000, 0, 4000);
  const early = meter.pace(4000, 20_000_000);
  assert.ok(Math.abs(early.rate - 2_000_000) < 50_000, `rate ${early.rate}`);
  assert.equal(early.left, null);
  steady(meter, 2_000_000, 4100, 6000, 8_200_000);
  const settled = meter.pace(6000, 20_000_000);
  assert.ok(Math.abs(settled.left - 4) < 0.2, `left ${settled.left}`);
  assert.equal(settled.stalled, false);
});

test('the speed follows a change of pace within the span of 3 seconds', () => {
  const meter = new Meter();
  const done = steady(meter, 10_000_000, 0, 10_000);
  steady(meter, 1_000_000, 10_100, 14_000, done);
  const slower = meter.pace(14_000, 1e12).rate;
  assert.ok(Math.abs(slower - 1_000_000) < 50_000, `rate ${slower}`);
});

test('a copy with no byte and no file for 5 seconds is stalled, until bytes move again', () => {
  const meter = new Meter();
  const done = steady(meter, 1_000_000, 0, 3000);
  assert.equal(meter.pace(7900, 1e9).stalled, false);
  const still = meter.pace(8000, 1e9);
  assert.equal(still.stalled, true);
  assert.equal(still.rate, 0);
  assert.equal(still.left, null);
  meter.add(8100, done + 50_000, 0);
  assert.equal(meter.pace(8100, 1e9).stalled, false);
});

test('a file done counts as a move, even without bytes: a run of empty files is not stalled', () => {
  const meter = new Meter();
  meter.add(0, 0, 0);
  meter.add(4000, 0, 1);
  assert.equal(meter.pace(8000, 0).stalled, false);
  assert.equal(meter.pace(9000, 0).stalled, true);
});

test('the speed is written in the units of the sizes, and spoken in words', () => {
  assert.equal(speed(24_300_000), '24.3 MB/s');
  assert.equal(speed(512_000), '512 kB/s');
  assert.equal(speed(800.4), '800 B/s');
  assert.equal(size(1_500_000_000), '1.5 GB');
  assert.equal(spokenSpeed(24_300_000), '24.3 megabytes per second');
  assert.equal(spokenSpeed(800), '800 bytes per second');
});

test('the time left, rounded as a person says it', () => {
  assert.equal(timeLeft(4), 'A few seconds left');
  assert.equal(timeLeft(38), 'About 40 seconds left');
  assert.equal(timeLeft(58), 'About 1 minute left');
  assert.equal(timeLeft(185), 'About 3 minutes left');
  assert.equal(timeLeft(3600), 'About 1 hour left');
  assert.equal(timeLeft(4200), 'About 1 hour 10 minutes left');
  assert.equal(timeLeft(7300), 'About 2 hours 2 minutes left');
});

test('how long a copy took', () => {
  assert.equal(took(59_400), '59 seconds');
  assert.equal(took(1000), '1 second');
  assert.equal(took(72_000), '1 minute 12 seconds');
  assert.equal(took(120_000), '2 minutes');
  assert.equal(took(3_780_000), '1 hour 3 minutes');
});

test('a screen reader hears the speed with the time left', () => {
  assert.equal(spokenPace(24_300_000, 38), '24.3 megabytes per second, about 40 seconds left');
  assert.equal(spokenPace(24_300_000, 4), '24.3 megabytes per second, a few seconds left');
  assert.equal(spokenPace(24_300_000, null), '24.3 megabytes per second');
});
