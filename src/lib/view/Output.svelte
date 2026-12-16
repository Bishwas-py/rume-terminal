<script lang="ts">
  import View from './View.svelte';
  import { runView, type Ran } from './shape';
  import type { Actions } from './actions';
  import { copier } from '$lib/copy.svelte';

  let { ran, actions }: { ran: Ran; actions: Actions } = $props();
  const { is, copy } = copier();
</script>

<div class="out">
  <div class="top dim small">
    <code class="clip" title={ran.cmd}>$ {ran.cmd}</code>
    {#if ran.text}<button class="dim" onclick={() => copy(ran.text)}>{is(ran.text) ? 'copied' : 'copy'}</button>{/if}
  </div>
  <View view={runView(ran)} {actions} />
</div>

<style>
  .out { display: flex; flex-direction: column; gap: 8px; min-width: 0; flex: 1; }
  .top { display: flex; align-items: center; gap: 10px; }
  .top code { flex: 1; min-width: 0; font: inherit; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .top button:hover { color: var(--text); }
</style>
