// @ts-nocheck
import { expect, test } from 'bun:test';
import { ago, bytes, droppedText, shellPath } from './format';

test('a drop from another app types its paths, or else its link or text', () => {
  expect(droppedText(['/Users/sam/a.png', '/Users/sam/My Files'], 'https://x', 'x')).toBe('/Users/sam/a.png /Users/sam/My\\ Files ');
  expect(droppedText([], '# comment\r\nhttps://example.com/cat.png\r\n', 'cat')).toBe('https://example.com/cat.png');
  expect(droppedText([], '', '# a heading\nsome selected words')).toBe('# a heading\nsome selected words');
  expect(droppedText([], '', '  ')).toBe('');
});

test('a dropped path is escaped the way a shell reads it back', () => {
  expect(shellPath('/Users/sam/Projects/alpha/banner.png')).toBe('/Users/sam/Projects/alpha/banner.png');
  expect(shellPath('/Users/sam/My Files/shot (2).png')).toBe('/Users/sam/My\\ Files/shot\\ \\(2\\).png');
  expect(shellPath("/tmp/it's&$x.png")).toBe("/tmp/it\\'s\\&\\$x.png");
});

test('ago says how long since, in the largest unit that fits', () => {
  const now = Date.UTC(2026, 5, 15, 12);
  expect(ago(now - 5_000, now)).toBe('just now');
  expect(ago(now + 5_000, now)).toBe('just now');
  expect(ago(now - 5 * 60_000, now)).toBe('5m ago');
  expect(ago(now - 3 * 3_600_000, now)).toBe('3h ago');
  expect(ago(now - 30 * 3_600_000, now)).toBe('yesterday');
  expect(ago(now - 10 * 86_400_000, now)).not.toContain('ago');
});

test('bytes reads as B, KB or MB', () => {
  expect(bytes(512)).toBe('512 B');
  expect(bytes(2048)).toBe('2 KB');
  expect(bytes(3 * 1048576 + 104858)).toBe('3.1 MB');
});
