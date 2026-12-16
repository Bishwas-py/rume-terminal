import { kindOf } from './kinds';
import type { Block, Kind, Seg, Tone, Value, View } from './view';

export type Ran = { cmd: string; status: 'done' | 'failed' | 'running' | 'already'; text: string; steps?: { cmd: string; output: string }[] };

export function seenLinks(text: string, n = 8) {
  const seen = new Set<string>();
  for (const m of text.matchAll(/\b[a-z][\w+.-]*:\/\/[^\s"'<>)]+|(?<![\w/:.~])~?\/(?:[\w@.+-]+\/)+[\w@+-][\w@.+-]*\.[A-Za-z]\w{0,7}/gi)) {
    const link = m[0].replace(/[.,;:]+$/, '');
    seen.delete(link);
    seen.add(link);
  }
  return [...seen].slice(-n);
}

export function wordAt(line: string, col: number): { text: string; start: number } | null {
  const word = /[\p{L}\p{N}]+(?:['’][\p{L}\p{N}]+)*/gu;
  for (const m of line.matchAll(word)) if (col >= m.index && col < m.index + m[0].length) return { text: m[0], start: m.index };
  return null;
}

export const opensFiles = (request: string) => /^\s*(?:please\s+)?(?:open|show|view|read|edit|display)\b/i.test(request);

const value = (text: string, kind = kindOf(text)): Value => ({ text, kind });
const note = (tone: Tone, text: string): Block => ({ type: 'note', tone, text });

const shared = (values: Value[]): Kind => {
  const kinds = new Set(values.filter((v) => v.text).map((v) => v.kind));
  return kinds.size === 1 ? [...kinds][0] : 'plain';
};

const table = (names: string[], rows: Value[][]): Block => ({
  type: 'table',
  columns: names.map((name, i) => ({ name, kind: shared(rows.map((r) => r[i] ?? value(''))) })),
  rows,
});

const nested = (v: unknown): v is object => typeof v === 'object' && v !== null && Object.keys(v).length > 0;
const scalar = (v: unknown) => (typeof v === 'object' && v !== null ? value(JSON.stringify(v), 'plain') : value(v === null || v === undefined ? '' : String(v)));
const isRecord = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v);

export function fromJson(data: unknown): View {
  if (Array.isArray(data) && data.length && data.every(isRecord)) {
    const names = [...new Set(data.flatMap(Object.keys))];
    return [table(names, data.map((row) => names.map((n) => scalar(row[n]))))];
  }
  if (Array.isArray(data)) return [{ type: 'list', items: data.map(scalar) }];
  if (!isRecord(data)) return [{ type: 'list', items: [scalar(data)] }];
  const entries = Object.entries(data);
  const flat = entries.filter(([, v]) => !nested(v));
  return [
    ...(flat.length ? [{ type: 'record', fields: flat.map(([name, v]) => ({ name, value: scalar(v) })) } as Block] : []),
    ...entries.filter(([, v]) => nested(v)).map(([title, v]): Block => ({ type: 'section', title, folded: true, blocks: fromJson(v) })),
  ];
}

function jsonIn(text: string): unknown {
  const lines = text.split('\n').filter((l) => l.trim());
  try {
    if (/^[[{]/.test(text)) return JSON.parse(text);
  } catch {
    if (lines.length < 2 || !lines.every((l) => l.trimStart().startsWith('{'))) return undefined;
    try { return lines.map((l) => JSON.parse(l)); } catch { /* not json lines */ }
  }
  return undefined;
}

const most = <T>(xs: T[], ok: (x: T) => boolean) => xs.filter(ok).length >= Math.max(2, Math.ceil(xs.length * 0.8));

export function fromText(out: string): View {
  const text = out.trim();
  const data = jsonIn(text);
  if (data !== undefined) return fromJson(data);
  const lines = out.split('\n').map((l) => l.trimEnd()).filter((l) => l.trim());
  if (!lines.length) return [];
  const list = (items: Value[]): View => [{ type: 'list', items }];
  if (lines.length < 2) return list(lines.map((l) => value(l, 'plain')));

  if (lines.every((l) => /^[~./\w@+-][\w@.+/~-]*$/.test(l.trim())) && most(lines, (l) => /[/.]/.test(l))) {
    return list(lines.map((l) => l.trim()).map((p) => value(p, kindOf(p) === 'folder' ? 'folder' : 'file')));
  }

  const kv = lines.map((l) => l.match(/^\s*([\w][\w .()/-]{0,30}?):\s+(\S.*)$/));
  if (kv.every(Boolean)) return [{ type: 'record', fields: kv.map((m) => ({ name: m![1], value: value(m![2]) })) }];

  const ids = lines.map((l) => l.match(/^\s*([0-9a-f]{7,40}|\d+[.)]?)\s+(\S.*)$/));
  if (ids.every(Boolean)) return [table(['', ''], ids.map((m) => [value(m![1], kindOf(m![1]) === 'commit' ? 'commit' : 'number'), value(m![2])]))];

  const cells = lines.map((l) => l.trim().split(/\t|\s{2,}/));
  const width = cells[0].length;
  if (width >= 2 && most(cells, (c) => c.length === width)) {
    const head = cells[0].every((c) => /[A-Z]/.test(c) && c === c.toUpperCase());
    return [table(head ? cells[0] : cells[0].map(() => ''), (head ? cells.slice(1) : cells).map((r) => r.map((c) => value(c))))];
  }
  return list(lines.map((l) => value(l, 'plain')));
}

export function fromAnswer(text: string): View {
  const view: View = [];
  text.trim().split(/```[\w-]*\n?([\s\S]*?)```/).forEach((part, i) => {
    if (i % 2) return void (part.trim() && view.push({ type: 'code', text: part.replace(/\n$/, '') }));
    const paras = part.split(/\n\s*\n/).map((p) => p.trim()).filter(Boolean).map((para): Seg[] =>
      para.split(/(`[^`]+`|\*\*[^*\n]+\*\*)/).filter(Boolean).map((s) =>
        s.startsWith('`') ? { text: s.slice(1, -1).replace(/\n\s*/g, ''), tag: 'code' } : s.startsWith('**') ? { text: s.slice(2, -2), tag: 'bold' } : { text: s }));
    if (paras.length) view.push({ type: 'prose', paras });
  });
  return view;
}

export function runView(r: Ran): View {
  if (r.status === 'running' || r.status === 'already') return [note('dim', r.text)];
  const head = r.status === 'failed' ? [note('bad', `that didn't work${r.text ? ', here is what it said' : ''}`)] : [];
  const body = r.steps && r.steps.length > 1
    ? r.steps.map((s): Block => ({ type: 'section', title: s.cmd, blocks: s.output.trim() ? fromText(s.output) : [note('dim', 'nothing printed')] }))
    : fromText(r.text);
  return [...head, ...(body.length || r.status === 'failed' ? body : [note('dim', 'done, nothing printed')])];
}
