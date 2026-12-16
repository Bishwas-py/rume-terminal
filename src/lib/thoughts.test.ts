// @ts-nocheck
import { expect, test } from 'bun:test';
import { carryEntry, droppedEntry, dragPieces, dragText, ENTRY, imagesOf, segments } from './thoughts';

const entry = (text, images) => ({ text, folder: '/p', at: 0, ...(images ? { images } : {}) });

test('an entry keeps its images, including the single image older logs saved', () => {
  expect(imagesOf(entry('x', ['/a.png']))).toEqual(['/a.png']);
  expect(imagesOf({ text: 'x', folder: '', at: 0, image: '/old.png' })).toEqual(['/old.png']);
  expect(imagesOf(entry('x'))).toEqual([]);
});

test('images sit where their marks are, or first when the text has no marks', () => {
  expect(segments(entry('see [image 1] and [image 2]', ['/a.png', '/b.png']))).toEqual([
    { text: 'see ' }, { image: '/a.png', n: 1 }, { text: ' and ' }, { image: '/b.png', n: 2 },
  ]);
  expect(segments(entry('look [image 3]', ['/a.png']))).toEqual([{ text: 'look ' }]);
  expect(segments(entry('no marks', ['/a.png']))).toEqual([{ image: '/a.png', n: 1 }, { text: 'no marks' }]);
});

test('a dragged entry types its words with image paths, spaces escaped', () => {
  const e = entry('fix  this\n[image 1]', ['/Users/sam/My Shots/a.png']);
  expect(dragText(e)).toBe('fix this /Users/sam/My\\ Shots/a.png');
  expect(dragPieces(e)).toEqual(['fix this ', '/Users/sam/My\\ Shots/a.png']);
});

test('a dragged entry carries its pieces and reads back on the drop', () => {
  const data = {};
  const dt = { setData: (k, v) => (data[k] = v), getData: (k) => data[k] ?? '' };
  carryEntry(dt, entry('hello'));
  expect(data['text/plain']).toBe('hello');
  expect(droppedEntry(dt)).toEqual(['hello']);
  expect(droppedEntry({ getData: () => '' })).toBeNull();
  expect(data[ENTRY]).toBe('["hello"]');
});
