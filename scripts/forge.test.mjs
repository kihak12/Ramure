// Tests of what the interface reads in the address of an instance (src/domain/forge/model/address.ts).
// Run by `npm test`: Node reads the TypeScript files as they are.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { inClear, serverOf, shortAddress } from '../src/domain/forge/model/address.ts';

test('only an address in http:// sends the token in clear', () => {
  for (const typed of ['http://git.example.com', ' HTTP://git.example.com']) assert.equal(inClear(typed), true, typed);
  for (const typed of ['', 'git.example.com', 'https://git.example.com', 'http:/git', 'https://git.example.com/?to=http://a.b']) assert.equal(inClear(typed), false, typed);
});

test('an address is shown without https://, and its server alone without its path', () => {
  for (const [typed, short, server] of [
    ['https://git.example.com', 'git.example.com', 'git.example.com'],
    [' http://example.com:8080/gitlab/ ', 'http://example.com:8080/gitlab', 'example.com'],
    ['example.com/gitlab?nav=home', 'example.com/gitlab?nav=home', 'example.com'],
    ['https://[2001:db8::7]:8443', '[2001:db8::7]:8443', '[2001:db8::7]'],
    ['https://[2001:db8::7]', '[2001:db8::7]', '[2001:db8::7]'],
  ]) {
    assert.deepEqual([shortAddress(typed), serverOf(typed)], [short, server], typed);
  }
});
