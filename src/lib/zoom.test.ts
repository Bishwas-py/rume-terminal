// @ts-nocheck
import { expect, test } from 'bun:test';
import { stepSizes, sizesOn } from './zoom';

const theme = 13;
const plain = { font_size: 0, panel_size: 0 };

test('⌘+ and ⌘− move interface size in 10% steps and text size with it', () => {
  expect(stepSizes(plain, 1, theme)).toEqual({ font_size: 14, panel_size: 110 });
  expect(stepSizes(plain, -1, theme)).toEqual({ font_size: 12, panel_size: 90 });
  expect(stepSizes({ font_size: 20, panel_size: 200 }, 1, theme)).toEqual({ font_size: 20, panel_size: 200 });
  expect(stepSizes({ font_size: 22, panel_size: 160 }, 1, theme)).toEqual({ font_size: 22, panel_size: 170 });
  expect(stepSizes({ font_size: 7, panel_size: 50 }, -1, theme).panel_size).toBe(50);
});

test('⌘0 goes back to the theme sizes', () => {
  expect(stepSizes({ font_size: 18, panel_size: 140 }, 0, theme)).toEqual(plain);
});

test('stepping up then down lands back on the same sizes', () => {
  let s = plain;
  for (let i = 0; i < 5; i++) s = stepSizes(s, 1, theme);
  for (let i = 0; i < 5; i++) s = stepSizes(s, -1, theme);
  expect(s).toEqual(plain);
});

test('a hand-picked text size scales with the interface too', () => {
  expect(stepSizes({ font_size: 16, panel_size: 0 }, 1, theme)).toEqual({ font_size: 18, panel_size: 110 });
});

test('each screen keeps the sizes last chosen on it, a new screen keeps the current ones', () => {
  const screens = { 'Built-in 1512x982': plain, 'LG ULTRAWIDE 3440x1440': { font_size: 17, panel_size: 130 } };
  expect(sizesOn(screens, 'LG ULTRAWIDE 3440x1440', plain)).toEqual({ font_size: 17, panel_size: 130 });
  expect(sizesOn(screens, 'Studio Display 2560x1440', { font_size: 15, panel_size: 120 })).toEqual({ font_size: 15, panel_size: 120 });
});
