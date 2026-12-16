<script lang="ts">
  import { os } from '$lib/os.svelte';
  import { overlays, SPIN } from '$lib/state/overlays.svelte';

  let { steps }: { steps: { label: string; detail: string }[] } = $props();
</script>

<div class="indexing" role="status" aria-live="polite">
  <p>{steps.length ? 'Rume is learning how you work' : 'opening your folders'}</p>
  {#each steps as s, i (i)}
    <p><span class="ok">✓</span> {s.label} <span class="dim">{s.detail}</span></p>
  {/each}
  <p><span class="accent">{SPIN[overlays.spin]}</span> <span class="dim">{steps.length < 6 ? 'reading…' : 'done'}</span></p>
  <p class="dim">everything stays on this {os.machine}. nothing is sent anywhere.</p>
</div>

<style>
  .indexing { position: absolute; inset: 0; padding: 18px 20px; font: var(--term-font-size, 13px)/1.7 var(--term-font, var(--mono)); background: var(--term-bg, var(--bg)); color: var(--term-fg, var(--text)); }
  .indexing p { margin: 0; }
  .indexing .ok { color: var(--ok); }
  .indexing .accent { color: var(--accent); }
</style>
