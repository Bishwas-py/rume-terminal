// @ts-nocheck
import { expect, test } from 'bun:test';
import { clampIndex, wrapIndex } from './list-index';

test('stepping through a list wraps around both ends', () => {
  expect(wrapIndex(0, 1, 3)).toBe(1);
  expect(wrapIndex(2, 1, 3)).toBe(0);
  expect(wrapIndex(0, -1, 3)).toBe(2);
  expect(wrapIndex(0, 1, 1)).toBe(0);
  expect(wrapIndex(-1, 1, 4)).toBe(0);
  expect(wrapIndex(-1, -1, 4)).toBe(2);
});

test('a position past either end stops at that end', () => {
  expect(clampIndex(-1, 3)).toBe(0);
  expect(clampIndex(5, 3)).toBe(2);
  expect(clampIndex(1, 3)).toBe(1);
  expect(clampIndex(0, 0)).toBe(-1);
});
