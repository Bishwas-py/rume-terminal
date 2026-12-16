// @ts-nocheck
import { expect, test } from 'bun:test';
import { asksForInput, dropOverwrittenLines, stripEscapes } from './ansi';

test('colour, cursor and title sequences come out of terminal text', () => {
  expect(stripEscapes('\x1b[1;32mok\x1b[0m')).toBe('ok');
  expect(stripEscapes('\x1b[?25lhidden\x1b[?25h')).toBe('hidden');
  expect(stripEscapes('\x1b[2 qbar')).toBe('bar');
  expect(stripEscapes('\x1b]0;title\x07after')).toBe('after');
  expect(stripEscapes('plain')).toBe('plain');
});

test('a line rewritten in place with a carriage return keeps only its last version', () => {
  expect(dropOverwrittenLines('10%\r50%\r100%\ndone')).toBe('100%\ndone');
  expect(dropOverwrittenLines('a\r\nb')).toBe('a\r\nb');
});

test('a prompt that waits on you is seen through its colours', () => {
  expect(asksForInput('Continue? (y/n)')).toBe(true);
  expect(asksForInput('Overwrite [y/N]')).toBe(true);
  expect(asksForInput('Do you want to proceed?')).toBe(true);
  expect(asksForInput('Allow edits to src/a.ts?')).toBe(true);
  expect(asksForInput('\x1b[36m❯\x1b[0m 1. Yes')).toBe(true);
  expect(asksForInput('\x1b[36m❯ 1. Yes\x1b[0m')).toBe(true);
  expect(asksForInput('building…')).toBe(false);
});
