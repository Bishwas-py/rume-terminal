<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { digits } from '$lib/digits';
  import { digitKey, keyOf } from '$lib/os.svelte';
  import { wrapIndex } from '$lib/list-index';
  import { textSize } from '$lib/zoom';

  export type Settings = { see_through: number; font_size: number; panel_size: number; fit_screen: boolean; screen_sizes: Record<string, { font_size: number; panel_size: number }>; font: string; suggest_on_open: boolean; prompt_row: boolean; combined_tabs: boolean; ai: boolean; bg: string };

  let { settings, found, themes: all, theme, panels, onchange, ontheme, onbg, onpanel, onclose }: {
    settings: Settings;
    found: string | null | undefined;
    themes: string[];
    theme: string;
    panels: { folders: boolean; log: boolean };
    onchange: (s: Settings) => void;
    ontheme: (name: string) => void;
    onbg: (hex: string) => void;
    onpanel: (which: 'nav' | 'aside') => void;
    onclose: () => void;
  } = $props();

  const FONTS = ['SF Mono', 'Menlo', 'Monaco', 'Cascadia Mono', 'Consolas', 'JetBrains Mono', 'Fira Code', 'Cascadia Code', 'IBM Plex Mono', 'Berkeley Mono'];
  const ctx = document.createElement('canvas').getContext('2d')!;
  const width = (font: string) => ((ctx.font = `20px ${font}`), ctx.measureText('mmmiiil0O@').width);
  const installed = (f: string) => ['monospace', 'serif'].some((base) => width(`"${f}", ${base}`) !== width(base));
  const known = ['', ...FONTS.filter(installed)];
  const fonts = $derived(settings.font && !known.includes(settings.font) ? [...known, settings.font] : known);
  const set = <K extends keyof Settings>(k: K, v: Settings[K]) => onchange({ ...settings, [k]: v });
  const size = $derived(settings.font_size || 13);
  const panel = $derived(settings.panel_size || 100);
  const step = <T,>(list: T[], now: T, d: number) => list[wrapIndex(list.indexOf(now), d, list.length)];

  const themes = $derived(all.filter((t) => t !== 'tint'));
  let colors = $state<[string, string, string][]>([]);
  invoke<[string, string, string][]>('colors').then((c) => (colors = c));
  const swatches = $derived(['', ...colors.map((c) => c[1]), ...colors.map((c) => c[2]).filter((h, i, a) => a.indexOf(h) === i && !colors.some((c) => c[1] === h))]);
  const colorName = (hex: string) => {
    const c = colors.find((c) => c[1] === hex || c[2] === hex);
    return c ? (c[2] === hex && c[1] !== hex ? `light ${c[0]}` : c[0]) : hex;
  };

  const ROWS: { label: string; change: (d: number) => void }[] = [
    { label: 'theme', change: (d) => ontheme(step(themes, theme, d)) },
    { label: 'background', change: (d) => onbg(step(swatches, settings.bg, d)) },
    { label: 'text size', change: (d) => set('font_size', textSize(size + d)) },
    { label: 'interface size', change: (d) => set('panel_size', Math.min(200, Math.max(50, panel + d * 10))) },
    { label: 'font', change: (d) => set('font', step(fonts, settings.font, d)) },
    { label: 'see-through', change: (d) => set('see_through', Math.min(60, Math.max(0, settings.see_through + d * 5))) },
    { label: 'fit to screen', change: () => set('fit_screen', !settings.fit_screen) },
    { label: 'suggestions', change: () => set('suggest_on_open', !settings.suggest_on_open) },
    { label: 'prompt row', change: () => set('prompt_row', !settings.prompt_row) },
    { label: 'tabs', change: () => set('combined_tabs', !settings.combined_tabs) },
    { label: 'folders panel', change: () => onpanel('nav') },
    { label: 'log panel', change: () => onpanel('aside') },
    { label: 'AI', change: () => set('ai', !settings.ai) },
  ];
  let at = $state(0);

  function key(e: KeyboardEvent) {
    if (e.metaKey || e.ctrlKey) return;
    const k = e.key;
    if (k === 'ArrowDown' || k === 'ArrowUp') at = wrapIndex(at, k === 'ArrowDown' ? 1 : -1, ROWS.length);
    else if (k === 'ArrowLeft' || k === 'ArrowRight') ROWS[at].change(k === 'ArrowRight' ? 1 : -1);
    else if (k === 'Enter' || k === ' ') ROWS[at].change(1);
    else return;
    e.preventDefault();
  }

  const pickNth = (n: number) => ROWS[n] && (at = n);
  const box = (on: boolean) => `[${on ? 'x' : ' '}]`;
</script>

<svelte:window onkeydown={key} />

