// Tests of the curve of the motions written frame by frame (src/primary/ui/motion.ts) and of the
// notches of a wheel (src/primary/ui/wheel.ts). Run by `npm test`.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { cubicBezier, curve } from '../src/primary/ui/motion.ts';
import { isNotch } from '../src/primary/ui/wheel.ts';

const near = (a, b, by = 1e-4) => assert.ok(Math.abs(a - b) < by, `${a} is not ${b}`);

test('a cubic-bezier starts at 0, ends at 1, and never goes back', () => {
  const ease = cubicBezier(0.2, 0.8, 0.2, 1);
  assert.equal(ease(0), 0);
  assert.equal(ease(1), 1);
  assert.equal(ease(-1), 0);
  assert.equal(ease(2), 1);
  let last = 0;
  for (let t = 0.01; t < 1; t += 0.01) {
    const y = ease(t);
    assert.ok(y >= last, `back at ${t}`);
    last = y;
  }
});

test('a cubic-bezier gives the values of CSS', () => {
  // The "ease" of CSS, cubic-bezier(0.25, 0.1, 0.25, 1), is at 0.8024 halfway.
  near(cubicBezier(0.25, 0.1, 0.25, 1)(0.5), 0.8024);
  // A straight line stays one.
  near(cubicBezier(0.3, 0.3, 0.7, 0.7)(0.37), 0.37);
  // The curve of Ramure goes fast first: more than 70% of the way at a third of the time.
  assert.ok(cubicBezier(0.2, 0.8, 0.2, 1)(1 / 3) > 0.7);
});

test('the curve of a token is read from its text', () => {
  near(curve(' cubic-bezier(0.25, 0.1, 0.25, 1)')(0.5), 0.8024);
  near(curve('cubic-bezier(0.2,0.8,0.2,1)')(0.5), cubicBezier(0.2, 0.8, 0.2, 1)(0.5), 1e-9);
  // Anything else is a line, within 0 and 1.
  assert.equal(curve('')(0.4), 0.4);
  assert.equal(curve('linear')(1.5), 1);
  assert.equal(curve('cubic-bezier(a, 1, 2)')(0.25), 0.25);
});

test('a notch is a delta in lines or pages, or whole notches of 120', () => {
  assert.equal(isNotch({ deltaMode: 1 }), true);
  assert.equal(isNotch({ deltaMode: 2 }), true);
  assert.equal(isNotch({ deltaMode: 0, wheelDeltaY: -120 }), true);
  assert.equal(isNotch({ deltaMode: 0, wheelDeltaY: 240 }), true);
  // A touchpad, or a wheel that spins freely: parts of a notch.
  assert.equal(isNotch({ deltaMode: 0, wheelDeltaY: -7 }), false);
  assert.equal(isNotch({ deltaMode: 0, wheelDeltaY: 132 }), false);
  // A sideways wheel, or an engine without the older delta.
  assert.equal(isNotch({ deltaMode: 0, wheelDeltaY: 0 }), false);
  assert.equal(isNotch({ deltaMode: 0 }), false);
});
