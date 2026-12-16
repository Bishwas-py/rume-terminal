<script lang="ts">
  import { overlays } from '$lib/state/overlays.svelte';
</script>

{#if overlays.ctx}
  {@const ctx = overlays.ctx}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="ctxback" onpointerdown={() => (overlays.ctx = null)} oncontextmenu={(e) => { e.preventDefault(); overlays.ctx = null; }}></div>
  <div class="ctx" role="menu" tabindex="-1" bind:this={overlays.ctxEl} style:left="{ctx.x}px" style:top="{ctx.y}px" onkeydown={overlays.ctxKey}>
    {#each ctx.items as it, i (i)}
      {#if it === 'sep'}<hr />{:else}
        <button role="menuitem" disabled={it.disabled} onclick={() => { overlays.ctx = null; it.action(); }}>
          <span>{it.label}</span>{#if it.keys}<span class="dim">{it.keys}</span>{/if}
        </button>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .ctxback { position: fixed; inset: 0; z-index: 90; }
  .ctx { position: fixed; z-index: 91; min-width: 220px; padding: 4px; background: var(--side); border: 1px solid var(--line); border-radius: var(--r, 6px);
    box-shadow: 0 8px 24px var(--shade); font: var(--ui-size, 12px)/1.4 var(--ui-font, var(--mono)); outline: none; }
  .ctx button { width: 100%; display: flex; justify-content: space-between; gap: 24px; padding: 5px 10px; border-radius: 4px; text-align: left; color: var(--text); white-space: nowrap; }
  .ctx button:hover:not(:disabled), .ctx button:focus-visible { background: var(--sel); outline: none; }
  .ctx button:disabled { color: var(--dim); opacity: 0.6; }
  .ctx hr { border: 0; border-top: 1px solid var(--line); margin: 4px 6px; }
</style>
