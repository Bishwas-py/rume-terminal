// @ts-nocheck
import { expect, test } from 'bun:test';
import { menuAt, picksTop, tooltipAt } from './placement';

test('the suggestion panel shows only on an empty prompt, below the cursor unless that runs off the screen', () => {
  const at = { top: 100, height: 20, count: 4, screenH: 600 };
  expect(picksTop({ ...at, atPrompt: false })).toBeNull();
  expect(picksTop({ ...at, atPrompt: true, count: 0 })).toBeNull();
  expect(picksTop({ ...at, atPrompt: true })).toBe(120);
  expect(picksTop({ ...at, atPrompt: true, top: 550 })).toBe(450);
});

test('a tooltip sits left of the pointer and below it, flipping at the window edges', () => {
  const view = { width: 1000, height: 800 };
  const box = { width: 100, height: 20 };
  expect(tooltipAt(500, 300, box, view)).toEqual({ left: 390, top: 314 });
  expect(tooltipAt(50, 300, box, view)).toEqual({ left: 76, top: 314 });
  expect(tooltipAt(990, 300, { width: 1200, height: 20 }, view).left).toBe(-204);
  expect(tooltipAt(500, 790, box, view)).toEqual({ left: 390, top: 760 });
  expect(tooltipAt(500, 5, { width: 100, height: 900 }, view).top).toBe(4);
});

test('a menu stays inside the window', () => {
  const view = { width: 1000, height: 800 };
  expect(menuAt(990, 790, { width: 200, height: 100 }, view)).toEqual({ x: 796, y: 696 });
  expect(menuAt(-10, 10, { width: 200, height: 100 }, view)).toEqual({ x: 4, y: 10 });
});
