import { ago, duration } from '$lib/format';
import type { Kind, Tone, Value } from './view';

const STATUS = {
  bad: 'error|errors|fatal|failed|failure|denied|refused|rejected',
  warn: 'warning|warnings|warn|deprecated',
  good: 'passed|success|successful|succeeded|ok|clean|up to date',
};

const RULES: [Kind | keyof typeof STATUS, string][] = [
  ['url', String.raw`https?://\S+`],
  ['quote', String.raw`"[^"\n]*"|'[^'\n]*'`],
  ['ref', String.raw`\[[^\]\n]*\]`],
  ...Object.entries(STATUS).map(([tone, words]) => [tone, String.raw`\b(?:${words})\b`] as [keyof typeof STATUS, string]),
  ['time', String.raw`\b\d{4}-\d{2}-\d{2}(?:[T ]\d{2}:\d{2}(?::\d{2}(?:\.\d+)?)?(?:Z|[+-]\d{2}:?\d{2})?)?\b`],
  ['file', String.raw`(?:[~.]{0,2}/)?(?:[\w@.+-]+/)*[\w@+-]+\.[A-Za-z]\w{0,7}\b`],
  ['folder', String.raw`(?<![\w.~/:-])(?:~|\.{1,2})?/[\w@.+-]+(?:/[\w@.+-]+)*/?|\b[\w@.+-]+(?:/[\w@.+-]+)*/(?![\w@.+-])`],
  ['commit', String.raw`\b(?=[0-9a-f]*\d)(?=[0-9a-f]*[a-f])[0-9a-f]{7,40}\b`],
  ['duration', String.raw`\b\d+(?:\.\d+)?(?:ms|s|m|h|d)\b`],
  ['number', String.raw`\b\d+(?:\.\d+)*(?:[a-z]{1,3}\b|%|\b)`],
];

const ANY = RULES.map(([name, re]) => `(?<${name}>${re})`).join('|');
const TOKENS = new RegExp(ANY, 'gi');
const WHOLE = new RegExp(`^(?:${ANY})$`, 'i');

const kindIn = (m: RegExpMatchArray): Kind => {
  const name = Object.entries(m.groups ?? {}).find(([, v]) => v !== undefined)![0];
  return name in STATUS ? 'status' : (name as Kind);
};

export const kindOf = (text: string): Kind => {
  const m = text.match(WHOLE);
  return m ? kindIn(m) : 'plain';
};

export const toneOf = (text: string): Tone =>
  (Object.keys(STATUS) as (keyof typeof STATUS)[]).find((t) => new RegExp(`^(?:${STATUS[t]})$`, 'i').test(text)) ?? 'dim';

const SECONDS: Record<string, number> = { ms: 0.001, s: 1, m: 60, h: 3600, d: 86400 };

export function labelOf(v: Value, now: number): string {
  if (v.kind === 'time') {
    const t = Date.parse(v.text);
    return Number.isNaN(t) ? v.text : ago(t, now);
  }
  const d = v.kind === 'duration' && v.text.match(/^(\d+(?:\.\d+)?)(ms|s|m|h|d)$/);
  const s = d ? Number(d[1]) * SECONDS[d[2]] : 0;
  return s >= 60 ? duration(Math.round(s)) : v.text;
}

export function line(text: string): { current: boolean; values: Value[] } {
  const lead = text.match(/^\s*[*>]\s+/);
  const body = lead ? text.slice(lead[0].length) : text;
  const values: Value[] = [];
  let at = 0;
  for (const m of body.matchAll(TOKENS)) {
    if (m.index > at) values.push({ text: body.slice(at, m.index), kind: 'plain' });
    values.push({ text: m[0], kind: kindIn(m) });
    at = m.index + m[0].length;
  }
  if (at < body.length) values.push({ text: body.slice(at), kind: 'plain' });
  return { current: !!lead, values };
}
