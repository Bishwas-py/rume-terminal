// back on the normal buffer with mouse reports, bracketed paste and app keys off, whatever the saved screen left on
const MODES_OFF = '\x1b[?1047l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1005l\x1b[?1006l\x1b[?1015l\x1b[?1004l\x1b[?2004l\x1b[?1l\x1b>\x1b[?25h';

export const replay = (saved: string) => `${saved}\x1b[0m${MODES_OFF}\r\n\x1b[2m── last time ──\x1b[0m\r\n`;

type Store = { readonly length: number; key: (i: number) => string | null; getItem: (k: string) => string | null };

export const snapshot = (s: Store) => {
  const all: Record<string, string> = {};
  for (let i = 0; i < s.length; i++) {
    const k = s.key(i);
    if (k !== null) all[k] = s.getItem(k) ?? '';
  }
  return JSON.stringify(all);
};

export const unpack = (json: string, s: { setItem: (k: string, v: string) => void }) => {
  let all: Record<string, string>;
  try { all = JSON.parse(json); } catch { return; }
  for (const [k, v] of Object.entries(all ?? {})) try { s.setItem(k, v); } catch {}
};
