export const keepOrder = (saved: string[], all: string[]) => [...saved.filter((id) => all.includes(id)), ...all.filter((id) => !saved.includes(id))];

export const working = ({ agent, quiet, waiting }: { agent: boolean; quiet: number; waiting: boolean }) => !agent || waiting || quiet < 3000;

export function tabState(t: { busy: boolean; agent: boolean; quiet: number; waiting: boolean }) {
  if (!t.busy) return null;
  if (t.waiting) return 'waiting';
  return working(t) ? 'running' : 'idle';
}

export function picksTop({ atPrompt, top, height, count, screenH }: { atPrompt: boolean; top: number; height: number; count: number; screenH: number }) {
  if (!atPrompt || !count) return null;
  const tall = (count + 1) * height;
  return top + height + tall > screenH ? top - tall : top + height;
}

export const inside = (path: string, dir: string) => path === dir || path.startsWith(dir + '/');

export const projectAt = (cwd: string, projects: string[]) =>
  projects.filter((p) => inside(cwd, p)).sort((a, b) => b.length - a.length)[0];

export const insertAfter = (items: string[], after: string, id: string) => {
  const i = items.indexOf(after);
  return i < 0 ? [...items, id] : items.toSpliced(i + 1, 0, id);
};

export const dropAt = (centers: number[], from: number, center: number) => centers.filter((c, i) => i !== from && c < center).length;

export function shiftOf(i: number, from: number, to: number, width: number) {
  if (from < to && i > from && i <= to) return -width;
  if (to < from && i >= to && i < from) return width;
  return 0;
}

export const moved = <T>(items: T[], from: number, to: number) => items.toSpliced(from, 1).toSpliced(to, 0, items[from]);
