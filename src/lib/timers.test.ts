// @ts-nocheck
import { expect, test } from 'bun:test';
import { everyInterval } from './timers';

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
