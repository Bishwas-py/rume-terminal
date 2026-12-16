<script lang="ts">
  import type { Block } from './view';
  import { copier } from '$lib/copy.svelte';

  let { block }: { block: Extract<Block, { type: 'prose' }> } = $props();
  const { copy } = copier();
</script>

<div class="prose">
  {#each block.paras as segs, i (i)}
    <p>{#each segs as s, j (j)}{#if s.tag === 'code'}<button class="code" title="click to copy" onclick={() => copy(s.text)}>{s.text}</button>{:else if s.tag === 'bold'}<b>{s.text}</b>{:else}{s.text}{/if}{/each}</p>
  {/each}
</div>

<style>
  .prose { display: flex; flex-direction: column; gap: 10px; user-select: text; line-height: 1.55; }
  p { margin: 0; white-space: pre-line; word-break: break-word; }
  b { color: var(--text); font-weight: 700; }
  .code { font: inherit; padding: 0 5px; border-radius: 4px; background: var(--soft); color: var(--accent); }
  .code:hover { background: var(--sel); }
</style>
