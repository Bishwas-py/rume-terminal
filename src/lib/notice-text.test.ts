// @ts-nocheck
import { expect, test } from 'bun:test';
import { notificationFor } from './notice-text';

test('a desktop notification says what is ready and what a click does', () => {
  expect(notificationFor({ kind: 'open', request: 'open alpha', path: '/p/alpha' })).toEqual({ title: 'open alpha', body: 'ready to open alpha, click to open it' });
  expect(notificationFor({ kind: 'ready', later: { request: 'push', cmd: 'git push', folder: '/p', risky: false } })).toEqual({ title: 'push', body: 'ready to do, click to see it and say go' });
  const run = { id: '1', title: 'build', cmd: 'npm run build', folder: '/p', log: '/l' };
  expect(notificationFor({ kind: 'done', run: { ...run, ok: true } }).body).toBe('done, click to see the result');
  expect(notificationFor({ kind: 'done', run: { ...run, ok: false } })).toEqual({ title: 'build', body: 'it failed, click to see why' });
});
