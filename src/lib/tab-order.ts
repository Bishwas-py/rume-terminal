const SEP = '\u0001';

export const newTabId = (folder: string, key: string | number = Date.now()) => folder + SEP + key;
export const folderOfTab = (id: string) => id.split(SEP)[0];
export const shortTitle = (title: string) => (title.length > 24 ? `${title.slice(0, 23)}…` : title);

export const keepOrder = (saved: string[], all: string[]) => [...saved.filter((id) => all.includes(id)), ...all.filter((id) => !saved.includes(id))];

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
