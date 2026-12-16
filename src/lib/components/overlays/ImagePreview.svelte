<script lang="ts">
  import { assetSrc } from '$lib/assets';
  import { overlays } from '$lib/state/overlays.svelte';
</script>

{#if overlays.preview}
  <button class="preview" aria-label="Close preview" onclick={() => (overlays.preview = null)}><img src={assetSrc(overlays.preview)} alt="" /></button>
{/if}

<style>
  .preview { position: fixed; inset: 0; z-index: 60; display: grid; place-items: center; padding: 40px; background: rgba(0, 0, 0, 0.72); cursor: zoom-out; }
  .preview img { max-width: 100%; max-height: 100%; border-radius: var(--r); box-shadow: 0 8px 32px var(--shade); }
</style>
