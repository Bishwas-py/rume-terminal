// @ts-nocheck
import { expect, test } from 'bun:test';
import { activityText, ago, bytes, dayLabel, droppedText, duration, shellPath, singleQuoted, timeOfDay } from './format';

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

test('a duration shows its largest whole unit, and can stop at hours', () => {
  expect(duration(59)).toBe('59s');
  expect(duration(60)).toBe('1m');
  expect(duration(3599)).toBe('59m');
  expect(duration(3600)).toBe('1h');
  expect(duration(86400)).toBe('1d');
  expect(duration(86400, 'h')).toBe('24h');
});

test('log entries group by today, yesterday, then the date', () => {
  const now = Date.UTC(2026, 11, 15, 10, 30);
  expect(dayLabel(now - 60_000, now)).toBe('today');
  expect(dayLabel(now - 86400000, now)).toBe('yesterday');
  expect(dayLabel(now - 5 * 86400000, now)).toMatch(/10/);
  expect(timeOfDay(now)).toMatch(/^\d\d:\d\d$/);
});

test('a folder says it waits on you, runs, or when it was last used', () => {
  const now = Date.UTC(2026, 11, 15, 10, 30);
  expect(activityText({ state: 'waiting', at: now }, now)).toBe('waiting on you');
  expect(activityText({ state: 'running', at: now }, now)).toBe('running');
  expect(activityText({ state: 'idle', at: now - 600_000 }, now)).toBe('10m ago');
  expect(activityText({ at: 0 }, now)).toBe('');
});

test('a path goes to a shell as is when safe, else in single quotes', () => {
  expect(singleQuoted('/Users/sam/code/alpha')).toBe('/Users/sam/code/alpha');
  expect(singleQuoted('/Users/sam/My Files')).toBe("'/Users/sam/My Files'");
  expect(singleQuoted("/tmp/it's")).toBe(`'/tmp/it'\\''s'`);
});
