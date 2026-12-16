// @ts-nocheck
import { expect, test } from 'bun:test';
import { busyNote, closeWarnText, quitWarnText, tabState, working } from './busy';

test('an agent counts as working only while it prints or waits on you, any other program always does', () => {
  expect(working({ agent: true, quiet: 60_000, waiting: false })).toBe(false);
  expect(working({ agent: true, quiet: 500, waiting: false })).toBe(true);
  expect(working({ agent: true, quiet: 60_000, waiting: true })).toBe(true);
  expect(working({ agent: false, quiet: 60_000, waiting: false })).toBe(true);
});

test('a tab tells whether something runs in it, and an open agent with nothing to do reads as idle', () => {
  expect(tabState({ busy: false, agent: false, quiet: 0, waiting: false })).toBeNull();
  expect(tabState({ busy: true, agent: false, quiet: 60000, waiting: false })).toBe('running');
  expect(tabState({ busy: true, agent: true, quiet: 500, waiting: false })).toBe('running');
  expect(tabState({ busy: true, agent: true, quiet: 60000, waiting: false })).toBe('idle');
  expect(tabState({ busy: true, agent: true, quiet: 60000, waiting: true })).toBe('waiting');
});

test('a busy tab is named by its program, its chat title and its place in the tab bar', () => {
  const b = { what: 'claude', agent: true, title: 'fix login', secs: 120, asked: null };
  expect(busyNote(b, 'one\n\n  last line  \n', 1)).toEqual({ name: 'claude "fix login"', tab: ' in tab 2', secs: 120, last: 'last line' });
  expect(busyNote({ ...b, title: null }, '', -1)).toEqual({ name: 'claude', tab: '', secs: 120, last: '' });
  expect(busyNote({ ...b, asked: 'Allow edits?' }, 'x', 0).last).toBe('last asked: Allow edits?');
});

test('closing a busy tab warns with how long it has run, quitting counts what still runs', () => {
  const now = Date.UTC(2026, 11, 15, 10, 30);
  expect(closeWarnText({ name: 'npm', tab: ' in tab 1', secs: 300, last: '' }, now)).toBe('npm is running in tab 1, started 5m ago');
  expect(quitWarnText(['npm in tab 1'])).toBe('npm in tab 1 is still running');
  expect(quitWarnText(['npm in tab 1', 'cargo', 'x'])).toBe('npm in tab 1 and 2 more are still running');
});
