export const THEME_CHANGED = 'rume-theme';
export const FIND_IN_FILE = 'rume-find';
export const DIGIT_PICKED = 'rume-digit';

export const announceTheme = () => window.dispatchEvent(new Event(THEME_CHANGED));
export const findInFile = (q: string, back: boolean) => window.dispatchEvent(new CustomEvent(FIND_IN_FILE, { detail: { q, back } }));
export const pickDigit = (n: number) => window.dispatchEvent(new CustomEvent(DIGIT_PICKED, { detail: n }));
export const announceResize = () => setTimeout(() => window.dispatchEvent(new Event('resize')), 0);

export const scrollIntoViewSoon = (selector: string, options: ScrollIntoViewOptions = { block: 'nearest' }) =>
  requestAnimationFrame(() => document.querySelector(selector)?.scrollIntoView(options));
