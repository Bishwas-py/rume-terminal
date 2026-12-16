<script lang="ts">
  import { base as nameOf } from '$lib/paths';
  import { notices, openNotice } from '$lib/state/notices.svelte';
</script>

{#if notices.notice}
  {@const n = notices.notice}
  <div class="donebar" role="status" aria-live="polite">
    {#if n.kind === 'open'}
      <span class="ok">›</span>
      <span class="what">{n.request}</span>
      <button onclick={() => openNotice(n)}>open {nameOf(n.path)}?</button>
    {:else if n.kind === 'ready'}
      <span class="ok">›</span>
      <span class="what">{n.later.request}</span>
      <span class="dim">ready</span>
      <button onclick={() => openNotice(n)}>perform?</button>
    {:else}
      <span class={n.run.ok ? 'ok' : 'bad'}>{n.run.ok ? '✓' : '✗'}</span>
      <span class="what">{n.run.title}</span>
      <span class="dim">{n.run.ok ? 'done' : 'failed'}</span>
      <button onclick={() => openNotice(n)}>open</button>
    {/if}
    <button class="dim" onclick={() => (notices.notice = null)} aria-label="Dismiss">×</button>
  </div>
{/if}

<style>
  .donebar { position: fixed; right: 16px; bottom: calc(34px * var(--panel-zoom, 1)); z-index: 70; zoom: var(--panel-zoom, 1); display: flex; align-items: center; gap: 10px; max-width: min(520px, 60vw); padding: 8px 10px 8px 12px; background: var(--side-g, var(--bg)); border: 1px solid var(--line); border-radius: var(--r); box-shadow: 0 6px 24px var(--shade); }
  .donebar .what { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .donebar .ok { color: var(--ok); }
  .donebar .bad { color: var(--bad); }
  .donebar button { cursor: pointer; padding: 2px 6px; border-radius: var(--r); }
  .donebar button:hover { background: var(--soft); color: var(--text); }
</style>
