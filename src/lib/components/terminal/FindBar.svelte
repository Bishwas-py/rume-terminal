<script lang="ts">
  import { overlays } from '$lib/state/overlays.svelte';

  const autofocus = (node: HTMLInputElement) => node.focus();
</script>

<div class="findbar">
  <span class="dim">find</span>
  <input use:autofocus bind:value={overlays.findQ} aria-label="Find" autocomplete="off" autocapitalize="off" spellcheck="false"
    onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); overlays.findNext(e.shiftKey); } if (e.key === 'Escape') { e.preventDefault(); overlays.closeAndFocus(() => (overlays.finding = false)); } }} />
  <span class="dim">↵ next ⇧↵ back</span>
</div>

<style>
  .findbar { position: absolute; top: 0; right: 14px; display: flex; align-items: center; gap: 10px; padding: 4px 8px; background: var(--side); border: 1px solid var(--line); border-top: none; z-index: 3; }
  .findbar input { width: 200px; border: none; background: transparent; }
</style>
