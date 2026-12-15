// @ts-nocheck
import { expect, test } from 'bun:test';
import { replay, snapshot, unpack } from './restore';

test('a replayed screen leaves no mode on that the saved one turned on', () => {
  const saved = 'codex\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1006h\x1b[?2004h\x1b[?1h\x1b=\x1b[?1049h\x1b[Hfull screen';
  const out = replay(saved);
  expect(out.startsWith(saved)).toBe(true);
  const after = out.slice(saved.length);
  for (const off of ['\x1b[?1000l', '\x1b[?1002l', '\x1b[?1003l', '\x1b[?1006l', '\x1b[?2004l', '\x1b[?1l', '\x1b>', '\x1b[?1047l']) expect(after).toContain(off);
  expect(after).not.toContain('\x1b[?1049l');
  expect(after).toContain('last time');
  expect(after.indexOf('\x1b[?1047l')).toBeLessThan(after.indexOf('last time'));
});

test('local storage goes out whole and comes back key by key', () => {
  const from = new Map([['rume-tabs', '{"current":"/p"}'], ['rume-screen-/p', 'hello']]);
  const store = { get length() { return from.size; }, key: (i) => [...from.keys()][i], getItem: (k) => from.get(k) ?? null };
  const into = new Map();
  unpack(snapshot(store), { setItem: (k, v) => into.set(k, v) });
  expect(into).toEqual(from);
  unpack('not json', { setItem: () => { throw new Error('wrote'); } });
});
