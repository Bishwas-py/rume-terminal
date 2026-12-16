<script lang="ts">
  import { isKeyLabel } from '$lib/os.svelte';
  import { tooltipAt } from '$lib/placement';
  import { overlays } from '$lib/state/overlays.svelte';
  import Keycaps from './Keycaps.svelte';

  function besideCursor(node: HTMLElement, at: { x: number; y: number }) {
    const place = ({ x, y }: { x: number; y: number }) => {
      const { left, top } = tooltipAt(x, y, { width: node.offsetWidth, height: node.offsetHeight }, { width: innerWidth, height: innerHeight });
      node.style.left = `${left}px`;
      node.style.top = `${top}px`;
    };
    place(at);
    return { update: place };
  }
</script>

{#if overlays.tip?.text}
  {@const tip = overlays.tip}
  <div class="tip" role="tooltip" use:besideCursor={{ x: tip.x, y: tip.y }}>
    {#if isKeyLabel(tip.text)}<Keycaps combo={tip.text} />{:else}{tip.text}{/if}
  </div>
{/if}

<style>
  .tip { position: fixed; z-index: 50; max-width: 320px; padding: 3px 8px; border: 1px solid var(--line); border-radius: var(--r); background: var(--bg);
    color: var(--text); font-size: 11px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; pointer-events: none; box-shadow: 0 2px 8px var(--shade);
    display: flex; align-items: center; gap: 4px; }
</style>
