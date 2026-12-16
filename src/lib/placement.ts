export function picksTop({ atPrompt, top, height, count, screenH }: { atPrompt: boolean; top: number; height: number; count: number; screenH: number }) {
  if (!atPrompt || !count) return null;
  const tall = (count + 1) * height;
  return top + height + tall > screenH ? top - tall : top + height;
}

type Box = { width: number; height: number };
type View = { width: number; height: number };

export function tooltipAt(x: number, y: number, box: Box, view: View) {
  const left = x - box.width - 10 >= 4 ? x - box.width - 10 : Math.min(x + 26, view.width - box.width - 4);
  const top = y + 14 + box.height <= view.height - 4 ? y + 14 : y - box.height - 10;
  return { left, top: Math.max(4, top) };
}

export const menuAt = (x: number, y: number, box: Box, view: View) => ({
  x: Math.max(4, Math.min(x, view.width - box.width - 4)),
  y: Math.max(4, Math.min(y, view.height - box.height - 4)),
});
