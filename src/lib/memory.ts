export type Past = { id: string; at: number; request: string; folder: string; cmd: string; state: 'running' | 'ok' | 'failed' | 'stopped'; opened: boolean };
export type Recent = Past & { times: number };

const FILLER = new Set(['please', 'pls', 'can', 'could', 'would', 'you', 'the', 'a', 'an', 'me', 'my', 'just', 'now', 'hey', 'kindly']);
const DAYS = 3 * 24 * 3600_000;

const key = (request: string) =>
  [...new Set(request.toLowerCase().replace(/[^\p{L}\p{N}./~_-]+/gu, ' ').split(' ').filter((w) => w && !FILLER.has(w)))].sort().join(' ');

export const same = (a: string, b: string) => key(a) === key(b);

export function reusable(p: Past) {
  if (p.state !== 'ok' || !p.opened) return false;
  const asked = p.request.toLowerCase();
  return [...p.cmd.matchAll(/"([^"]*)"|'([^']*)'|(\w+:\/\/\S+|(?<!\S)[~/]\S+)/g)].every((m) => asked.includes((m[1] ?? m[2] ?? m[3]).toLowerCase()));
}

export const remembered = (past: Past[], request: string, folder: string, picked?: Past) =>
  picked && same(picked.request, request)
    ? (reusable(picked) ? picked : undefined)
    : past.filter((p) => p.folder === folder && reusable(p) && same(p.request, request)).sort((a, b) => b.at - a.at)[0];

export function recents(past: Past[], now: number, folder: string, n = 6): Recent[] {
  const groups = new Map<string, Recent>();
  for (const p of [...past].sort((a, b) => b.at - a.at)) {
    if (p.state === 'running' || now - p.at > DAYS) continue;
    const k = `${p.folder}\u0001${key(p.request)}`;
    const g = groups.get(k);
    if (g) g.times++;
    else groups.set(k, { ...p, times: 1 });
  }
  const all = [...groups.values()];
  return [...all.filter((r) => r.folder === folder), ...all.filter((r) => r.folder !== folder)].slice(0, n);
}

export const whenReady = ({ risky, here, onIt }: { risky: boolean; here: boolean; onIt: boolean }) =>
  here && !risky ? 'run' : here && onIt ? 'ask' : 'hold';

export const isQuestion = (text: string) =>
  /\?\s*$/.test(text.trim()) || /^(what|what's|whats|why|how|which|where|who|when)\b/i.test(text.trim());
