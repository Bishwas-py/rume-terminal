<script lang="ts">
  import Value from './Value.svelte';
  import type { Block } from './view';

  let { block }: { block: Extract<Block, { type: 'record' }> } = $props();
</script>

<div class="pairs">{#each block.fields as f, i (i)}<span class="k">{f.name}</span><Value value={f.value} />{/each}</div>

<style>
  .pairs { display: grid; grid-template-columns: max-content 1fr; justify-items: start; gap: 3px 16px; max-height: 320px; overflow: auto; user-select: text; line-height: 1.6; }
  .k { color: var(--accent); }
</style>
