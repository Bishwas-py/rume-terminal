<script lang="ts">
  import { prose } from '$lib/view/shape';
  import { copier } from '$lib/copy.svelte';

  let { text }: { text: string } = $props();
  const blocks = $derived(prose(text));
  const { is, copy } = copier();
</script>

<div class="prose">
  {#each blocks as b, i (i)}
    {#if b.kind === 'code'}
      <div class="block"><pre>{b.text}</pre><button class="dim small" onclick={() => copy(b.text)}>{is(b.text) ? 'copied' : 'copy'}</button></div>
    {:else}
      <p>{#each b.segs as s, j (j)}{#if s.tag === 'code'}<button class="code" title="click to copy" onclick={() => copy(s.text)}>{s.text}</button>{:else if s.tag === 'bold'}<b>{s.text}</b>{:else}{s.text}{/if}{/each}</p>
    {/if}
  {/each}
</div>

<style>
  .prose { display: flex; flex-direction: column; gap: 10px; user-select: text; line-height: 1.55; }
  p { margin: 0; white-space: pre-line; word-break: break-word; }
  b { color: var(--text); font-weight: 700; }
  .code { font: inherit; padding: 0 5px; border-radius: 4px; background: var(--soft); color: var(--accent); }
  .code:hover { background: var(--sel); }
  .block { position: relative; background: var(--soft); border: 1px solid var(--line); border-radius: 6px; }
  .block pre { margin: 0; padding: 8px 64px 8px 10px; font: inherit; white-space: pre-wrap; word-break: break-word; color: var(--accent); }
  .block button { position: absolute; top: 6px; right: 8px; }
</style>
