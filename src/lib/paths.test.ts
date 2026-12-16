// @ts-nocheck
import { expect, test } from 'bun:test';
import { base, inside, isAbs, joinRelative, ownerOf, parentOf, projectAt, promptLabel, relativeTo, slash, tilde, untilde, within } from './paths';

test('paths read the same with either slash', () => {
  expect(slash('c:\\Users\\me\\kit')).toBe('C:/Users/me/kit');
  expect(slash('\\\\?\\C:\\Users\\me')).toBe('C:/Users/me');
  expect(slash('\\\\?\\UNC\\server\\share\\kit')).toBe('//server/share/kit');
  expect(base('C:/Users/me/kit/')).toBe('kit');
  expect(base('C:\\Users\\me\\kit')).toBe('kit');
  expect(base('/')).toBe('/');
  expect(isAbs('C:/x')).toBe(true);
  expect(isAbs('/x')).toBe(true);
  expect(isAbs('src/x')).toBe(false);
  expect(within('C:/Users/me/kit/src', 'C:/Users/me/kit')).toBe(true);
  expect(within('C:/Users/me/kitchen', 'C:/Users/me/kit')).toBe(false);
  expect(tilde('C:/Users/me', 'C:/Users/me/kit')).toBe('~/kit');
  expect(tilde('/Users/me', '/Users/meg/x')).toBe('/Users/meg/x');
  expect(tilde('', '/Users/me/x')).toBe('/Users/me/x');
});

test('a printed ~/ path opens from the home folder, other paths stay as printed', () => {
  expect(untilde('/Users/sam', '~/code/a.md')).toBe('/Users/sam/code/a.md');
  expect(untilde('/Users/sam', '~sam/a.md')).toBe('~sam/a.md');
  expect(untilde('/Users/sam', '/tmp/~/a.md')).toBe('/tmp/~/a.md');
});

test('a folder belongs to the most specific project it sits inside, by whole folder names', () => {
  const projects = ['/Users/sam/Projects/alpha', '/Users/sam/Projects/beta', '/Users/sam/Projects/alpha/tools/gamma'];
  expect(projectAt('/Users/sam/Projects/beta', projects)).toBe('/Users/sam/Projects/beta');
  expect(projectAt('/Users/sam/Projects/beta/src/lib', projects)).toBe('/Users/sam/Projects/beta');
  expect(projectAt('/Users/sam/Projects/alpha/tools/gamma/x', projects)).toBe('/Users/sam/Projects/alpha/tools/gamma');
  expect(projectAt('/Users/sam/Projects/alpha-old', projects)).toBeUndefined();
  expect(projectAt('/tmp', projects)).toBeUndefined();
  expect(inside('/p/alpha', '/p/alpha')).toBe(true);
  expect(inside('/p/alpha/src', '/p/alpha')).toBe(true);
  expect(inside('/p/alpha-old', '/p/alpha')).toBe(false);
});

test('a file opens under the deepest folder that holds it, never the folder of the same name', () => {
  const folders = ['/p/alpha', '/p/alpha/docs', '/p/beta'];
  expect(ownerOf('/p/alpha/docs/a.md', folders)).toBe('/p/alpha/docs');
  expect(ownerOf('/p/alpha/a.md', folders)).toBe('/p/alpha');
  expect(ownerOf('/p/alpha', folders)).toBeUndefined();
  expect(ownerOf('/p/alpha-old/a.md', folders)).toBeUndefined();
});

test('a path shows relative to its folder when inside it', () => {
  expect(relativeTo('/p/alpha/src/a.ts', '/p/alpha')).toBe('src/a.ts');
  expect(relativeTo('/p/beta/a.ts', '/p/alpha')).toBe('/p/beta/a.ts');
  expect(joinRelative('/p/alpha', './src/a.ts')).toBe('/p/alpha/src/a.ts');
  expect(joinRelative('/p/alpha', 'src/a.ts')).toBe('/p/alpha/src/a.ts');
  expect(parentOf('/Users/sam/code/alpha', 'alpha')).toBe('/Users/sam/code');
});

test('the prompt row names the project, a subfolder under it, or a ~ path outside it', () => {
  expect(promptLabel('/Users/sam/code/alpha', '/Users/sam/code/alpha', '/Users/sam')).toBe('alpha');
  expect(promptLabel('/Users/sam/code/alpha/src/lib', '/Users/sam/code/alpha', '/Users/sam')).toBe('alpha/src/lib');
  expect(promptLabel('/Users/sam/code/alpha-old', '/Users/sam/code/alpha', '/Users/sam')).toBe('~/code/alpha-old');
  expect(promptLabel('/tmp', '/Users/sam/code/alpha', '/Users/sam')).toBe('/tmp');
});
