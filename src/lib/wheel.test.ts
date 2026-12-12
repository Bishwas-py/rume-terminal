// @ts-nocheck
import { expect, test } from 'bun:test';
import { wheelLines, wheelReport } from './wheel';

test('trackpad: doubled points add up, one scroll per cell height in device pixels', () => {
  expect(wheelLines(10, 0, 20, 2, 30, 0)).toEqual({ lines: 0, carry: 20 });
  expect(wheelLines(10, 0, 20, 2, 30, 20)).toEqual({ lines: 1, carry: 0 });
  expect(wheelLines(60, 0, 20, 2, 30, 0)).toEqual({ lines: 3, carry: 0 });
  expect(wheelLines(60, 0, 20, 1, 30, 0)).toEqual({ lines: 6, carry: 0 });
});

test('leftovers are never reset, scrolling back undoes them', () => {
  expect(wheelLines(-5, 0, 20, 2, 30, 30)).toEqual({ lines: 0, carry: 20 });
});

test('mouse wheel: every notch is at least one tick of three lines', () => {
  expect(wheelLines(1, 1, 20, 2, 30, 0)).toEqual({ lines: 3, carry: 0 });
  expect(wheelLines(-0.1, 1, 20, 2, 30, 0)).toEqual({ lines: -3, carry: 0 });
  expect(wheelLines(-1, 2, 20, 2, 30, 0)).toEqual({ lines: -30, carry: 0 });
});

test('scrolls are sent in the SGR mouse encoding, once per line', () => {
  expect(wheelReport(-2, 4, 7)).toBe('\x1b[<64;4;7M\x1b[<64;4;7M');
  expect(wheelReport(3, 1, 1)).toBe('\x1b[<65;1;1M'.repeat(3));
  expect(wheelReport(0, 1, 1)).toBe('');
});
