// @ts-nocheck
import { expect, test } from 'bun:test';
import { markdownHtml } from './markdown';

const url = (p: string) => `asset://${p}`;

test('markdown renders with tables, and relative images load from the file folder', () => {
  const html = markdownHtml('# Title\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n![shot](./img/a.png) ![logo](https://x.dev/l.png) ![top](../b.png)', '/p/alpha/docs', url);
  expect(html).toContain('<h1>Title</h1>');
  expect(html).toContain('<table>');
  expect(html).toContain('src="asset:///p/alpha/docs/img/a.png"');
  expect(html).toContain('src="https://x.dev/l.png"');
  expect(html).toContain('src="asset:///p/alpha/b.png"');
});

test('mdx imports and exports are left out, the prose stays', () => {
  const html = markdownHtml("import Card from './Card'\nexport const meta = { a: 1 }\n\n# Hello\n\nSome text.", '/p', url);
  expect(html).not.toContain('import Card');
  expect(html).not.toContain('export const');
  expect(html).toContain('<h1>Hello</h1>');
});

test('import lines inside a code block are kept', () => {
  expect(markdownHtml("```js\nimport x from 'y'\n```", '/p', url)).toContain('import x from');
});
