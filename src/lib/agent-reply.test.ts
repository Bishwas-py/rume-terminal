// @ts-nocheck
import { expect, test } from 'bun:test';
import { agentCommand, handoffText, pathText, requestKey } from './agent-reply';

test('an agent answer can ask to search, to open a folder, or give a command', () => {
  expect(agentCommand('FIND  readme ')).toEqual({ find: 'readme', open: undefined });
  expect(agentCommand('OPEN /Users/sam/code/alpha')).toEqual({ find: undefined, open: '/Users/sam/code/alpha' });
  expect(agentCommand('OPEN relative/path')).toEqual({ find: undefined, open: undefined });
  expect(agentCommand('git push')).toEqual({ find: undefined, open: undefined });
});

test('a handed over session is typed as its path or as a line asking to read it', () => {
  expect(pathText('/p/My Files')).toBe("'/p/My Files' ");
  expect(handoffText({ key: 'path', name: '/p/alpha', file: '/p/alpha' }, '/p/alpha')).toBe('/p/alpha ');
  expect(handoffText({ key: 's1', name: 'fix "login"', file: '/s/1.jsonl' }, '/p/alpha')).toBe(`read the "fix 'login'" session from alpha: /s/1.jsonl `);
});

test('the same request in the same folder is one key, whatever its case and punctuation', () => {
  expect(requestKey('/p', 'Kill   port 3000!')).toBe('/p :: kill port 3000');
  expect(requestKey('/p', 'öffne #12 ~/a.md')).toBe('/p :: öffne #12 ~/a.md');
});
