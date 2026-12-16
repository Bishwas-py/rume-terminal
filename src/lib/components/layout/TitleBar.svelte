<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { svg } from '$lib/categories';
  import { keyOf, os } from '$lib/os.svelte';
  import { assetSrc } from '$lib/assets';
  import { workspace } from '$lib/state/workspace.svelte';
  import { sessionTabs } from '$lib/state/session-tabs.svelte';
  import { panels } from '$lib/state/panels.svelte';
  import { overlays } from '$lib/state/overlays.svelte';
  import { quit } from '$lib/state/notices.svelte';
  import Keycaps from '../overlays/Keycaps.svelte';

  const cur = $derived(workspace.cur);
</script>

<header data-tauri-drag-region={os.controls ? 'deep' : ''} class:selfdrawn={os.controls}>
  <div class="seg panels">
    <button class:on={panels.navOn} aria-pressed={panels.navOn} onclick={() => panels.toggle('nav')} title={keyOf('toggle_nav')}>folders</button>
  </div>
  <div class="title" data-tauri-drag-region={os.controls ? 'deep' : ''}>
    {#if cur}{#if cur.icon}<img class="ticon" src={assetSrc(cur.icon)} alt="" />{:else if !cur.root}<span class="ticon dim">{@html svg(cur.category)}</span>{/if}{cur.name} <span class="dim">{[cur.harness, sessionTabs.sizes[sessionTabs.sid]?.join('×')].filter(Boolean).join('  ')}</span>{/if}
  </div>
  <button class="searchbar" onclick={() => overlays.openSearch()}>
    <span><span class="long">search folders, commands, files</span><span class="short">search</span></span>
    <Keycaps combo={keyOf('search')} />
  </button>
  <div class="seg panels">
    <button class:on={panels.asideOn} aria-pressed={panels.asideOn} onclick={() => panels.toggle('aside')} title={keyOf('toggle_aside')}>log</button>
  </div>
  {#if os.controls}
    <div class="wins">
      <button onclick={() => getCurrentWindow().minimize()} aria-label="Minimize"><svg viewBox="0 0 10 10" width="10" height="10" aria-hidden="true"><path d="M0 5.5h10" stroke="currentColor"/></svg></button>
      <button onclick={() => getCurrentWindow().toggleMaximize()} aria-label={panels.maximized ? 'Restore' : 'Maximize'}><svg viewBox="0 0 10 10" width="10" height="10" aria-hidden="true">
        {#if panels.maximized}<path d="M2.5 2.5v-2h7v7h-2" fill="none" stroke="currentColor"/><rect x="0.5" y="2.5" width="7" height="7" fill="none" stroke="currentColor"/>{:else}<rect x="0.5" y="0.5" width="9" height="9" fill="none" stroke="currentColor"/>{/if}
      </svg></button>
      <button class="shut" onclick={quit} aria-label="Close"><svg viewBox="0 0 10 10" width="10" height="10" aria-hidden="true"><path d="M0.5 0.5l9 9M9.5 0.5l-9 9" stroke="currentColor"/></svg></button>
    </div>
  {/if}
</header>

<style>
  header > * { zoom: var(--panel-zoom, 1); }
  header { height: calc(38px * var(--panel-zoom, 1)); flex-shrink: 0; display: flex; align-items: center; gap: 12px; padding: 0 10px 0 84px; background: var(--side-g); border-bottom: 1px solid var(--line); }
  header.selfdrawn { padding: 0 0 0 10px; }
  .wins { display: flex; align-self: stretch; margin-left: 6px; }
  .wins button { width: 44px; display: grid; place-items: center; border: 0; border-radius: 0; background: none; color: var(--dim); cursor: pointer; }
  .wins button:hover { background: var(--line); color: var(--text); }
  .wins .shut:hover { background: #c42b1c; color: #fff; }
  .title { flex: 1; text-align: center; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ticon { display: inline-block; width: 14px; height: 14px; margin-right: 7px; vertical-align: -2px; border-radius: 3px; object-fit: cover; }
  .ticon :global(svg) { display: block; width: 14px; height: 14px; }
  .searchbar { width: 280px; height: 24px; display: flex; align-items: center; gap: 8px; padding: 0 4px 0 8px; border-radius: var(--r); border: 1px solid var(--line); background: var(--bg); color: var(--dim); }
  .searchbar:hover { color: var(--text); }
  .searchbar > span:first-child { flex: 1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .searchbar { width: clamp(150px, 24vw, 300px); }
  .searchbar .short { display: none; }
  .panels button { font-size: 11px; }
  @media (max-width: 1100px) { .title .dim { display: none; } }
  @media (max-width: 950px) { .searchbar .long { display: none; } .searchbar .short { display: inline; } }
  @media (max-width: 700px) { header { gap: 6px; } .searchbar :global(.keys) { display: none; } .searchbar { width: 90px; } }
</style>
