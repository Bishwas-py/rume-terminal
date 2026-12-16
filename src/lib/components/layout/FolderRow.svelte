<script lang="ts">
  import { svg } from '$lib/categories';
  import { digitKey, os } from '$lib/os.svelte';
  import { activityText } from '$lib/format';
  import { assetSrc } from '$lib/assets';
  import { clock } from '$lib/state/clock.svelte';
  import { workspace, type Folder } from '$lib/state/workspace.svelte';
  import { sessionTabs } from '$lib/state/session-tabs.svelte';
  import { appearance } from '$lib/state/appearance.svelte';
  import { overlays } from '$lib/state/overlays.svelte';
  import { handoff } from '$lib/state/handoff.svelte';
  import { dropOnFolder, folderMenu, hideFolder, select, show } from '$lib/state/navigation.svelte';

  let { f }: { f: Folder } = $props();
  const t = sessionTabs;
</script>

{#if f.missing}
<div class="folder gone" title={f.path}>
  <span class="noicon dim">{@html svg(f.category)}</span>
  <span class="meta">
    <span class="row"><b class="clip">{f.name}</b></span>
    <span class="tiny acts"><span class="dim">moved or deleted</span><button onclick={() => overlays.openSearch('project', f.name)}>find it</button><button onclick={() => hideFolder(f.path)}>remove</button></span>
  </span>
</div>
{:else}
<button
  class="folder"
  class:sel={f.path === workspace.current}
  class:live={!!t.tabs[f.path]}
  class:target={handoff.link?.to === f.path}
  draggable="true"
  title={f.path}
  ondragstart={(e) => { workspace.dragFrom = f.path; e.dataTransfer?.setData('text/plain', f.name); }}
  ondragend={() => (workspace.dragFrom = '')}
  ondragover={(e) => e.preventDefault()}
  ondrop={(e) => dropOnFolder(e, f)}
  oncontextmenu={(e) => folderMenu(e, f)}
  onclick={() => select(f.path)}
>
  {#if f.icon}<img src={assetSrc(f.icon)} alt="" />{:else}<span class="noicon dim">{@html svg(f.category)}</span>{/if}
  <span class="meta">
    <span class="row"><b class="clip">{f.name}</b></span>
    <span class="tiny clip" class:waiting={f.state === 'waiting'} class:running={f.state === 'running'}>{f.harness} {activityText(f, clock.now)}</span>
  </span>
</button>
{/if}
{#if !appearance.settings.combined_tabs && (t.tabs[f.path]?.length ?? 0) > 1}
  {#each t.tabs[f.path] as id, i (id)}
    {@const s = t.sess[id]}
    {@const status = t.tellOf(id)}
    <button class="sess" class:on={id === t.sid} onclick={() => show(id)} title={(f.path === workspace.current && digitKey(i)) || undefined}>
      <span class="dim">{i + 1}</span>
      <span class="clip">{#if status}<span class="tell" class:waiting={status === 'waiting'} class:running={status === 'running'}>●</span>{/if}{t.logs[id] || t.readers[id] ? t.titles[id] : t.names[id] ?? os.shell}</span>
      <span class="tiny" class:waiting={status === 'waiting'} class:running={status === 'running'}>{status === 'waiting' ? 'waiting on you' : status ?? (s ? activityText(s, clock.now) : '')}</span>
    </button>
  {/each}
{/if}

<style>
  .folder { width: 100%; display: flex; gap: 8px; align-items: flex-start; padding: 5px 8px; border-radius: var(--r); border-left: 2px solid transparent; }
  .folder:hover { background: var(--soft); }
  .folder.sel { background: var(--sel); border-left-color: var(--accent); }
  .folder.target { box-shadow: inset 0 0 0 1px var(--accent); }
  .folder.gone b { color: var(--dim); font-weight: 400; text-decoration: line-through; text-decoration-color: var(--line); }
  .folder.gone .acts { display: flex; gap: 10px; white-space: nowrap; overflow: hidden; }
  .folder.gone .acts button { color: var(--dim); border-bottom: 1px solid var(--line); }
  .folder.gone .acts button:hover { color: var(--text); border-bottom-color: var(--accent); }
  .sess { width: 100%; display: grid; grid-template-columns: 2ch 1fr auto; gap: 6px; align-items: baseline; padding: 2px 8px 2px 32px; border-radius: var(--r); text-align: left; }
  .sess:hover { background: var(--soft); }
  .sess.on { background: var(--sel); }
  .tell { margin-right: 1ch; color: var(--dim); font-size: 9px; vertical-align: 2px; }
  .folder img, .noicon { width: 16px; height: 16px; border-radius: 4px; flex-shrink: 0; margin-top: 2px; object-fit: cover; text-align: center; }
  .noicon :global(svg) { display: block; width: 14px; height: 14px; margin: 1px; }
  .folder.live b::after { content: ' ●'; color: var(--ok); font-size: 9px; vertical-align: 2px; }
  .meta { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .row { display: flex; gap: 6px; align-items: baseline; }
  .row b { flex: 1; font-weight: 600; }
  .waiting { color: var(--accent); }
  .running { color: var(--ok); }
</style>
