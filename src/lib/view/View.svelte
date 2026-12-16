<script lang="ts">
  import { untrack } from 'svelte';
  import View from './View.svelte';
  import Table from './Table.svelte';
  import Record from './Record.svelte';
  import List from './List.svelte';
  import Prose from './Prose.svelte';
  import Code from './Code.svelte';
  import { giveActions, type Actions } from './actions';
  import type { View as Shown } from './view';

  let { view, actions }: { view: Shown; actions?: Actions } = $props();
  const given = untrack(() => actions);
  if (given) giveActions(given);
</script>

<div class="view">
  {#each view as b, i (i)}
    {#if b.type === 'section'}
      <details open={!b.folded}><summary>{b.title}</summary><View view={b.blocks} /></details>
    {:else if b.type === 'table'}
      <Table block={b} />
    {:else if b.type === 'record'}
      <Record block={b} />
    {:else if b.type === 'list'}
      <List block={b} />
    {:else if b.type === 'prose'}
      <Prose block={b} />
    {:else if b.type === 'code'}
      <Code block={b} />
    {:else}
      <p class="note {b.tone}">{b.text}</p>
    {/if}
  {/each}
</div>

<style>
  .view { display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  details { display: flex; flex-direction: column; gap: 4px; }
  summary { list-style: none; color: var(--dim); cursor: pointer; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  summary::-webkit-details-marker { display: none; }
  summary::before { content: '▸ '; color: var(--accent); }
  details[open] > summary::before { content: '▾ '; }
  summary:hover { color: var(--text); }
  details > :global(.view) { padding-left: 12px; border-left: 1px solid var(--line); margin-top: 4px; }
  .note { margin: 0; }
  .bad { color: var(--bad); }
  .warn { color: #e5c07b; }
  .good { color: var(--ok); }
  .dim { color: var(--dim); }
</style>
