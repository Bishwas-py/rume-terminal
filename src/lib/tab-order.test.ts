// @ts-nocheck
import { describe, expect, test } from 'bun:test';
import { dropAt, folderOfTab, insertAfter, keepOrder, moved, newTabId, shiftOf, shortTitle } from './tab-order';

test('a new tab id is its folder and the time it opened, and leads back to the folder', () => {
  expect(newTabId('/p/alpha', 1700)).toBe('/p/alpha\u00011700');
  expect(folderOfTab(newTabId('/p/alpha', 1700))).toBe('/p/alpha');
  expect(folderOfTab('/p/alpha')).toBe('/p/alpha');
});

test('a side tab title stops at 24 characters', () => {
  expect(shortTitle('a'.repeat(24))).toBe('a'.repeat(24));
  expect(shortTitle('a'.repeat(25))).toBe(`${'a'.repeat(23)}…`);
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
