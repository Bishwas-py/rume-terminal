export type Shape =
  | { kind: 'json'; text: string }
  | { kind: 'table'; head: string[] | null; rows: string[][] }
  | { kind: 'paths'; items: string[] }
  | { kind: 'pairs'; rows: [string, string][] }
  | { kind: 'text'; text: string };

export type Seg = { text: string; tag?: 'url' | 'str' | 'chip' | 'bad' | 'warn' | 'good' | 'path' | 'id' | 'num' };

const TOKENS = new RegExp(
  [
    String.raw`(?<url>https?://\S+)`,
    String.raw`(?<str>"[^"\n]*"|'[^'\n]*')`,
    String.raw`(?<chip>\[[^\]\n]*\])`,
    String.raw`(?<bad>\b(?:error|errors|fatal|failed|failure|denied|refused|rejected)\b)`,
    String.raw`(?<warn>\b(?:warning|warnings|warn|deprecated)\b)`,
    String.raw`(?<good>\b(?:passed|success|successful|succeeded|ok|clean|up to date)\b)`,
    String.raw`(?<path>(?:[~.]{0,2}/)?(?:[\w@.+-]+/)*[\w@+-]+\.[A-Za-z]\w{0,7}\b)`,
    String.raw`(?<id>\b(?=[0-9a-f]*\d)(?=[0-9a-f]*[a-f])[0-9a-f]{7,40}\b)`,
    String.raw`(?<num>\b\d+(?:\.\d+)*(?:[a-z]{1,3}\b|%|\b))`,
  ].join('|'),
  'gi',
);

export function seenLinks(text: string, n = 8) {
  const seen = new Set<string>();
  for (const m of text.matchAll(/\b[a-z][\w+.-]*:\/\/[^\s"'<>)]+|(?<![\w/:.~])~?\/(?:[\w@.+-]+\/)+[\w@+-][\w@.+-]*\.[A-Za-z]\w{0,7}/gi)) {
    const link = m[0].replace(/[.,;:]+$/, '');
    seen.delete(link);
    seen.add(link);
  }
  return [...seen].slice(-n);
}

export function marks(line: string): { current: boolean; segs: Seg[] } {
  const lead = line.match(/^\s*[*>]\s+/);
  const body = lead ? line.slice(lead[0].length) : line;
  const segs: Seg[] = [];
  let at = 0;
  for (const m of body.matchAll(TOKENS)) {
    const tag = Object.entries(m.groups ?? {}).find(([, v]) => v !== undefined)?.[0] as Seg['tag'];
    if (m.index > at) segs.push({ text: body.slice(at, m.index) });
    segs.push({ text: m[0], tag });
    at = m.index + m[0].length;
  }
  if (at < body.length) segs.push({ text: body.slice(at) });
  return { current: !!lead, segs };
}

export type Block = { kind: 'code'; text: string } | { kind: 'para'; segs: { text: string; tag?: 'code' | 'bold' }[] };

export function prose(text: string): Block[] {
  const blocks: Block[] = [];
  const parts = text.trim().split(/```[\w-]*\n?([\s\S]*?)```/);
  parts.forEach((part, i) => {
    if (i % 2) return void (part.trim() && blocks.push({ kind: 'code', text: part.replace(/\n$/, '') }));
    for (const para of part.split(/\n\s*\n/).map((p) => p.trim()).filter(Boolean)) {
      const segs = para.split(/(`[^`]+`|\*\*[^*\n]+\*\*)/).filter(Boolean).map((s) =>
        s.startsWith('`') ? { text: s.slice(1, -1).replace(/\n\s*/g, ''), tag: 'code' as const } : s.startsWith('**') ? { text: s.slice(2, -2), tag: 'bold' as const } : { text: s });
      blocks.push({ kind: 'para', segs });
    }
  });
  return blocks;
}

export function wordAt(line: string, col: number): { text: string; start: number } | null {
  const word = /[\p{L}\p{N}]+(?:['’][\p{L}\p{N}]+)*/gu;
  for (const m of line.matchAll(word)) if (col >= m.index && col < m.index + m[0].length) return { text: m[0], start: m.index };
  return null;
}

export const opensFiles = (request: string) => /^\s*(?:please\s+)?(?:open|show|view|read|edit|display)\b/i.test(request);

const most = <T>(xs: T[], ok: (x: T) => boolean) => xs.filter(ok).length >= Math.max(2, Math.ceil(xs.length * 0.8));

export function shape(out: string): Shape {
  const text = out.trim();
  if (/^[[{]/.test(text)) {
    try { return { kind: 'json', text: JSON.stringify(JSON.parse(text), null, 2) }; } catch { /* not json */ }
  }
  const lines = text.split('\n').map((l) => l.trimEnd()).filter((l) => l.trim());
  if (lines.length < 2) return { kind: 'text', text };

  if (lines.every((l) => /^[~./\w@+-][\w@.+/~-]*$/.test(l.trim())) && most(lines, (l) => /[/.]/.test(l))) return { kind: 'paths', items: lines.map((l) => l.trim()) };

  const kv = lines.map((l) => l.match(/^\s*([\w][\w .()/-]{0,30}?):\s+(\S.*)$/));
  if (most(kv, Boolean) && kv.every(Boolean)) return { kind: 'pairs', rows: kv.map((m) => [m![1], m![2]] as [string, string]) };

  const ids = lines.map((l) => l.match(/^\s*([0-9a-f]{7,40}|\d+[.)]?)\s+(\S.*)$/));
  if (ids.every(Boolean)) return { kind: 'pairs', rows: ids.map((m) => [m![1], m![2]] as [string, string]) };

  const cells = lines.map((l) => l.trim().split(/\t|\s{2,}/));
  const width = cells[0].length;
  if (width >= 2 && most(cells, (c) => c.length === width)) {
    const head = cells[0].every((c) => /[A-Z]/.test(c) && c === c.toUpperCase()) ? cells[0] : null;
    return { kind: 'table', head, rows: head ? cells.slice(1) : cells };
  }
  return { kind: 'text', text };
}
