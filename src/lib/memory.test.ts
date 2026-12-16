// @ts-nocheck
import { expect, test } from 'bun:test';
import { isQuestion, recents, remembered, reusable, same, whenReady } from './memory';

test('a worked out command runs when you are here, and waits in the palette when risky or you are away', () => {
  expect(whenReady({ risky: false, here: true, onIt: true })).toBe('run');
  expect(whenReady({ risky: false, here: true, onIt: false })).toBe('run');
  expect(whenReady({ risky: true, here: true, onIt: true })).toBe('ask');
  expect(whenReady({ risky: true, here: true, onIt: false })).toBe('hold');
  expect(whenReady({ risky: false, here: false, onIt: true })).toBe('hold');
  expect(whenReady({ risky: true, here: false, onIt: false })).toBe('hold');
});

const H = 3600_000;
const now = 10 * 24 * H;
const past = (over) => ({ id: 'r1', at: now - H, request: 'find the biggest files', folder: '/p/a', cmd: 'du -sh * | sort -rh', state: 'ok', opened: true, ...over });

test('the same request with filler words or punctuation matches, a different verb never does', () => {
  expect(same('find the biggest files', 'Please find biggest files?')).toBe(true);
  expect(same('find the biggest files', 'can you find the biggest files')).toBe(true);
  expect(same('find the biggest files', 'delete the biggest files')).toBe(false);
  expect(same('open beta-tool', 'open beta tool')).toBe(false);
});

test('only commands that worked, were seen, and hold no words the request did not give are reusable', () => {
  expect(reusable(past({}))).toBe(true);
  expect(reusable(past({ state: 'failed' }))).toBe(false);
  expect(reusable(past({ state: 'stopped' }))).toBe(false);
  expect(reusable(past({ opened: false }))).toBe(false);
  expect(reusable(past({ request: 'commit my work', cmd: 'git add -A && git commit -m "fix sidebar width"' }))).toBe(false);
  expect(reusable(past({ request: 'open google chrome', cmd: 'open -a "Google Chrome"' }))).toBe(true);
  expect(reusable(past({ request: 'show the docs in firefox', cmd: 'open -a Firefox http://localhost:4000/docs' }))).toBe(false);
  expect(reusable(past({ request: 'show the report', cmd: 'open /Users/me/work/out/report.pdf' }))).toBe(false);
  expect(reusable(past({ request: 'open https://example.com', cmd: 'open https://example.com' }))).toBe(true);
});

test('a remembered command comes back only for the same request in the same folder', () => {
  const list = [past({}), past({ id: 'r2', at: now - 2 * H, cmd: 'older' })];
  expect(remembered(list, 'find biggest files', '/p/a')?.id).toBe('r1');
  expect(remembered(list, 'find biggest files', '/p/b')).toBeUndefined();
  expect(remembered([past({ opened: false })], 'find biggest files', '/p/a')).toBeUndefined();
});

test('a recent picked from the list follows the same rule, so a stale link is worked out again', () => {
  const stale = past({ id: 'r3', request: 'show the docs', cmd: 'open http://localhost:4000/docs', folder: '/p/b' });
  expect(remembered([stale], 'show the docs', '/p/a', stale)).toBeUndefined();
  const other = past({ id: 'r4', folder: '/p/b' });
  expect(remembered([other], 'find biggest files', '/p/a', other)?.id).toBe('r4');
});

test('recents keep three days, merge repeats with a count, and put this folder first', () => {
  const list = [
    past({ id: 'a', at: now - 1 * H, request: 'kill port 3000', folder: '/p/b', cmd: 'lsof -ti:3000 | xargs kill' }),
    past({ id: 'b', at: now - 2 * H }),
    past({ id: 'c', at: now - 5 * H, request: 'Find the biggest files!' }),
    past({ id: 'd', at: now - 4 * 24 * H, request: 'old one' }),
    past({ id: 'e', at: now - 3 * H, request: 'still going', state: 'running' }),
  ];
  const r = recents(list, now, '/p/a');
  expect(r.map((x) => x.id)).toEqual(['b', 'a']);
  expect(r[0].times).toBe(2);
});

test('questions are told apart from requests', () => {
  expect(isQuestion('what file is consuming the most storage?')).toBe(true);
  expect(isQuestion('why did the build fail')).toBe(true);
  expect(isQuestion('is port 3000 busy?')).toBe(true);
  expect(isQuestion('find what is taking most storage')).toBe(false);
  expect(isQuestion('clone github.com/you/repo')).toBe(false);
  expect(isQuestion('rume terminal')).toBe(false);
});
