export type Sizes = { font_size: number; panel_size: number };
export const textSize = (px: number) => Math.min(22, Math.max(8, Math.round(px)));
export const panelSize = (percent: number) => Math.min(200, Math.max(50, percent));

export function stepSizes(now: Sizes, step: number, theme: number): Sizes {
  if (step === 0) return { font_size: 0, panel_size: 0 };
  const ui = now.panel_size || 100;
  const next = panelSize(ui + step * 10);
  const text = textSize(((now.font_size || theme) * next) / ui);
  return next === 100 && text === theme ? { font_size: 0, panel_size: 0 } : { font_size: text, panel_size: next };
}

export const sizesOn = (screens: Record<string, Sizes>, screen: string, now: Sizes) => screens[screen] ?? now;
