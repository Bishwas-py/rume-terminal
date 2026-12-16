// @ts-nocheck
import { expect, test } from 'bun:test';
import { imageFiles } from './images';

test('only images are kept from pasted or dropped files', () => {
  const files = [{ type: 'image/png', name: 'a' }, { type: 'application/pdf', name: 'b' }, { type: 'image/jpeg', name: 'c' }];
  expect(imageFiles(files).map((f) => f.name)).toEqual(['a', 'c']);
});
