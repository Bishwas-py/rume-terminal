// @ts-nocheck
import { expect, test } from 'bun:test';
import { everyInterval, expiring } from './timers';

test('an expiring value clears itself, and a new value restarts the wait', async () => {
  const seen = [];
  const show = expiring((v) => seen.push(v), 20);
  show('a');
  await new Promise((r) => setTimeout(r, 10));
  show('b');
  await new Promise((r) => setTimeout(r, 15));
  expect(seen).toEqual(['a', 'b']);
  await new Promise((r) => setTimeout(r, 15));
  expect(seen).toEqual(['a', 'b', null]);
});

test('an interval runs until it is stopped', async () => {
  let n = 0;
  const stop = everyInterval(() => n++, 5);
  await new Promise((r) => setTimeout(r, 28));
  stop();
  const seen = n;
  await new Promise((r) => setTimeout(r, 20));
  expect(seen).toBeGreaterThan(1);
  expect(n).toBe(seen);
});
