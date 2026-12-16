// @ts-nocheck
import { expect, test } from 'bun:test';
import { doItem, fileItem, footerHints, matchingScopes, placeholderFor, scopeFromPrefix, scopeHint, typedScope } from './search-scopes';

test('typing # lists the scopes that start with what follows, plural or not', () => {
  expect(typedScope('#co')).toBe('co');
  expect(typedScope('#')).toBe('');
  expect(typedScope('#co x')).toBeUndefined();
  expect(matchingScopes('co')).toEqual(['command']);
  expect(matchingScopes('')).toEqual(['project', 'command', 'file', 'settings', 'qq']);
  expect(matchingScopes('files')).toEqual(['file']);
  expect(matchingScopes(undefined)).toEqual([]);
});

test('#scope then a space narrows to that scope and keeps the rest', () => {
  expect(scopeFromPrefix('#commands kill port 3000')).toEqual({ scope: 'command', rest: 'kill port 3000' });
  expect(scopeFromPrefix('#QQ why')).toEqual({ scope: 'qq', rest: 'why' });
  expect(scopeFromPrefix('#nope x')).toBeNull();
  expect(scopeFromPrefix('push')).toBeNull();
});

test('a suggestion to switch scope says what that scope does', () => {
  expect(doItem('settings', 'bigger text', 'tail')).toEqual({ kind: 'do', title: '#settings bigger text', sub: 'this changes how Rume looks or works. tail', folder: '' });
  expect(doItem('command', 'push', 'tail').sub).toBe('this asks for something to be done. tail');
});

test('a printed file path becomes a file result under the folder', () => {
  expect(fileItem('./src/a.ts', '/p')).toEqual({ kind: 'file', title: 'a.ts', sub: './src/a.ts', folder: '/p', path: '/p/src/a.ts' });
  expect(fileItem('/tmp/b.md', '/p').path).toBe('/tmp/b.md');
});

test('the field and the footer say what Enter does in each scope', () => {
  expect(placeholderFor('qq', false)).toBe('quick question, about what you are doing or anything else');
  expect(placeholderFor('settings', false)).toBe('change settings in plain words');
  expect(placeholderFor('command', false)).toBe('say what to do, like: clone github.com/you/repo');
  expect(placeholderFor('file', false)).toBe('search files');
  expect(placeholderFor(null, false)).toContain('A question goes to qq');
  expect(placeholderFor(null, true)).not.toContain('qq');
  expect(footerHints('command', true, false, 'claude')).toEqual(['⌫ to leave command', 'Enter does it']);
  expect(footerHints('file', false, false, 'claude')).toEqual(['only files, ⌫ to widen', 'Enter opens, a question goes to qq']);
  expect(footerHints('qq', true, false, 'claude')[1]).toBe('Enter asks claude');
  expect(footerHints(null, false, true, '')).toEqual(['#project #command #file #settings', 'Enter opens']);
  expect(scopeHint('project', 'Mac')).toBe('every project on this Mac, ⏎ adds it');
  expect(scopeHint('file', 'Mac')).toBe('only files');
});
