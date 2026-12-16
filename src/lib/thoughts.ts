export type Entry = { text: string; folder: string; at: number; image?: string; images?: string[] };
export type Segment = { text?: string; image?: string; n?: number };

export const ENTRY = 'text/x-rume-entry';
const MARK = /\[image (\d+)\]/;

export const imagesOf = (e: Entry) => e.images ?? (e.image ? [e.image] : []);

export function segments(e: Entry) {
  const imgs = imagesOf(e);
  const out: Segment[] = [];
  if (!MARK.test(e.text)) imgs.forEach((image, i) => out.push({ image, n: i + 1 }));
  e.text.split(MARK).forEach((s, i) => {
    if (i % 2 === 0) { if (s) out.push({ text: s }); }
    else if (imgs[+s - 1]) out.push({ image: imgs[+s - 1], n: +s });
  });
  return out;
}

const escapedSpaces = (path: string) => path.replaceAll(' ', '\\ ');

export const dragText = (e: Entry) =>
  segments(e).map((s) => s.text ?? ` ${escapedSpaces(s.image!)} `).join('').replace(/\s+/g, ' ').trim();

export const dragPieces = (e: Entry) =>
  segments(e).map((s) => s.text?.replace(/\s+/g, ' ') ?? escapedSpaces(s.image!)).filter((s) => s.trim());

export function carryEntry(dt: DataTransfer | null | undefined, e: Entry) {
  dt?.setData(ENTRY, JSON.stringify(dragPieces(e)));
  dt?.setData('text/plain', dragText(e));
}

export function droppedEntry(dt: DataTransfer | null | undefined): string[] | null {
  const text = dt?.getData(ENTRY);
  return text ? JSON.parse(text) : null;
}
