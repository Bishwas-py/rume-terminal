<script lang="ts">
  import Value from './Value.svelte';
  import type { Block } from './view';

  let { block }: { block: Extract<Block, { type: 'table' }> } = $props();
  const right = (i: number) => ['number', 'duration'].includes(block.columns[i]?.kind);
</script>

<table>
  {#if block.columns.some((c) => c.name)}<thead><tr>{#each block.columns as c, i (i)}<th class:right={right(i)}>{c.name}</th>{/each}</tr></thead>{/if}
  <tbody>{#each block.rows as r, i (i)}<tr>{#each r as v, j (j)}<td class:right={right(j)}><Value value={v} /></td>{/each}</tr>{/each}</tbody>
</table>

<style>
  table { border-collapse: collapse; display: block; max-height: 320px; overflow: auto; user-select: text; line-height: 1.6; }
  th { text-align: left; color: var(--dim); font-weight: normal; position: sticky; top: 0; background: var(--side); }
  th, td { padding: 2px 16px 2px 0; white-space: nowrap; vertical-align: top; }
  .right { text-align: right; }
  td :global(.line) { white-space: pre; }
  td:last-child { white-space: normal; }
  td:last-child :global(.line) { white-space: pre-wrap; }
</style>
