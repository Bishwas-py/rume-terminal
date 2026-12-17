<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { ASSET, assetSrc, type Asset } from '$lib/assets';
  import { copyText } from '$lib/copy.svelte';
  import { os } from '$lib/os.svelte';
  import { ago, bytes } from '$lib/format';

  let { list, folder, now, picked = $bindable('') }: { list: Asset[]; folder: string; now: number; picked?: string } = $props();
  let copied = $state(false);
  let failed = $state('');
  const sel = $derived(list.find((a) => a.path === picked) ?? list[0]);
  const open = (path: string, reveal = false) =>
    invoke('open_file', { path, reveal }).then(() => (failed = ''), (e) => (failed = String(e) || "couldn't open it"));
  const src = (a: Asset) => assetSrc(a.path, a.at);
</script>

{#if !list.length}
  <p class="dim">images, PDFs, video and audio the agent in this tab makes show up here.</p>
{:else}
  <div class="grid">
    {#each list as a (a.path)}
      <button class="thumb" class:picked={sel?.path === a.path} draggable="true"
        ondragstart={(e) => { e.dataTransfer?.setData(ASSET, a.path); e.dataTransfer?.setData('text/plain', a.path); }}
        onclick={() => { picked = a.path; copied = false; failed = ''; }} ondblclick={() => open(a.path)} aria-label={a.name}>
        <span class="pic">
          {#if a.kind === 'image'}<img src={src(a)} alt="" loading="lazy" onerror={(e) => ((e.currentTarget as HTMLElement).closest('.thumb') as HTMLElement)?.remove()} />
          {:else if a.kind === 'video' && a.poster}<img src={assetSrc(a.poster, a.at)} alt="" loading="lazy" /><span class="play" aria-hidden="true"><svg viewBox="0 0 10 10" width="10" height="10"><path d="M2.5 1.5v7l6-3.5z" fill="currentColor" /></svg></span>
          {:else if a.kind === 'video'}<video src={src(a)} muted preload="metadata"></video>
          {:else}<span class="dim">.{a.name.split('.').pop() ?? ''}</span>{/if}
        </span>
        <span class="clip tiny">{a.name}</span>
      </button>
    {/each}
  </div>
  {#if sel}
    <div class="detail">
      <b>{sel.name}</b>
      <span class="dim">{bytes(sel.size)}, {ago(sel.at, now)}</span>
      {#if sel.by}<span class="dim label">made by</span><span>› {sel.by}</span>{/if}
      <span class="dim label">where</span><span class="clip">{sel.path.replace(folder + '/', '')}</span>
      <div class="actions">
        <button class="do main" onclick={() => open(sel.path)}>open</button>
        <button class="do" onclick={() => open(sel.path, true)}>{os.files.toLowerCase()}</button>
        <button class="do" onclick={() => { copyText(sel.path); copied = true; }}>{copied ? 'copied' : 'copy path'}</button>
      </div>
      {#if failed}<span class="failed tiny">{failed}</span>{/if}
    </div>
  {/if}
{/if}

<style>
  .failed { color: var(--bad); }
  .grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; }
  .thumb { display: flex; flex-direction: column; gap: 4px; }
  .pic { position: relative; aspect-ratio: 3 / 4; border-radius: var(--r); overflow: hidden; background: var(--soft); display: grid; place-items: center; box-shadow: 0 0 0 1px var(--line), 0 1px 4px var(--shade); }
  .play { position: absolute; width: 26px; height: 26px; border-radius: 50%; background: rgba(0, 0, 0, .55); color: #fff; display: grid; place-items: center; pointer-events: none; }
  .thumb:hover .pic { box-shadow: 0 0 0 1px var(--dim), 0 1px 4px var(--shade); }
  .thumb.picked .pic { box-shadow: 0 0 0 2px var(--accent), 0 1px 4px var(--shade); }
  .pic img, .pic video { width: 100%; height: 100%; object-fit: cover; }
  .detail { display: flex; flex-direction: column; gap: 2px; user-select: text; }
  .label { margin-top: 6px; }
  .actions { display: flex; gap: 1ch; flex-wrap: wrap; margin-top: 8px; }
</style>