<button class="scrim" aria-label="Close settings" tabindex="-1" onclick={onclose}></button>
<div class="box" role="dialog" aria-label="Settings" tabindex="-1" use:digits={pickNth}>
  <div class="top"><b>settings</b><span class="dim">esc</span></div>
  <div class="rows" role="listbox" aria-label="Settings">
    {#each ROWS as r, i (r.label)}
      <div class="row" class:on={i === at} role="option" aria-selected={i === at} tabindex="-1" onmouseenter={() => (at = i)}>
        <span class="mark">{i === at ? '›' : ''}</span>
        <span class="k">{r.label}</span>
        <span class="v">
          {#if r.label === 'theme'}
            {#each themes as t (t)}<button tabindex="-1" class:sel={t === theme} onclick={() => ontheme(t)}>{t}</button>{/each}
          {:else if r.label === 'background'}
            <button tabindex="-1" class:sel={!settings.bg} onclick={() => onbg('')}>theme's own</button>
            <label class="pick" class:sel={!!settings.bg}>
              <input type="color" tabindex="-1" value={settings.bg || '#10181e'} onchange={(e) => onbg(e.currentTarget.value)} aria-label="Pick a background color" />
              {settings.bg ? colorName(settings.bg) : 'pick a color'}
            </label>
          {:else if r.label === 'text size'}
            <button tabindex="-1" onclick={() => r.change(-1)} aria-label="Smaller">−</button><span>{size}px</span><button tabindex="-1" onclick={() => r.change(1)} aria-label="Bigger">+</button>
            {#if settings.font_size}<button tabindex="-1" class="dim" onclick={() => set('font_size', 0)}>theme default</button>{/if}
          {:else if r.label === 'interface size'}
            <button tabindex="-1" onclick={() => r.change(-1)} aria-label="Smaller">−</button><span>{panel}%</span><button tabindex="-1" onclick={() => r.change(1)} aria-label="Bigger">+</button>
            {#if settings.panel_size}<button tabindex="-1" class="dim" onclick={() => set('panel_size', 0)}>theme default</button>{/if}
          {:else if r.label === 'font'}
            {#each fonts as f (f)}<button tabindex="-1" class:sel={settings.font === f} style:font-family={f ? `'${f}'` : null} onclick={() => set('font', f)}>{f || 'theme'}</button>{/each}
          {:else if r.label === 'see-through'}
            <input type="range" min="0" max="60" step="5" value={settings.see_through} aria-label="See-through" tabindex="-1"
              oninput={(e) => set('see_through', +e.currentTarget.value)} />
            <span>{settings.see_through ? `${settings.see_through}%` : 'off'}</span>
          {:else if r.label === 'fit to screen'}
            <button tabindex="-1" onclick={() => r.change(1)}>{box(settings.fit_screen)} each screen keeps its own text and interface size</button>
          {:else if r.label === 'suggestions'}
            <button tabindex="-1" onclick={() => r.change(1)}>{box(settings.suggest_on_open)} show when a tab opens</button>
          {:else if r.label === 'prompt row'}
            <button tabindex="-1" onclick={() => r.change(1)}>{box(settings.prompt_row)} project, branch and PR above the prompt</button>
          {:else if r.label === 'tabs'}
            <button tabindex="-1" class:sel={!settings.combined_tabs} onclick={() => set('combined_tabs', false)}>separate</button>
            <button tabindex="-1" class:sel={settings.combined_tabs} onclick={() => set('combined_tabs', true)}>combined</button>
            <span class="dim">{settings.combined_tabs ? 'every session in one bar' : 'each project has its own'}</span>
          {:else if r.label === 'folders panel'}
            <button tabindex="-1" onclick={() => r.change(1)}>{box(panels.folders)} show the folders</button>
          {:else if r.label === 'log panel'}
            <button tabindex="-1" onclick={() => r.change(1)}>{box(panels.log)} show the log</button>
          {:else}
            <button tabindex="-1" onclick={() => r.change(1)}>{box(settings.ai)} {found ? `use ${found} for asking, hard commands and commit messages` : 'use an AI CLI when one is signed in'}</button>
            <span class="dim">{found === undefined ? 'checking…' : found ? '' : 'none found, Rume works offline'}</span>
          {/if}
        </span>
        <span class="dim key">{digitKey(i)}</span>
      </div>
    {/each}
  </div>
  <div class="foot dim">↑↓ move  ←→ change  ⏎ toggle  esc close   or {keyOf('search')}, then #settings in plain words</div>
</div>

<style>
  .box { position: fixed; top: 72px; left: 0; right: 0; margin-inline: auto; width: min(680px, calc(100vw - 32px)); z-index: 21;
    background: var(--bg); border: 1px solid var(--line); border-radius: var(--r); animation: rise 0.16s ease-out; outline: none; }
  .top { display: flex; justify-content: space-between; padding: 12px 16px; border-bottom: 1px solid var(--line); }
  .top b::before { content: '# '; color: var(--dim); font-weight: 400; }
  .rows { display: flex; flex-direction: column; padding: 8px 0; }
  .row { display: grid; grid-template-columns: 2ch 15ch 1fr auto; align-items: center; min-height: 30px; padding: 0 16px 0 8px; outline: none; }
  .row.on { background: var(--soft); }
  .mark { color: var(--accent); text-align: center; }
  .k { color: var(--dim); }
  .row.on .k { color: var(--text); }
  .v { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 14px; padding: 4px 0; }
  .v button { color: var(--dim); border-bottom: 1px solid transparent; white-space: pre; }
  .v button:hover { color: var(--text); }
  .v button.sel { color: var(--text); border-bottom-color: var(--accent); }
  .key { font-size: 10px; }
  .pick { display: inline-flex; align-items: center; gap: 6px; cursor: pointer; color: var(--dim); border-bottom: 1px solid transparent; }
  .pick:hover, .pick.sel { color: var(--text); }
  .pick.sel { border-bottom-color: var(--accent); }
  .pick input { width: 16px; height: 16px; padding: 0; border: 1px solid var(--line); border-radius: 50%; background: none; cursor: pointer; }
  .pick input::-webkit-color-swatch-wrapper { padding: 0; }
  .pick input::-webkit-color-swatch { border: none; border-radius: 50%; }
  input[type='range'] { width: 180px; accent-color: var(--accent); }
  .foot { padding: 9px 16px; border-top: 1px solid var(--line); background: var(--side); font-size: 11px; white-space: pre; overflow: hidden; text-overflow: ellipsis; }
</style>
