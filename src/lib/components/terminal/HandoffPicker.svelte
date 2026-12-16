<script lang="ts">
  import { base as nameOf } from '$lib/paths';
  import { clock } from '$lib/state/clock.svelte';
  import { handoff, handOver } from '$lib/state/handoff.svelte';
</script>

{#if handoff.link}
  {@const link = handoff.link}
  <div class="handoff" role="dialog" aria-label="Hand over a session">
    <div><span class="mark">❯</span> which <b>{nameOf(link.from)}</b> session should <b>{nameOf(link.to)}</b> read?</div>
    <div class="sessions" role="listbox" aria-label="Which session">
      {#each handoff.choices ?? [] as c (c.key)}
        <button class:on={c.key === handoff.chosen} role="option" aria-selected={c.key === handoff.chosen} onclick={() => { handoff.chosen = c.key; handOver(); }}>
          <span class="mark">{c.key === handoff.chosen ? '❯' : ''}</span><span class="clip">{c.name}</span><span class="dim">{c.key === 'path' ? 'just the path' : clock.ago(c.at)}</span>
        </button>
      {:else}
        <div class="dim">  looking for sessions…</div>
      {/each}
    </div>
    <div class="dim">  ↑↓ pick   ⏎ or click to send it   esc cancel</div>
  </div>
{/if}

<style>
  .handoff { position: absolute; left: 0; right: 0; bottom: 0; z-index: 3; display: flex; flex-direction: column; padding: 6px 14px 8px; background: var(--term-bg); border-top: 1px solid var(--line); color: var(--term-fg); font: var(--term-font-size)/1.6 var(--term-font); white-space: pre; }
  .handoff .mark { color: var(--accent); }
  .sessions { display: flex; flex-direction: column; max-height: 10lh; overflow-y: auto; margin: 2px 0; }
  .sessions button { display: grid; grid-template-columns: 2ch 1fr auto; gap: 1ch; width: 100%; padding-right: 1ch; text-align: left; font: inherit; color: inherit; }
  .sessions button:hover { background: color-mix(in srgb, var(--term-sel) 50%, transparent); }
  .sessions button.on { background: var(--term-sel); }
</style>
