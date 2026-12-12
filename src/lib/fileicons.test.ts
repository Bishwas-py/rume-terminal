// @ts-nocheck
import { expect, test } from 'bun:test';
import { fileKind } from './fileicons';

test('files get a kind and a color from their name', () => {
  expect(fileKind('Cargo.toml')).toEqual({ kind: 'config', color: '#b98a5e' });
  expect(fileKind('lib.rs').kind).toBe('code');
  expect(fileKind('Search.svelte').kind).toBe('code');
  expect(fileKind('package.json').kind).toBe('data');
  expect(fileKind('README.md').kind).toBe('text');
  expect(fileKind('icon.PNG').kind).toBe('image');
  expect(fileKind('install.sh').kind).toBe('script');
  expect(fileKind('Cargo.lock').kind).toBe('lock');
  expect(fileKind('Dockerfile').kind).toBe('config');
  expect(fileKind('.env').kind).toBe('config');
  expect(fileKind('notes')).toEqual({ kind: 'file', color: '' });
});

test('the same language always gets the same color', () => {
  expect(fileKind('a.ts').color).toBe(fileKind('b.tsx').color);
  expect(fileKind('a.html').color).not.toBe(fileKind('a.css').color);
});
