import { ago } from './format';

export type Busy = { what: string; agent: boolean; title: string | null; secs: number; asked: string | null };
export type BusyNote = { name: string; tab: string; secs: number; last: string };

export const working = ({ agent, quiet, waiting }: { agent: boolean; quiet: number; waiting: boolean }) => !agent || waiting || quiet < 3000;

export function tabState(t: { busy: boolean; agent: boolean; quiet: number; waiting: boolean }) {
  if (!t.busy) return null;
  if (t.waiting) return 'waiting';
  return working(t) ? 'running' : 'idle';
}

export function busyNote(b: Busy, screen: string, tabIndex: number): BusyNote {
  const last = b.asked ?? screen.split('\n').filter((l) => l.trim()).pop()?.trim() ?? '';
  return { name: b.title ? `${b.what} "${b.title}"` : b.what, tab: tabIndex < 0 ? '' : ` in tab ${tabIndex + 1}`, secs: b.secs, last: b.asked ? `last asked: ${last}` : last };
}

export const closeWarnText = (n: BusyNote, now: number) => `${n.name} is running${n.tab}, started ${ago(now - n.secs * 1000, now)}`;

export const quitWarnText = (busy: string[]) => (busy.length > 1 ? `${busy[0]} and ${busy.length - 1} more are still running` : `${busy[0]} is still running`);
