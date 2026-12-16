<script lang="ts">
  import { flip } from 'svelte/animate';
  import { keyOf, os, tilde } from '$lib/os.svelte';
  import { base as nameOf, parentOf } from '$lib/paths';
  import { moveMs, workspace } from '$lib/state/workspace.svelte';
  import { overlays } from '$lib/state/overlays.svelte';
  import { addFolder } from '$lib/state/navigation.svelte';
  import Keycaps from '../overlays/Keycaps.svelte';
  import ResizeGrip from './ResizeGrip.svelte';
  import SectionHead from './SectionHead.svelte';
  import FolderRow from './FolderRow.svelte';

  const ws = workspace;
</script>

<nav aria-label="Folders" onmouseenter={() => { ws.navHover = true; ws.hold(); }} onmouseleave={() => { ws.navHover = false; ws.hold(400); }}>
  <ResizeGrip side="nav" label="Resize folders" />
  <div class="roots">
    <button class="root" onclick={() => overlays.openSearch('project')} title={ws.projectRoots.map((r) => tilde(r.path)).join('\n') || 'find projects'}>
      {#if ws.projectRoots[0]}
        <span class="dim">{tilde(ws.projectRoots[0].path).slice(0, -ws.projectRoots[0].name.length)}</span><b class="clip">{ws.projectRoots[0].name}</b>
        {#if ws.projectRoots.length > 1}<span class="dim">+{ws.projectRoots.length - 1}</span>{/if}
      {:else}<b class="clip">projects</b>{/if}
      <Keycaps combo={keyOf('browse')} />
      <span class="dim">›</span>
    </button>
  </div>
  <SectionHead title="folders"><button class="add" onclick={addFolder} aria-label="Add a folder" data-tip={`choose a folder in ${os.files}`}>+</button></SectionHead>
  {#if ws.followed.length}
    <div class="followed tiny">
      <p>{#each ws.followed as [from, to], i (from)}{#if i}<br />{/if}<b>{nameOf(to)}</b> moved to {tilde(parentOf(to, nameOf(to)))}, so Rume followed it.{/each}</p>
      <button onclick={() => (ws.followed = [])} aria-label="Dismiss">×</button>
    </div>
  {/if}
  <div class="folders">
    {#each ws.list as f (f.path)}
      <div class="item" animate:flip={{ duration: moveMs }}>
        <FolderRow {f} />
      </div>
    {/each}
  </div>
  <p class="hint dim tiny">{ws.list.length ? 'drag a folder into the terminal to bring its last session along' : `${keyOf('browse')} to add your projects`}</p>
</nav>

<style>
  nav { zoom: var(--panel-zoom, 1); }
  nav { position: relative; width: calc(var(--nav-w) / var(--panel-zoom, 1)); flex-shrink: 1; min-width: 150px; background: var(--side-g); border-right: 1px solid var(--line); padding: 10px 6px; display: flex; flex-direction: column; min-height: 0; }
  .roots { display: flex; flex-direction: column; padding-bottom: 8px; margin-bottom: 8px; border-bottom: 1px solid var(--line); }
  .root { display: flex; align-items: center; gap: 2px; padding: 5px 8px; border-radius: var(--r); }
  .root:hover { background: var(--soft); }
  .root b { flex: 1; font-weight: 600; }
  .root :global(.keys) { margin-right: 6px; }
  .add { width: 20px; height: 20px; border-radius: var(--r); text-align: center; color: var(--dim); }
  .add:hover { background: var(--soft); color: var(--text); }
  .folders { overflow-y: auto; flex: 1; min-height: 0; }
  .followed { margin: 0 8px 6px; padding: 6px 8px; border-left: 2px solid var(--ok); background: var(--soft); border-radius: var(--r); display: flex; gap: 8px; align-items: flex-start; }
  .followed p { margin: 0; flex: 1; }
  .followed button { color: var(--dim); }
  .hint { margin: 8px 8px 0; line-height: 1.45; }
</style>
