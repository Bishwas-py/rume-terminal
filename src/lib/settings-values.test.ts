// @ts-nocheck
import { expect, test } from 'bun:test';
import { changeSummary, DEFAULT_SETTINGS, knownSettings, normalizedSettings, seeThrough } from './settings-values';

test('settings come back inside their ranges, and 100% interface means the default', () => {
  const s = normalizedSettings({ ...DEFAULT_SETTINGS, see_through: 72.6, font_size: 40, panel_size: 30 });
  expect([s.see_through, s.font_size, s.panel_size]).toEqual([60, 22, 50]);
  expect(normalizedSettings({ ...DEFAULT_SETTINGS, panel_size: 100 }).panel_size).toBe(0);
  expect(normalizedSettings({ ...DEFAULT_SETTINGS, panel_size: 121.4 }).panel_size).toBe(121);
  expect(normalizedSettings({ ...DEFAULT_SETTINGS, see_through: 'x', font_size: 0 })).toMatchObject({ see_through: 0, font_size: 0 });
  expect(seeThrough(-5)).toBe(0);
});

test('a plain words change keeps only keys Rume knows', () => {
  expect(knownSettings({ font_size: 14, sparkle: true }, DEFAULT_SETTINGS)).toEqual({ font_size: 14 });
});

test('every change is said back in words', () => {
  expect(changeSummary({})).toBe('nothing to change');
  expect(changeSummary({ font_size: 15, see_through: 0, combined_tabs: true })).toBe('text is 15px, solid again, every session in one tab bar');
  expect(changeSummary({ theme: 'night', folders: false, log: true, ai: false })).toBe('theme is night, sidebar hidden, log shown, AI off');
  expect(changeSummary({ bg: '', font: 'Menlo', panel_size: 0, suggest_on_open: true, prompt_row: false })).toBe(
    "theme's own background, font is Menlo, interface back to normal size, suggestions on, project row off",
  );
  expect(changeSummary({ fit_screen: true })).toBe('fit screen');
});
