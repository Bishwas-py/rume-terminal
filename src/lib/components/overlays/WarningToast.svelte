<script lang="ts">
  import Keycaps from './Keycaps.svelte';

  let { text, last = '', combo, after }: { text: string; last?: string; combo: string; after: string } = $props();
</script>

<div class="quitwarn" role="alert"><span>{text}.{#if last}<span class="lastline dim">{last}</span>{/if}</span> <Keycaps {combo} /> <span class="dim">{after}</span></div>

<style>
  .quitwarn { position: fixed; top: 72px; left: 50%; transform: translateX(-50%); z-index: 60; max-width: calc(100vw - 32px); display: flex; align-items: center; gap: 8px;
    padding: 10px 14px; border: 1px solid var(--line); border-left: 2px solid var(--accent); border-radius: var(--r); background: var(--bg); box-shadow: 0 4px 16px var(--shade);
    white-space: nowrap; animation: rise 0.16s ease-out; }
  .quitwarn span:first-child { overflow: hidden; text-overflow: ellipsis; }
  .quitwarn .lastline { display: block; max-width: 70ch; overflow: hidden; text-overflow: ellipsis; margin-top: 2px; }
</style>
