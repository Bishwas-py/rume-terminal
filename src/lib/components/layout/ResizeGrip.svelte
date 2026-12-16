<script lang="ts">
  import { panels } from '$lib/state/panels.svelte';

  let { side, label, title = 'drag to resize, double click to reset' }: { side: 'nav' | 'aside'; label: string; title?: string } = $props();
</script>

<div class="grip" role="separator" aria-orientation="vertical" aria-label={label} {title}
  onpointerdown={(e) => panels.resize(e, side)} ondblclick={() => panels.resetWidth(side)}></div>

<style>
  .grip { position: absolute; top: 0; bottom: 0; right: -3px; width: 6px; z-index: 5; cursor: col-resize; }
  .grip:hover { background: var(--line); }
  :global(aside) > .grip { right: auto; left: -3px; }
</style>
