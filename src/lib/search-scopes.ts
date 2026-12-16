import { base, isAbs, joinRelative } from './paths';

export type Item = { kind: string; title: string; sub: string; folder: string; path?: string };
export type Thinking = { key: string; request: string; folder: string; at: number };
export type Did = { done?: string; find?: string; cmd?: string; risky?: boolean; say?: string; unsure?: { id: string; say: string }[] };
export type Run = { id: string; key: string; title: string; cmd: string; folder: string; at: number; log: string; doing: string };
export type Later = { request: string; cmd: string; folder: string; risky: boolean };

export const KINDS = ['project', 'command', 'file', 'settings', 'qq'];
export const ACTS = ['command', 'settings', 'qq'];
export const TWICE: Record<string, string> = { q: 'qq', s: 'settings', c: 'command' };
export const GROUP: Record<string, string> = { session: 'pick up where you left off', usual: 'usually around now', task: 'run here', log: 'latest notes' };

export function scopeHint(kind: string, machine: string) {
  const HINT: Record<string, string> = { project: `every project on this ${machine}, ⏎ adds it`, command: 'push this, kill port 3000, or type c twice', settings: 'change settings, or type s twice', qq: 'quick question, or type q twice' };
  return HINT[kind] ?? `only ${kind}s`;
}

export const typedScope = (q: string) => q.match(/^#(\w*)$/)?.[1];

export const matchingScopes = (typing: string | undefined) => (typing === undefined ? [] : KINDS.filter((k) => (k + 's').startsWith(typing.toLowerCase())));

export function scopeFromPrefix(q: string) {
  const m = q.match(/^#(\w+)\s+(.*)$/);
  const scope = m?.[1].toLowerCase().replace(/s$/, '');
  return m && scope && KINDS.includes(scope) ? { scope, rest: m[2] } : null;
}

export const doItem = (doable: string, text: string, tail: string): Item => ({
  kind: 'do',
  title: `#${doable} ${text}`,
  sub: `${doable === 'settings' ? 'this changes how Rume looks or works' : 'this asks for something to be done'}. ${tail}`,
  folder: '',
});

export const fileItem = (p: string, folder: string): Item => ({ kind: 'file', title: base(p), sub: p, folder, path: isAbs(p) ? p : joinRelative(folder, p) });

export function placeholderFor(scope: string | null, noAi: boolean) {
  if (scope === 'qq') return 'quick question, about what you are doing or anything else';
  if (scope === 'settings') return 'change settings in plain words';
  if (scope === 'command') return 'say what to do, like: clone github.com/you/repo';
  if (scope) return `search ${scope}s`;
  return !noAi ? 'Search projects, files, notes and prompts. A question goes to qq, # narrows it' : 'Search projects, files, notes and prompts. # narrows it';
}

export function footerHints(scope: string | null, acting: boolean, noAi: boolean, harness: string) {
  const left = acting ? `⌫ to leave ${scope}` : scope ? `only ${scope}s, ⌫ to widen` : noAi ? '#project #command #file #settings' : '#project #command #file #settings, qq asks';
  const right =
    scope === 'project' ? 'Enter adds it to the sidebar'
    : scope === 'command' ? 'Enter does it'
    : scope === 'settings' ? 'Enter applies it'
    : scope === 'qq' ? `Enter asks ${harness}`
    : !noAi ? 'Enter opens, a question goes to qq' : 'Enter opens';
  return [left, right];
}
