const GLYPH: Record<string, string> = { CmdOrCtrl: '⌘', Alt: '⌥', Shift: '⇧', Ctrl: '⌃', Up: '↑', Down: '↓', Backspace: '⌫' };
const MAC_ORDER = ['Ctrl', 'Alt', 'Shift', 'CmdOrCtrl'];
const CODES: Record<string, string> = {
  ',': 'Comma', '.': 'Period', '=': 'Equal', '-': 'Minus', '[': 'BracketLeft', ']': 'BracketRight', '\\': 'Backslash',
  Up: 'ArrowUp', Down: 'ArrowDown',
};

const split = (accel: string) => accel.split(/\+(?!$)/);

export function keyLabel(win: boolean, accel: string): string {
  const parts = split(accel);
  if (win || !accel) return parts.map((m) => (m === 'CmdOrCtrl' ? 'Ctrl' : m)).join('+');
  const key = parts.pop() ?? '';
  return [...MAC_ORDER.filter((m) => parts.includes(m)).map((m) => GLYPH[m]), GLYPH[key] ?? key].join('');
}

export const caps = (win: boolean, label: string) => (win ? split(label) : [...label]);
export const isKeyLabel = (win: boolean, text: string) => (win ? /^Ctrl\+\S+$/ : /^[⌃⌥⇧⌘]+.$/u).test(text);

const codeOf = (key: string) => CODES[key] ?? (/^[a-z]$/i.test(key) ? `Key${key.toUpperCase()}` : /^\d$/.test(key) ? `Digit${key}` : key);

type Press = Pick<KeyboardEvent, 'code' | 'ctrlKey' | 'shiftKey' | 'altKey' | 'metaKey'>;

export function keyFor(keys: Record<string, string>, e: Press): string | undefined {
  if (!e.ctrlKey || e.metaKey) return;
  return Object.entries(keys).find(([id, accel]) => {
    const parts = split(accel);
    const key = parts.pop() ?? '';
    const shift = e.shiftKey === parts.includes('Shift') || (e.shiftKey && (id === 'copy' || id === 'paste'));
    return e.code === codeOf(key) && shift && e.altKey === parts.includes('Alt');
  })?.[0];
}

// Places that take typing and pasting themselves: fields, and editable boxes like the notes. The terminal's own textarea is not one.
export const FIELD = 'input, textarea:not(.xterm-helper-textarea), [contenteditable="true"]';
export const inField = (t: EventTarget | null) => !!(t as HTMLElement | null)?.closest?.(FIELD);

export const rightClick = (pc: boolean, selected: boolean) => (pc ? (selected ? 'copy' : 'paste') : undefined);

export const slash = (p: string) =>
  p.replace(/\\/g, '/').replace(/^\/\/\?\/(UNC\/)?/, (_, unc) => (unc ? '//' : '')).replace(/^([a-z]):/, (_, d: string) => `${d.toUpperCase()}:`);
export const base = (p: string) => p.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || p;
export const isAbs = (p: string) => /^([\\/]|[A-Za-z]:[\\/])/.test(p);
export const within = (p: string, folder: string) => p.startsWith(folder.replace(/\/$/, '') + '/');
export const tilde = (home: string, p: string) => (home && (p === home || within(p, home)) ? '~' + p.slice(home.length) : p);
