// @ts-nocheck
import { expect, test } from 'bun:test';
import { fromAnswer, fromJson, fromText, opensFiles, runView, seenLinks, wordAt } from './shape';

const plain = (text: string) => ({ text, kind: 'plain' });

test('the word under the pointer is found, punctuation left out', () => {
  expect(wordAt("project's folder, ends the old tab", 12)).toEqual({ text: 'folder', start: 10 });
  expect(wordAt("project's folder, ends", 3)).toEqual({ text: "project's", start: 0 });
  expect(wordAt('run claude --resume now', 13)).toEqual({ text: 'resume', start: 13 });
  expect(wordAt('a  b', 2)).toBeNull();
  expect(wordAt('short', 40)).toBeNull();
});

test('answers split into prose and code blocks, with inline code and bold', () => {
  expect(fromAnswer('Most likely **+page.svelte**, see `src/routes/+page.svelte`.\n\nRun this:\n```\nopen src/routes/+page.svelte\n```')).toEqual([
    { type: 'prose', paras: [[{ text: 'Most likely ' }, { text: '+page.svelte', tag: 'bold' }, { text: ', see ' }, { text: 'src/routes/+page.svelte', tag: 'code' }, { text: '.' }], [{ text: 'Run this:' }]] },
    { type: 'code', text: 'open src/routes/+page.svelte' },
  ]);
  expect(fromAnswer('```bash\nls -la\npwd\n```')).toEqual([{ type: 'code', text: 'ls -la\npwd' }]);
  expect(fromAnswer('plain answer')).toEqual([{ type: 'prose', paras: [[{ text: 'plain answer' }]] }]);
  expect(fromAnswer('line one\nline two')).toEqual([{ type: 'prose', paras: [[{ text: 'line one\nline two' }]] }]);
  expect(fromAnswer('It is `/p/alpha-\nbeta/dist`. Done')).toEqual([{ type: 'prose', paras: [[{ text: 'It is ' }, { text: '/p/alpha-beta/dist', tag: 'code' }, { text: '. Done' }]] }]);
  expect(fromAnswer('one\n\n```\nx\n```\n\ntwo')).toEqual([{ type: 'prose', paras: [[{ text: 'one' }]] }, { type: 'code', text: 'x' }, { type: 'prose', paras: [[{ text: 'two' }]] }]);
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

test('lines led by an id become a table of id and text', () => {
  expect(fromText('fbd9ed2 Keep typing focus\n02d2023 Keep the badge together')).toEqual([{
    type: 'table',
    columns: [{ name: '', kind: 'commit' }, { name: '', kind: 'plain' }],
    rows: [[{ text: 'fbd9ed2', kind: 'commit' }, plain('Keep typing focus')], [{ text: '02d2023', kind: 'commit' }, plain('Keep the badge together')]],
  }]);
  expect(fromText('1. install\n2) build\n3 ship')).toEqual([{
    type: 'table',
    columns: [{ name: '', kind: 'number' }, { name: '', kind: 'plain' }],
    rows: [[{ text: '1.', kind: 'number' }, plain('install')], [{ text: '2)', kind: 'number' }, plain('build')], [{ text: '3', kind: 'number' }, plain('ship')]],
  }]);
});

test('key value lines become a record', () => {
  expect(fromText('Name: acme\nVersion: 0.1.0\nHome: /Users/sam/code/acme')).toEqual([{
    type: 'record',
    fields: [{ name: 'Name', value: plain('acme') }, { name: 'Version', value: { text: '0.1.0', kind: 'number' } }, { name: 'Home', value: { text: '/Users/sam/code/acme', kind: 'folder' } }],
  }]);
});

test('column aligned output becomes a table with its header and a kind per column', () => {
  expect(fromText('ID        IMAGE      STATUS\n3f2a9c1b  alpha:1    Up 2 hours\n9b8c7d6e  beta:2     Exited (0)')).toEqual([{
    type: 'table',
    columns: [{ name: 'ID', kind: 'commit' }, { name: 'IMAGE', kind: 'plain' }, { name: 'STATUS', kind: 'plain' }],
    rows: [
      [{ text: '3f2a9c1b', kind: 'commit' }, plain('alpha:1'), plain('Up 2 hours')],
      [{ text: '9b8c7d6e', kind: 'commit' }, plain('beta:2'), plain('Exited (0)')],
    ],
  }]);
  expect(fromText('alpha  12\nbeta   7')).toEqual([{
    type: 'table',
    columns: [{ name: '', kind: 'plain' }, { name: '', kind: 'number' }],
    rows: [[plain('alpha'), { text: '12', kind: 'number' }], [plain('beta'), { text: '7', kind: 'number' }]],
  }]);
});

test('a list of paths becomes a list of files and folders', () => {
  expect(fromText('./README.md\nsrc/lib/\n/Users/sam/code/beta')).toEqual([{
    type: 'list',
    items: [{ text: './README.md', kind: 'file' }, { text: 'src/lib/', kind: 'folder' }, { text: '/Users/sam/code/beta', kind: 'folder' }],
  }]);
});

test('other text stays lines, blank lines dropped', () => {
  expect(fromText('On branch main\n\n  nothing to commit, working tree clean\n')).toEqual([{ type: 'list', items: [plain('On branch main'), plain('  nothing to commit, working tree clean')] }]);
  expect(fromText('v20.11.0')).toEqual([{ type: 'list', items: [plain('v20.11.0')] }]);
  expect(fromText('  ')).toEqual([]);
});

test('json arrays of objects become tables over the union of their keys', () => {
  expect(fromJson([{ name: 'alpha', size: 3, at: '2026-12-15T10:00:00Z' }, { name: 'beta', size: 5, home: '/Users/sam/code/beta', tags: ['x'] }])).toEqual([{
    type: 'table',
    columns: [{ name: 'name', kind: 'plain' }, { name: 'size', kind: 'number' }, { name: 'at', kind: 'time' }, { name: 'home', kind: 'folder' }, { name: 'tags', kind: 'plain' }],
    rows: [
      [plain('alpha'), { text: '3', kind: 'number' }, { text: '2026-12-15T10:00:00Z', kind: 'time' }, plain(''), plain('')],
      [plain('beta'), { text: '5', kind: 'number' }, plain(''), { text: '/Users/sam/code/beta', kind: 'folder' }, plain('["x"]')],
    ],
  }]);
});

test('json objects become records and nested values fold into child blocks', () => {
  expect(fromJson({ name: 'acme', ok: true, owner: { login: 'sam' }, files: ['a.ts', 'b.ts'], none: null, empty: [] })).toEqual([
    { type: 'record', fields: [{ name: 'name', value: plain('acme') }, { name: 'ok', value: plain('true') }, { name: 'none', value: plain('') }, { name: 'empty', value: plain('[]') }] },
    { type: 'section', title: 'owner', folded: true, blocks: [{ type: 'record', fields: [{ name: 'login', value: plain('sam') }] }] },
    { type: 'section', title: 'files', folded: true, blocks: [{ type: 'list', items: [{ text: 'a.ts', kind: 'file' }, { text: 'b.ts', kind: 'file' }] }] },
  ]);
  expect(fromJson(42)).toEqual([{ type: 'list', items: [{ text: '42', kind: 'number' }] }]);
  expect(fromJson([1, { a: 1 }])).toEqual([{ type: 'list', items: [{ text: '1', kind: 'number' }, plain('{"a":1}')] }]);
});

test('printed json and json lines go through the json reader', () => {
  expect(fromText('{"a":1,"b":[2]}')).toEqual(fromJson({ a: 1, b: [2] }));
  expect(fromText('{"name":"alpha"}\n{"name":"beta"}\n')).toEqual(fromJson([{ name: 'alpha' }, { name: 'beta' }]));
  expect(fromText('{not json}')).toEqual([{ type: 'list', items: [plain('{not json}')] }]);
});

test('a run shows a note for its state and a section per step', () => {
  expect(runView({ cmd: 'x', status: 'done', text: 'v1' })).toEqual(fromText('v1'));
  expect(runView({ cmd: 'x', status: 'done', text: '' })).toEqual([{ type: 'note', tone: 'dim', text: 'done, nothing printed' }]);
  expect(runView({ cmd: 'x', status: 'failed', text: 'boom' })).toEqual([{ type: 'note', tone: 'bad', text: "that didn't work, here is what it said" }, ...fromText('boom')]);
  expect(runView({ cmd: 'x', status: 'failed', text: '' })).toEqual([{ type: 'note', tone: 'bad', text: "that didn't work" }]);
  expect(runView({ cmd: 'x', status: 'running', text: 'it keeps going' })).toEqual([{ type: 'note', tone: 'dim', text: 'it keeps going' }]);
  expect(runView({ cmd: 'x', status: 'already', text: 'started 2m ago' })).toEqual([{ type: 'note', tone: 'dim', text: 'started 2m ago' }]);
  expect(runView({ cmd: 'a && b', status: 'done', text: 'one\ntwo', steps: [{ cmd: 'a', output: 'one' }, { cmd: 'b', output: '' }] })).toEqual([
    { type: 'section', title: 'a', blocks: fromText('one') },
    { type: 'section', title: 'b', blocks: [{ type: 'note', tone: 'dim', text: 'nothing printed' }] },
  ]);
  expect(runView({ cmd: 'a', status: 'done', text: 'one', steps: [{ cmd: 'a', output: 'one' }] })).toEqual(fromText('one'));
});
