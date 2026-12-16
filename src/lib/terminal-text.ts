export type TermApi = {
  write: (d: string, done?: () => void) => void;
  text: (lines: number) => string;
  selection: () => string;
  unselect: () => void;
  paste: (text: string) => void;
  find: (q: string, back?: boolean) => void;
  focus: () => void;
  selectAll: () => void;
  clear: () => void;
  scroll: (to: 'top' | 'bottom' | 'up' | 'down') => void;
  cursorRow: () => { top: number; height: number };
  atPrompt: () => boolean;
  atShell: () => boolean;
};
export type Pick = { cmd: string; why: string };

export const screenKey = (id: string) => `rume-screen-${id}`;

const FILE_LINK = /(?<![\w/:.@-])(?:file:\/\/\/|~\/|\.{1,2}\/|\/)?(?:[\w@%+-][\w@.%+-]*\/)*[\w@%+-][\w@%+-]*\.[A-Za-z][\w]{0,7}(?![\w/(])/g;
const HEX = /#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{3})(?![0-9a-zA-Z])/g;

const found = (line: string, re: RegExp) => [...line.matchAll(re)].map((m) => ({ start: m.index, text: m[0] }));
export const fileLinks = (line: string) => found(line, FILE_LINK);
export const hexColors = (line: string) => found(line, HEX);

const MAC_KEYS: Record<string, string> = {
  'meta+ArrowLeft': '\x01',
  'meta+ArrowRight': '\x05',
  'meta+Backspace': '\x15',
  'alt+ArrowLeft': '\x1bb',
  'alt+ArrowRight': '\x1bf',
  'alt+Backspace': '\x1b\x7f',
};

export function macKeySequence(e: { metaKey: boolean; altKey: boolean; key: string }) {
  const mod = e.metaKey ? 'meta+' : e.altKey ? 'alt+' : '';
  return mod && MAC_KEYS[mod + e.key];
}

type Rect = { left: number; top: number; width: number; height: number };

export const cellAt = (rect: Rect, cols: number, rows: number, x: number, y: number) => ({
  col: Math.min(cols, Math.max(1, Math.ceil((x - rect.left) / (rect.width / cols)))),
  row: Math.min(rows, Math.max(1, Math.ceil((y - rect.top) / (rect.height / rows)))),
});

const ANSI = ['black', 'red', 'green', 'yellow', 'blue', 'magenta', 'cyan', 'white'];

export function xtermLook(v: (name: string) => string) {
  const palette = Object.fromEntries(
    ANSI.flatMap((c) => [[c, v(`--ansi-${c}`)], [`bright${c[0].toUpperCase()}${c.slice(1)}`, v(`--ansi-bright-${c}`)]]).filter(([, x]) => x),
  );
  return {
    theme: { background: '#00000000', foreground: v('--term-fg'), cursor: v('--term-cursor'), cursorAccent: v('--term-bg'), selectionBackground: v('--term-sel'), ...palette },
    fontFamily: v('--term-font'),
    fontSize: parseFloat(v('--term-font-size')) || 13,
  };
}
