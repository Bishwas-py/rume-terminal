// @ts-nocheck
import { expect, test } from 'bun:test';
import { changedLines, countChanges } from './diff';

const DIFF = `diff --git a/x.ts b/x.ts
index 1..2 100644
--- a/x.ts
+++ b/x.ts
@@ -1,2 +1,2 @@
-old
+new
+more
 same
`;

test('a git diff loses its file headers and blank lines, and counts what changed', () => {
  const lines = changedLines(DIFF);
  expect(lines).toEqual(['@@ -1,2 +1,2 @@', '-old', '+new', '+more', ' same']);
  expect(countChanges(lines)).toEqual({ added: 2, removed: 1 });
  expect(changedLines(null)).toEqual([]);
  expect(changedLines(undefined)).toEqual([]);
});
