<script lang="ts">
  import Value from './Value.svelte';
  import type { Block } from './view';

  let { block }: { block: Extract<Block, { type: 'list' }> } = $props();
</script>

<div class="lines">{#each block.items as v, i (i)}<Value value={v} />{/each}</div>

<style>
  .lines { display: flex; flex-direction: column; align-items: flex-start; max-height: 320px; overflow: auto; user-select: text; line-height: 1.6; }
</style>
