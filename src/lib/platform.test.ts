// @ts-nocheck
import { expect, test } from 'bun:test';
import { base, caps, inField, isAbs, isKeyLabel, keyFor, keyLabel, rightClick, slash, tilde, within } from './platform';

test('mac labels use glyphs in the usual modifier order, windows keeps the words', () => {
  expect(keyLabel(false, 'CmdOrCtrl+Shift+O')).toBe('⇧⌘O');
  expect(keyLabel(false, 'CmdOrCtrl+Alt+Backspace')).toBe('⌥⌘⌫');
  expect(keyLabel(false, 'CmdOrCtrl+-')).toBe('⌘-');
  expect(keyLabel(true, 'Ctrl+Shift+K')).toBe('Ctrl+Shift+K');
  expect(keyLabel(true, 'Ctrl+-')).toBe('Ctrl+-');
  expect(keyLabel(true, 'CmdOrCtrl+S')).toBe('Ctrl+S');
  expect(keyLabel(false, 'CmdOrCtrl+S')).toBe('⌘S');
  expect(keyLabel(false, '')).toBe('');
});

test('keycaps split per platform and tips know a shortcut when they see one', () => {
  expect(caps(false, '⇧⌘O')).toEqual(['⇧', '⌘', 'O']);
  expect(caps(true, 'Ctrl+Shift+K')).toEqual(['Ctrl', 'Shift', 'K']);
  expect(caps(true, 'Ctrl++')).toEqual(['Ctrl', '+']);
  expect(isKeyLabel(false, '⌘K')).toBe(true);
  expect(isKeyLabel(false, 'choose a folder')).toBe(false);
  expect(isKeyLabel(true, 'Ctrl+Shift+B')).toBe(true);
  expect(isKeyLabel(true, 'choose a folder in Explorer')).toBe(false);
});

test('a key press finds its shortcut by physical key and exact modifiers', () => {
  const keys = { search: 'Ctrl+Shift+K', toggle_aside: 'Ctrl+Shift+Alt+B', bigger: 'Ctrl+=', tab_1: 'Ctrl+1', next_folder: 'Ctrl+Down', next_tab: 'Ctrl+Shift+]' };
  const press = (code, mods = {}) => ({ code, ctrlKey: true, shiftKey: false, altKey: false, metaKey: false, ...mods });
  expect(keyFor(keys, press('KeyK', { shiftKey: true }))).toBe('search');
  expect(keyFor(keys, press('KeyK'))).toBeUndefined();
  expect(keyFor(keys, press('KeyB', { shiftKey: true, altKey: true }))).toBe('toggle_aside');
  expect(keyFor(keys, press('Equal'))).toBe('bigger');
  expect(keyFor(keys, press('Digit1'))).toBe('tab_1');
  expect(keyFor(keys, press('ArrowDown'))).toBe('next_folder');
  expect(keyFor(keys, press('BracketRight', { shiftKey: true }))).toBe('next_tab');
  expect(keyFor(keys, press('KeyK', { shiftKey: true, ctrlKey: false }))).toBeUndefined();
});

test('copy and paste answer to Ctrl and to Ctrl+Shift, like Windows Terminal', () => {
  const keys = { copy: 'Ctrl+C', paste: 'Ctrl+V', search: 'Ctrl+K' };
  const press = (code, mods = {}) => ({ code, ctrlKey: true, shiftKey: false, altKey: false, metaKey: false, ...mods });
  expect(keyFor(keys, press('KeyC'))).toBe('copy');
  expect(keyFor(keys, press('KeyC', { shiftKey: true }))).toBe('copy');
  expect(keyFor(keys, press('KeyV', { shiftKey: true }))).toBe('paste');
  expect(keyFor(keys, press('KeyK', { shiftKey: true }))).toBeUndefined();
});

test('a right-click in the terminal copies a selection or pastes, only on a PC', () => {
  expect(rightClick(true, true)).toBe('copy');
  expect(rightClick(true, false)).toBe('paste');
  expect(rightClick(false, true)).toBeUndefined();
  expect(rightClick(false, false)).toBeUndefined();
});

test('paths read the same with either slash', () => {
  expect(slash('c:\\Users\\me\\kit')).toBe('C:/Users/me/kit');
  expect(slash('\\\\?\\C:\\Users\\me')).toBe('C:/Users/me');
  expect(slash('\\\\?\\UNC\\server\\share\\kit')).toBe('//server/share/kit');
  expect(base('C:/Users/me/kit/')).toBe('kit');
  expect(base('C:\\Users\\me\\kit')).toBe('kit');
  expect(isAbs('C:/x')).toBe(true);
  expect(isAbs('/x')).toBe(true);
  expect(isAbs('src/x')).toBe(false);
  expect(within('C:/Users/me/kit/src', 'C:/Users/me/kit')).toBe(true);
  expect(within('C:/Users/me/kitchen', 'C:/Users/me/kit')).toBe(false);
  expect(tilde('C:/Users/me', 'C:/Users/me/kit')).toBe('~/kit');
  expect(tilde('/Users/me', '/Users/meg/x')).toBe('/Users/meg/x');
});

test('the notes box, fields and inputs take their own paste, the terminal does not', () => {
  const el = (matches: string) => ({ closest: (sel: string) => (sel.split(', ').includes(matches) ? {} : null) });
  expect(inField(el('[contenteditable="true"]'))).toBe(true);
  expect(inField(el('input'))).toBe(true);
  expect(inField(el('.xterm-helper-textarea'))).toBe(false);
  expect(inField(null)).toBe(false);
});
