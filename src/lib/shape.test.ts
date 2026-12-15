// @ts-nocheck
import { expect, test } from 'bun:test';
import { shape, marks, opensFiles, prose, seenLinks, wordAt } from './shape';

test('the word under the pointer is found, punctuation left out', () => {
  expect(wordAt("project's folder, ends the old tab", 12)).toEqual({ text: 'folder', start: 10 });
  expect(wordAt("project's folder, ends", 3)).toEqual({ text: "project's", start: 0 });
  expect(wordAt('run claude --resume now', 13)).toEqual({ text: 'resume', start: 13 });
  expect(wordAt('a  b', 2)).toBeNull();
  expect(wordAt('short', 40)).toBeNull();
});

test('answers split into paragraphs, code blocks, inline code and bold', () => {
  const b = prose('Most likely **+page.svelte**, see `src/routes/+page.svelte`.\n\nRun this:\n```\nopen src/routes/+page.svelte\n```');
  expect(b).toEqual([
    { kind: 'para', segs: [{ text: 'Most likely ' }, { text: '+page.svelte', tag: 'bold' }, { text: ', see ' }, { text: 'src/routes/+page.svelte', tag: 'code' }, { text: '.' }] },
    { kind: 'para', segs: [{ text: 'Run this:' }] },
    { kind: 'code', text: 'open src/routes/+page.svelte' },
  ]);
  expect(prose('```bash\nls -la\npwd\n```')).toEqual([{ kind: 'code', text: 'ls -la\npwd' }]);
  expect(prose('plain answer')).toEqual([{ kind: 'para', segs: [{ text: 'plain answer' }] }]);
  expect(prose('line one\nline two')).toEqual([{ kind: 'para', segs: [{ text: 'line one\nline two' }] }]);
  expect(prose('It is `/p/alpha-\nbeta/dist`. Done')).toEqual([{ kind: 'para', segs: [{ text: 'It is ' }, { text: '/p/alpha-beta/dist', tag: 'code' }, { text: '. Done' }] }]);
});

test('output lines are marked by token type', () => {
  const m = marks('* main 9322ff2 [origin/main: ahead 26] Follow moved folders');
  expect(m.current).toBe(true);
  expect(m.segs.filter((s) => s.tag)).toEqual([
    { text: '9322ff2', tag: 'id' },
    { text: '[origin/main: ahead 26]', tag: 'chip' },
  ]);
  expect(m.segs.map((s) => s.text).join('')).toBe('main 9322ff2 [origin/main: ahead 26] Follow moved folders');
  const tags = (l: string) => marks(l).segs.filter((s) => s.tag).map((s) => `${s.tag}:${s.text}`);
  expect(tags('error: failed to push 3 refs to https://github.com/a/b')).toEqual(['bad:error', 'bad:failed', 'num:3', 'url:https://github.com/a/b']);
  expect(tags('warning: see src/lib/x.ts and "quoted"')).toEqual(['warn:warning', 'path:src/lib/x.ts', 'str:"quoted"']);
  expect(tags('Tests passed, working tree clean')).toEqual(['good:passed', 'good:clean']);
  expect(tags('8.0K\tdocs  1.2GB  45%  300ms')).toEqual(['num:8.0K', 'num:1.2GB', 'num:45%', 'num:300ms']);
  expect(marks('  plain words only').current).toBe(false);
});

test('links shown in the terminal come out newest last, once each', () => {
  const screen = 'Local: http://localhost:3000/\nsee file:///Users/me/work/out/a.pdf\nold http://localhost:3000/ again\nwrote /Users/me/work/out/b.txt.\nplain words';
  expect(seenLinks(screen)).toEqual(['file:///Users/me/work/out/a.pdf', 'http://localhost:3000/', '/Users/me/work/out/b.txt']);
  expect(seenLinks('nothing here')).toEqual([]);
});

test('open style requests with found files open them', () => {
  expect(opensFiles('open me readme')).toBe(true);
  expect(opensFiles('show the package json')).toBe(true);
  expect(opensFiles('edit config')).toBe(true);
  expect(opensFiles('find large files')).toBe(false);
  expect(opensFiles('which branch am i on')).toBe(false);
});

test('lines led by an id become id and text pairs', () => {
  const s = shape('fbd9ed2 Keep typing focus\n02d2023 Keep the badge together\n71f4d93 Answer common questions');
  expect(s).toEqual({ kind: 'pairs', rows: [['fbd9ed2', 'Keep typing focus'], ['02d2023', 'Keep the badge together'], ['71f4d93', 'Answer common questions']] });
  expect(shape('1. install\n2. build\n3. ship').kind).toBe('pairs');
});

test('key value lines become pairs', () => {
  const s = shape('Name: rume\nVersion: 0.1.0\nLicense: MIT');
  expect(s).toEqual({ kind: 'pairs', rows: [['Name', 'rume'], ['Version', '0.1.0'], ['License', 'MIT']] });
});

test('column aligned output becomes a table with its header', () => {
  const s = shape('CONTAINER ID   IMAGE      STATUS\nab12           postgres   Up 2 hours\ncd34           redis      Exited (0)');
  expect(s).toEqual({ kind: 'table', head: ['CONTAINER ID', 'IMAGE', 'STATUS'], rows: [['ab12', 'postgres', 'Up 2 hours'], ['cd34', 'redis', 'Exited (0)']] });
});

test('a list of paths becomes files', () => {
  expect(shape('./README.md\nsrc/lib/Reader.svelte\npackage.json')).toEqual({ kind: 'paths', items: ['./README.md', 'src/lib/Reader.svelte', 'package.json'] });
});

test('json is pretty printed', () => {
  expect(shape('{"a":1,"b":[2]}')).toEqual({ kind: 'json', text: '{\n  "a": 1,\n  "b": [\n    2\n  ]\n}' });
});

test('prose and single lines stay text', () => {
  expect(shape('On branch main\nnothing to commit, working tree clean').kind).toBe('text');
  expect(shape('v20.11.0').kind).toBe('text');
  expect(shape('').kind).toBe('text');
});
