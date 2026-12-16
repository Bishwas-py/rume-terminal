<script lang="ts">
  import type { Snippet } from 'svelte';

  let { title, children }: { title: string; children?: Snippet } = $props();
</script>

<div class="head"><h2>{title}</h2>{@render children?.()}</div>

<style>
  .head { display: flex; justify-content: space-between; align-items: center; gap: 8px; padding: 0 8px 6px; }
  h2 { margin: 0; font-size: inherit; font-weight: 400; color: var(--dim); white-space: nowrap; }
  h2::before { content: '# '; }
</style>
