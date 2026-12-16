<script lang="ts">
  import Value from './Value.svelte';
  import { CLICK, copies, takeActions } from './actions';
  import { labelOf, line, toneOf } from './kinds';
  import type { Value as Shown } from './view';
  import { clock } from '$lib/state/clock.svelte';
  import { copier } from '$lib/copy.svelte';

  let { value }: { value: Shown } = $props();
  const actions = takeActions();
  const { is, copy } = copier();
  const act = $derived(actions && CLICK[value.kind]);
  const label = $derived(labelOf(value, clock.now));
  const title = $derived(label !== value.text ? value.text : copies(value) ? (is(value.text) ? 'copied' : 'click to copy') : undefined);
  const look = $derived(`t ${value.kind}${value.kind === 'status' ? ` ${toneOf(value.text)}` : ''}`);
</script>

{#if value.kind === 'plain'}
  {@const l = line(value.text)}
  <span class="line" class:current={l.current}>{#if l.current}<span class="mark">›</span>{/if}{#each l.values as v, i (i)}{#if v.kind === 'plain'}{v.text}{:else}<Value value={v} />{/if}{/each}</span>
{:else if act && actions}
  <button class={look} {title} onclick={() => act(value, { ...actions, copy })}>{label}</button>
{:else}
  <span class={look} {title}>{label}</span>
{/if}

<style>
  .line { white-space: pre-wrap; word-break: break-word; }
  .line.current { font-weight: 700; }
  .mark { color: var(--accent); margin-right: 8px; }
  .commit { color: var(--accent); }
  .number, .duration { color: #d19a66; }
  .quote { color: var(--ok); }
  .ref, .branch { color: var(--dim); background: var(--soft); border-radius: 4px; padding: 0 4px; }
  .status { font-weight: 700; }
  .status.bad { color: var(--bad); }
  .status.warn { color: #e5c07b; }
  .status.good { color: var(--ok); }
  .time { text-decoration: underline dotted color-mix(in srgb, currentColor 45%, transparent); text-underline-offset: 3px; }
  .file, .folder, .url, .command { text-decoration: underline; text-decoration-color: color-mix(in srgb, currentColor 35%, transparent); text-underline-offset: 3px; }
  button:hover { color: var(--accent); }
  button.commit:hover { text-decoration: underline; text-underline-offset: 3px; }
  button.ref:hover, button.branch:hover { color: var(--text); background: var(--sel); }
</style>
