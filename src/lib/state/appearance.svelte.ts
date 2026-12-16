import { invoke } from '@tauri-apps/api/core';
import { currentMonitor, getCurrentWindow, LogicalSize } from '@tauri-apps/api/window';
import { open as pick } from '@tauri-apps/plugin-dialog';
import { os } from '$lib/os.svelte';
import { announceTheme } from '$lib/app-events';
import { sizesOn, stepSizes, type Sizes } from '$lib/zoom';
import { changeSummary, DEFAULT_SETTINGS, knownSettings, normalizedSettings, type Settings } from '$lib/settings-values';
import { panels } from './panels.svelte';

export const BUILT_IN = ['system', 'paper', 'night', 'focus'];

class Appearance {
  settings = $state<Settings>({ ...DEFAULT_SETTINGS });
  found = $state<string | null | undefined>(undefined);
  agent = $derived(this.settings.ai === false ? null : this.found);
  themes = $state({ dir: '', list: [] as string[], current: 'system' });
  themeOpen = $state(false);
  themeStyle!: HTMLStyleElement;
  ease = 1;
  glideFrame = 0;
  screen = '';

  mountThemeStyle() {
    this.themeStyle = document.createElement('style');
    document.head.appendChild(this.themeStyle);
  }

  glide(from: number) {
    cancelAnimationFrame(this.glideFrame);
    const t0 = performance.now();
    const frame = (t: number) => {
      const k = Math.min(1, (t - t0) / 180);
      this.ease = from + (1 - from) * (1 - (1 - k) ** 3);
      this.paint();
      if (k < 1) this.glideFrame = requestAnimationFrame(frame);
    };
    this.glideFrame = requestAnimationFrame(frame);
  }

  themeText() {
    const root = document.documentElement;
    const own = root.style.getPropertyValue('--term-font-size');
    root.style.removeProperty('--term-font-size');
    const size = parseFloat(getComputedStyle(root).getPropertyValue('--term-font-size')) || 13;
    if (own) root.style.setProperty('--term-font-size', own);
    return size;
  }

  paint() {
    const root = document.documentElement.style;
    const ui = (this.settings.panel_size || 100) / 100;
    // Linux windows are solid (no blur to see through), so see_through has nothing to show there
    root.setProperty('--alpha', String(os.pc && !os.win ? 1 : 1 - this.settings.see_through / 100));
    root.setProperty('--term-font-size', `${+((this.settings.font_size || this.themeText()) * this.ease).toFixed(2)}px`);
    root.setProperty('--panel-zoom', String(ui * this.ease));
    if (this.settings.font) root.setProperty('--term-font', `"${this.settings.font}", var(--mono)`);
    else root.removeProperty('--term-font');
    announceTheme();
  }

  setSettings = (s: Settings) => {
    const before = this.settings.panel_size;
    this.settings = normalizedSettings(s);
    if (this.settings.panel_size !== before) {
      const z = (this.settings.panel_size || 100) / 100;
      getCurrentWindow().setMinSize(new LogicalSize(Math.min(900 * z, window.screen.availWidth), Math.min(560 * z, window.screen.availHeight))).catch(() => {});
    }
    this.paint();
    invoke('set_settings', { settings: $state.snapshot(this.settings) });
  };

  tune = async (request: string) => {
    const patch = await invoke<Record<string, unknown>>('tune', {
      request,
      current: { ...$state.snapshot(this.settings), theme: this.themes.current, folders: panels.showNav, log: panels.showAside },
      themes: this.themes.list,
      harness: this.agent ?? '',
    });
    const { theme, folders: nav, log: aside, bg, ...rest } = patch;
    if (typeof bg === 'string') await this.setBg(bg);
    if (!bg && typeof theme === 'string' && this.themes.list.includes(theme)) await this.applyTheme(theme);
    if (typeof nav === 'boolean' && nav !== panels.showNav) panels.toggle('nav', false);
    if (typeof aside === 'boolean' && aside !== panels.showAside) panels.toggle('aside', false);
    this.setSettings({ ...this.settings, ...knownSettings(rest, this.settings) } as Settings);
    return changeSummary(patch);
  };

  setSizes(next: Sizes) {
    this.ease = (this.settings.panel_size || 100) / (next.panel_size || 100);
    const s = this.settings;
    this.setSettings({ ...s, ...next, screen_sizes: s.fit_screen && this.screen ? { ...s.screen_sizes, [this.screen]: next } : s.screen_sizes });
    this.glide(this.ease);
  }

  zoom(step: number) {
    this.setSizes(stepSizes(this.settings, step, this.themeText()));
  }

  followScreen = async () => {
    const m = await currentMonitor().catch(() => null);
    if (!m) return;
    const here = `${m.name ?? 'screen'} ${Math.round(m.size.width / m.scaleFactor)}x${Math.round(m.size.height / m.scaleFactor)}`;
    if (here === this.screen) return;
    this.screen = here;
    if (this.settings.fit_screen) this.setSizes(sizesOn(this.settings.screen_sizes, here, this.settings));
  };

  applyTheme = async (name: string) => {
    this.themeStyle.textContent = await invoke<string>('theme_css', { name });
    this.themes.current = name;
    invoke('set_theme', { name });
    announceTheme();
    if (name !== 'tint' && this.settings.bg) this.setSettings({ ...this.settings, bg: '' });
  };

  setBg = async (bg: string) => {
    if (bg) {
      await invoke('tint', { bg });
      await this.refreshThemes();
      await this.applyTheme('tint');
    } else if (this.themes.current === 'tint') await this.applyTheme('system');
    this.setSettings({ ...this.settings, bg });
  };

  async refreshThemes() {
    this.themes = await invoke('themes');
  }

  async copyTheme(from: string) {
    for (let i = 1; i < 50; i++) {
      try {
        const name = await invoke<string>('copy_theme', { from, name: i === 1 ? 'mine' : `mine-${i}` });
        await this.refreshThemes();
        await this.applyTheme(name);
        return name;
      } catch {}
    }
  }

  installTheme = async () => {
    this.themeOpen = false;
    const file = await pick({});
    if (typeof file !== 'string') return;
    const name = await invoke<string>('install_theme', { path: file });
    await this.refreshThemes();
    this.applyTheme(name);
  };
}

export const appearance = new Appearance();
