import { singleQuoted } from './format';
import { base } from './paths';

export function agentCommand(cmd: string) {
  const find = cmd.match(/^FIND\s+(.+)$/)?.[1].trim();
  const open = cmd.match(/^OPEN\s+(\/.+)$/)?.[1].trim();
  return { find, open };
}

export const pathText = (path: string) => `${singleQuoted(path)} `;

export const handoffText = (pick: { key: string; name: string; file: string }, from: string) =>
  pick.key === 'path' ? pathText(from) : `read the "${pick.name.replaceAll('"', "'")}" session from ${base(from)}: ${pick.file} `;

export const requestKey = (folder: string, request: string) => `${folder} :: ${request.toLowerCase().replace(/[^\p{L}\p{N}#@./:~-]+/gu, ' ').trim()}`;
