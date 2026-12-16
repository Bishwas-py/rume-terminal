<script lang="ts">
  import { openPath } from '@tauri-apps/plugin-opener';
  import { keyOf } from '$lib/os.svelte';
  import { appearance } from '$lib/state/appearance.svelte';
  import { editTheme } from '$lib/state/navigation.svelte';

  const a = appearance;
</script>

<button class="themebtn" onclick={() => (a.themeOpen = !a.themeOpen)} aria-expanded={a.themeOpen} title={keyOf('settings')}>theme {a.themes.current}</button>
{#if a.themeOpen}
  <div class="themes" role="menu">
    {#each a.themes.list as t (t)}
      <button role="menuitemradio" aria-checked={t === a.themes.current} class:on={t === a.themes.current} onclick={() => a.applyTheme(t)}><span class="mark">{t === a.themes.current ? '›' : ' '}</span>{t}</button>
    {/each}
    <div class="sep"></div>
    {#if a.agent}<button role="menuitem" onclick={editTheme}>change the look with {a.agent}</button>{/if}
    <button role="menuitem" onclick={() => { a.themeOpen = false; a.copyTheme(a.themes.current); }}>copy as a new theme</button>
    <button role="menuitem" onclick={a.installTheme}>import a theme (iTerm, Ghostty, Alacritty, VS Code, css)…</button>
    <button role="menuitem" onclick={() => { a.themeOpen = false; openPath(a.themes.dir); }}>open the themes folder</button>
  </div>
{/if}

<style>
  .themebtn { color: var(--dim); }
  .themebtn:hover { color: var(--text); }
  .themes { position: absolute; right: 8px; bottom: 26px; min-width: 240px; display: flex; flex-direction: column; padding: 4px 0; background: var(--side); border: 1px solid var(--line); color: var(--text); font-size: var(--ui-size); z-index: 5; }
  .themes button { padding: 3px 10px 3px 0; white-space: pre; }
  .themes button[role='menuitem'] { padding-left: 2ch; }
  .themes button:hover { background: var(--soft); }
  .themes .mark { display: inline-block; width: 2ch; text-align: center; color: var(--accent); }
  .sep { height: 1px; background: var(--line); margin: 4px 0; }
</style>
