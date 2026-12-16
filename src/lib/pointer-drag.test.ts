// @ts-nocheck
import { expect, test } from 'bun:test';
import { clampSize, dragToResize } from './pointer-drag';

test('a dragged size stays between its limits', () => {
  expect(clampSize(120, 180, 640)).toBe(180);
  expect(clampSize(900, 180, 640)).toBe(640);
  expect(clampSize(300, 180, 640)).toBe(300);
});

test('a resize drag marks the page while it runs and lets go on pointer up', () => {
  const before = { add: globalThis.addEventListener, remove: globalThis.removeEventListener, document: globalThis.document };
  const listeners = {};
  const classes = new Set();
  globalThis.addEventListener = (t, f) => (listeners[t] = f);
  globalThis.removeEventListener = (t) => delete listeners[t];
  globalThis.document = { body: { classList: { add: (...c) => c.forEach((x) => classes.add(x)), remove: (...c) => c.forEach((x) => classes.delete(x)) } } };
  try {
    const moves = [];
    let done = 0;
    dragToResize(true, (m) => moves.push(m.clientY), () => done++);
    expect([...classes]).toEqual(['resizing', 'rows']);
    listeners.pointermove({ clientY: 5 });
    listeners.pointerup();
    expect(moves).toEqual([5]);
    expect(done).toBe(1);
    expect(classes.size).toBe(0);
    expect(Object.keys(listeners)).toEqual([]);
  } finally {
    globalThis.addEventListener = before.add;
    globalThis.removeEventListener = before.remove;
    globalThis.document = before.document;
  }
});
