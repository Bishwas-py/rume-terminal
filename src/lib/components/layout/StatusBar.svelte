<script lang="ts">
  import { keyOf, tilde } from '$lib/os.svelte';
  import { workspace } from '$lib/state/workspace.svelte';
  import ThemeMenu from './ThemeMenu.svelte';
</script>

<footer class="status dim">
  {#if workspace.cur}<span class="clip">{tilde(workspace.cur.path)}</span>{/if}
  <span class="grow"></span><span>{keyOf('new_tab')} tab  {keyOf('keep')} keep  {keyOf('find')} find</span>
  <ThemeMenu />
</footer>

<style>
  .status > :global(*) { zoom: var(--panel-zoom, 1); }
  .status { position: relative; height: calc(24px * var(--panel-zoom, 1)); flex-shrink: 0; display: flex; align-items: center; gap: 16px; padding: 0 8px 0 14px; border-top: 1px solid var(--line); font-size: 11px; white-space: pre; }
</style>
