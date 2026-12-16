// @ts-nocheck
import { describe, expect, test } from 'bun:test';
import { dropAt, inside, insertAfter, keepOrder, moved, picksTop, projectAt, shiftOf, tabState, working } from './tabs';

test('an agent counts as working only while it prints or waits on you, any other program always does', () => {
  expect(working({ agent: true, quiet: 60_000, waiting: false })).toBe(false);
  expect(working({ agent: true, quiet: 500, waiting: false })).toBe(true);
  expect(working({ agent: true, quiet: 60_000, waiting: true })).toBe(true);
  expect(working({ agent: false, quiet: 60_000, waiting: false })).toBe(true);
});

test('a folder belongs to the most specific project it sits inside, by whole folder names', () => {
  const projects = ['/Users/sam/Projects/alpha', '/Users/sam/Projects/beta', '/Users/sam/Projects/alpha/tools/gamma'];
  expect(projectAt('/Users/sam/Projects/beta', projects)).toBe('/Users/sam/Projects/beta');
  expect(projectAt('/Users/sam/Projects/beta/src/lib', projects)).toBe('/Users/sam/Projects/beta');
  expect(projectAt('/Users/sam/Projects/alpha/tools/gamma/x', projects)).toBe('/Users/sam/Projects/alpha/tools/gamma');
  expect(projectAt('/Users/sam/Projects/alpha-old', projects)).toBeUndefined();
  expect(projectAt('/tmp', projects)).toBeUndefined();
  expect(inside('/p/alpha', '/p/alpha')).toBe(true);
  expect(inside('/p/alpha/src', '/p/alpha')).toBe(true);
  expect(inside('/p/alpha-old', '/p/alpha')).toBe(false);
});

test('a new tab lands right after the one you are on, or at the end if that one is unknown', () => {
  expect(insertAfter(['a', 'b', 'c'], 'a', 'n')).toEqual(['a', 'n', 'b', 'c']);
  expect(insertAfter(['a', 'b', 'c'], 'c', 'n')).toEqual(['a', 'b', 'c', 'n']);
  expect(insertAfter(['a', 'b'], 'zz', 'n')).toEqual(['a', 'b', 'n']);
});

describe('combined tab order', () => {
  test('keeps the saved order, drops closed tabs and puts new ones at the end', () => {
    expect(keepOrder(['c', 'a', 'gone'], ['a', 'b', 'c', 'd'])).toEqual(['c', 'a', 'b', 'd']);
    expect(keepOrder([], ['a', 'b'])).toEqual(['a', 'b']);
  });
});

describe('dragging a tab', () => {
  const centers = [50, 150, 250, 350];

  test('lands where its centre has passed the other tabs centres', () => {
    expect(dropAt(centers, 0, 60)).toBe(0);
    expect(dropAt(centers, 0, 160)).toBe(1);
    expect(dropAt(centers, 0, 400)).toBe(3);
    expect(dropAt(centers, 3, 140)).toBe(1);
    expect(dropAt(centers, 3, -20)).toBe(0);
  });

  test('slides only the tabs between where it was and where it will land', () => {
    expect([0, 1, 2, 3].map((i) => shiftOf(i, 0, 2, 100))).toEqual([0, -100, -100, 0]);
    expect([0, 1, 2, 3].map((i) => shiftOf(i, 3, 1, 100))).toEqual([0, 100, 100, 0]);
    expect([0, 1, 2, 3].map((i) => shiftOf(i, 1, 1, 100))).toEqual([0, 0, 0, 0]);
  });

  test('moves an item from one place to another', () => {
    expect(moved(['a', 'b', 'c', 'd'], 0, 2)).toEqual(['b', 'c', 'a', 'd']);
    expect(moved(['a', 'b', 'c', 'd'], 3, 1)).toEqual(['a', 'd', 'b', 'c']);
  });
});

test('the suggestion panel shows only on an empty prompt, below the cursor unless that runs off the screen', () => {
  const at = { top: 100, height: 20, count: 4, screenH: 600 };
  expect(picksTop({ ...at, atPrompt: false })).toBeNull();
  expect(picksTop({ ...at, atPrompt: true, count: 0 })).toBeNull();
  expect(picksTop({ ...at, atPrompt: true })).toBe(120);
  expect(picksTop({ ...at, atPrompt: true, top: 550 })).toBe(450);
});

test('a tab tells whether something runs in it, and an open agent with nothing to do reads as idle', () => {
  expect(tabState({ busy: false, agent: false, quiet: 0, waiting: false })).toBeNull();
  expect(tabState({ busy: true, agent: false, quiet: 60000, waiting: false })).toBe('running');
  expect(tabState({ busy: true, agent: true, quiet: 500, waiting: false })).toBe('running');
  expect(tabState({ busy: true, agent: true, quiet: 60000, waiting: false })).toBe('idle');
  expect(tabState({ busy: true, agent: true, quiet: 60000, waiting: true })).toBe('waiting');
});
