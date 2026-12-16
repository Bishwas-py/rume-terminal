// @ts-nocheck
import { expect, test } from 'bun:test';
import { kindOf, labelOf, line, toneOf } from './kinds';

test('a whole value gets one kind', () => {
  const cases: [string, string][] = [
    ['https://example.com/acme', 'url'],
    ['/Users/sam/code/alpha', 'folder'],
    ['~/code/beta', 'folder'],
    ['src/lib/', 'folder'],
    ['src/lib/view.ts', 'file'],
    ['./README.md', 'file'],
    ['9322ff2', 'commit'],
    ['2026-12-15T10:30:00Z', 'time'],
    ['2026-12-15 10:30', 'time'],
    ['300ms', 'duration'],
    ['2.31s', 'duration'],
    ['42', 'number'],
    ['1.2GB', 'number'],
    ['45%', 'number'],
    ['failed', 'status'],
    ['passed', 'status'],
    ['[origin/main: ahead 2]', 'ref'],
    ['"quoted"', 'quote'],
    ['origin/main', 'plain'],
    ['Keep typing focus', 'plain'],
    ['', 'plain'],
  ];
  for (const [text, kind] of cases) expect([text, kindOf(text)]).toEqual([text, kind]);
});

test('times read relative and long durations read short, other values as written', () => {
  const now = Date.parse('2026-12-15T10:30:00Z');
  expect(labelOf({ text: '2026-12-15T08:00:00Z', kind: 'time' }, now)).toBe('2h ago');
  expect(labelOf({ text: 'not a time', kind: 'time' }, now)).toBe('not a time');
  expect(labelOf({ text: '7200s', kind: 'duration' }, now)).toBe('2h');
  expect(labelOf({ text: '1500ms', kind: 'duration' }, now)).toBe('1500ms');
  expect(labelOf({ text: '90m', kind: 'duration' }, now)).toBe('1h');
  expect(labelOf({ text: 'alpha', kind: 'plain' }, now)).toBe('alpha');
});

test('status words carry a tone', () => {
  expect(toneOf('error')).toBe('bad');
  expect(toneOf('Deprecated')).toBe('warn');
  expect(toneOf('up to date')).toBe('good');
  expect(toneOf('acme')).toBe('dim');
});

test('a printed line is split into values by kind', () => {
  const m = line('* main 9322ff2 [origin/main: ahead 26] Follow moved folders');
  expect(m.current).toBe(true);
  expect(m.values.filter((v) => v.kind !== 'plain')).toEqual([
    { text: '9322ff2', kind: 'commit' },
    { text: '[origin/main: ahead 26]', kind: 'ref' },
  ]);
  expect(m.values.map((v) => v.text).join('')).toBe('main 9322ff2 [origin/main: ahead 26] Follow moved folders');
  const kinds = (l: string) => line(l).values.filter((v) => v.kind !== 'plain').map((v) => `${v.kind}:${v.text}`);
  expect(kinds('error: failed to push 3 refs to https://github.com/a/b')).toEqual(['status:error', 'status:failed', 'number:3', 'url:https://github.com/a/b']);
  expect(kinds('warning: see src/lib/x.ts and "quoted"')).toEqual(['status:warning', 'file:src/lib/x.ts', 'quote:"quoted"']);
  expect(kinds('Tests passed, working tree clean')).toEqual(['status:passed', 'status:clean']);
  expect(kinds('8.0K\tdocs  1.2GB  45%  300ms')).toEqual(['number:8.0K', 'number:1.2GB', 'number:45%', 'duration:300ms']);
  expect(kinds('worktree at /Users/sam/code/alpha-wt on 0.0.0.0:5432->5432/tcp')).toEqual(['folder:/Users/sam/code/alpha-wt', 'number:0.0.0.0', 'number:5432', 'number:5432']);
  expect(kinds('built 2026-12-15T10:30:00Z')).toEqual(['time:2026-12-15T10:30:00Z']);
  expect(line('  plain words only').current).toBe(false);
});
