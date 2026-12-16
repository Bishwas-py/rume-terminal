// @ts-nocheck
import { expect, test } from 'bun:test';
import { cellAt, fileLinks, hexColors, macKeySequence, screenKey, xtermLook } from './terminal-text';

test('file paths in terminal lines become links, urls and folders do not', () => {
  expect(fileLinks('edit src/lib/a.ts and ./b.md, ~/c.json or file:///tmp/d.txt').map((l) => l.text)).toEqual(['src/lib/a.ts', './b.md', '~/c.json', 'file:///tmp/d.txt']);
  expect(fileLinks('see https://x.dev/a.html')).toEqual([]);
  expect(fileLinks('cd src/lib')).toEqual([]);
  expect(fileLinks('call fn.call(x)')).toEqual([]);
  expect(fileLinks('  /etc/hosts.conf')).toEqual([{ start: 2, text: '/etc/hosts.conf' }]);
});

test('hex colours are found at three or six digits only', () => {
  expect(hexColors('a #abc b #abcdef c #abcd d #12345g')).toEqual([{ start: 2, text: '#abc' }, { start: 9, text: '#abcdef' }]);
});

test('mac word and line keys send the shell sequences', () => {
  expect(macKeySequence({ metaKey: true, altKey: false, key: 'ArrowLeft' })).toBe('\x01');
  expect(macKeySequence({ metaKey: false, altKey: true, key: 'Backspace' })).toBe('\x1b\x7f');
  expect(macKeySequence({ metaKey: false, altKey: false, key: 'ArrowLeft' })).toBe('');
  expect(macKeySequence({ metaKey: true, altKey: false, key: 'k' })).toBeUndefined();
});

test('a pointer maps to a 1-based cell, clamped to the grid', () => {
  const rect = { left: 10, top: 20, width: 800, height: 400 };
  expect(cellAt(rect, 80, 20, 15, 25)).toEqual({ col: 1, row: 1 });
  expect(cellAt(rect, 80, 20, 805, 415)).toEqual({ col: 80, row: 20 });
  expect(cellAt(rect, 80, 20, 2000, -50)).toEqual({ col: 80, row: 1 });
});

test('the terminal takes theme colours, skipping palette entries a theme leaves out', () => {
  const vars = { '--term-fg': '#fff', '--term-font': 'Menlo', '--term-font-size': '14px', '--ansi-red': '#f00' };
  const look = xtermLook((n) => vars[n] ?? '');
  expect(look.theme).toMatchObject({ background: '#00000000', foreground: '#fff', red: '#f00' });
  expect(look.theme.green).toBeUndefined();
  expect(look.fontSize).toBe(14);
  expect(xtermLook(() => '').fontSize).toBe(13);
  expect(screenKey('a')).toBe('rume-screen-a');
});
