import { base } from './paths';
import type { Later } from './search-scopes';

export type Finished = { id: string; title: string; cmd: string; folder: string; log: string; ok: boolean };
export type Notice = { kind: 'done'; run: Finished } | { kind: 'ready'; later: Later } | { kind: 'open'; request: string; path: string };

export function notificationFor(n: Notice) {
  if (n.kind === 'open') return { title: n.request, body: `ready to open ${base(n.path)}, click to open it` };
  if (n.kind === 'ready') return { title: n.later.request, body: 'ready to do, click to see it and say go' };
  return { title: n.run.title, body: n.run.ok ? 'done, click to see the result' : 'it failed, click to see why' };
}
