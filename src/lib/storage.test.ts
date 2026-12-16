// @ts-nocheck
import { beforeEach, expect, test } from 'bun:test';
import { shownKey, storedFlag, storedNumber, storeFlag, widthKey } from './storage';

const kept = new Map();
globalThis.localStorage = { getItem: (k) => (kept.has(k) ? kept.get(k) : null), setItem: (k, v) => kept.set(k, String(v)), removeItem: (k) => kept.delete(k) };
beforeEach(() => kept.clear());

test('a stored number reads 0 when missing or not a number', () => {
  expect(storedNumber(widthKey('nav'))).toBe(0);
  localStorage.setItem('rume-nav-w', '312');
  expect(storedNumber('rume-nav-w')).toBe(312);
  localStorage.setItem('rume-nav-w', 'wide');
  expect(storedNumber('rume-nav-w')).toBe(0);
});

test('a panel shows unless it was stored as hidden', () => {
  expect(storedFlag(shownKey('aside'))).toBe(true);
  storeFlag('rume-aside', false);
  expect(storedFlag('rume-aside')).toBe(false);
  storeFlag('rume-aside', true);
  expect(localStorage.getItem('rume-aside')).toBe('1');
});
