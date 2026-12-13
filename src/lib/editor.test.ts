// @ts-nocheck
import { expect, test } from 'bun:test';
import { EditorState, Text } from '@codemirror/state';
import { indentUnitFor, nextMatch } from './editor';

const at = (doc: string, from: number, to = from) => EditorState.create({ doc, selection: { anchor: from, head: to } });

test('find goes forward from the selection, ignores case, and wraps around', () => {
  const doc = 'Alpha beta ALPHA gamma alpha';
  expect(nextMatch(at(doc, 0), 'alpha', false)).toEqual({ from: 0, to: 5 });
  expect(nextMatch(at(doc, 0, 5), 'alpha', false)).toEqual({ from: 11, to: 16 });
  expect(nextMatch(at(doc, 23, 28), 'alpha', false)).toEqual({ from: 0, to: 5 });
});

test('find goes backward before the selection and wraps to the end', () => {
  const doc = 'Alpha beta ALPHA gamma alpha';
  expect(nextMatch(at(doc, 11, 16), 'alpha', true)).toEqual({ from: 0, to: 5 });
  expect(nextMatch(at(doc, 0, 5), 'alpha', true)).toEqual({ from: 23, to: 28 });
});

test('find returns nothing when the text is absent or the query is empty', () => {
  expect(nextMatch(at('abc', 0), 'zzz', false)).toBeNull();
  expect(nextMatch(at('abc', 0), '', false)).toBeNull();
});

test('tab inserts a tab in files indented with tabs, two spaces otherwise', () => {
  expect(indentUnitFor(Text.of(['fn() {', '\treturn 1;', '}']))).toBe('\t');
  expect(indentUnitFor(Text.of(['fn() {', '  return 1;', '}']))).toBe('  ');
});
