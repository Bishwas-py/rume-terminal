<script lang="ts">
  import type { Block } from './view';
  import { copier } from '$lib/copy.svelte';

  let { block }: { block: Extract<Block, { type: 'code' }> } = $props();
  const { is, copy } = copier();
</script>

<div class="block"><pre>{block.text}</pre><button class="dim small" onclick={() => copy(block.text)}>{is(block.text) ? 'copied' : 'copy'}</button></div>

<style>
  .block { position: relative; background: var(--soft); border: 1px solid var(--line); border-radius: 6px; user-select: text; line-height: 1.55; }
  pre { margin: 0; padding: 8px 64px 8px 10px; font: inherit; white-space: pre; overflow-x: auto; color: var(--accent); }
  button { position: absolute; top: 6px; right: 8px; }
  button:hover { color: var(--text); }
</style>
