import { panelSize, textSize } from './zoom';

export type Settings = { see_through: number; font_size: number; panel_size: number; fit_screen: boolean; screen_sizes: Record<string, { font_size: number; panel_size: number }>; font: string; suggest_on_open: boolean; prompt_row: boolean; combined_tabs: boolean; ai: boolean; bg: string };

export const DEFAULT_SETTINGS: Settings = { see_through: 5, font_size: 0, panel_size: 0, fit_screen: false, screen_sizes: {}, font: '', suggest_on_open: true, prompt_row: true, combined_tabs: false, ai: true, bg: '' };

export const seeThrough = (n: number) => Math.min(60, Math.max(0, n));

export const normalizedSettings = (s: Settings): Settings => ({
  ...s,
  see_through: seeThrough(Math.round(+s.see_through || 0)),
  font_size: s.font_size ? textSize(+s.font_size) : 0,
  panel_size: s.panel_size && +s.panel_size !== 100 ? panelSize(Math.round(+s.panel_size)) : 0,
});

export const knownSettings = (patch: Record<string, unknown>, settings: Settings) => Object.fromEntries(Object.entries(patch).filter(([k]) => k in settings));

const onOff = (v: unknown, what: string) => `${what} ${v ? 'on' : 'off'}`;
const SAID: Record<string, (v: unknown) => string> = {
  theme: (v) => `theme is ${v}`,
  font_size: (v) => (v ? `text is ${v}px` : 'text size is back to the theme default'),
  see_through: (v) => (v ? `${v}% see-through` : 'solid again'),
  panel_size: (v) => (v ? `interface at ${v}%` : 'interface back to normal size'),
  folders: (v) => `sidebar ${v ? 'shown' : 'hidden'}`,
  log: (v) => `log ${v ? 'shown' : 'hidden'}`,
  suggest_on_open: (v) => onOff(v, 'suggestions'),
  prompt_row: (v) => onOff(v, 'project row'),
  combined_tabs: (v) => (v ? 'every session in one tab bar' : 'each project has its own tabs'),
  ai: (v) => onOff(v, 'AI'),
  bg: (v) => (v ? `background is ${v}` : "theme's own background"),
  font: (v) => (v ? `font is ${v}` : "theme's own font"),
};

export function changeSummary(patch: Record<string, unknown>) {
  const changed = Object.entries(patch).map(([k, v]) => SAID[k]?.(v) ?? k.replaceAll('_', ' '));
  return changed.length ? changed.join(', ') : 'nothing to change';
}
