<script lang="ts">
  import { caps } from '$lib/os.svelte';

  let { combo }: { combo: string } = $props();
</script>

<span class="keys">{#each caps(combo) as k, i}{#if i}<span class="plus">+</span>{/if}<kbd>{k}</kbd>{/each}</span>

<style>
  .keys { display: inline-flex; align-items: center; gap: 4px; flex-shrink: 0; }
  .keys kbd { min-width: 18px; height: 18px; padding: 0 4px; display: inline-grid; place-items: center; border: 1px solid var(--line);
    border-bottom-width: 2px; border-radius: var(--r); background: var(--soft); color: var(--text); font: 11px/1 var(--ui-font); }
  .keys .plus { color: var(--dim); }
</style>
