// @ts-nocheck
import { expect, test } from 'bun:test';
import { resizer } from './resize';

test('a drag of many pixels resizes once per frame, and only when the grid changes', () => {
  const frames: (() => void)[] = [];
  let dims = { cols: 80, rows: 24 };
  const applied: string[] = [];
  const onResize = resizer(() => dims, (cols, rows) => applied.push(`${cols}x${rows}`), (f) => frames.push(f));

  for (let px = 0; px < 50; px++) onResize();
  expect(frames.length).toBe(1);
  frames.shift()!();
  expect(applied).toEqual(['80x24']);

  onResize();
  frames.shift()!();
  expect(applied).toEqual(['80x24']);

  dims = { cols: 100, rows: 30 };
  for (let px = 0; px < 50; px++) onResize();
  frames.shift()!();
  expect(applied).toEqual(['80x24', '100x30']);
});

test('a hidden terminal with no size is left alone', () => {
  const frames: (() => void)[] = [];
  const applied: string[] = [];
  resizer(() => undefined, (c, r) => applied.push(`${c}x${r}`), (f) => frames.push(f))();
  frames.shift()!();
  expect(applied).toEqual([]);
});
