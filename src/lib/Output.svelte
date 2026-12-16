<script lang="ts">
  import { shape, marks } from '$lib/shape';
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { copier } from '$lib/copy.svelte';

  let { cmd, status, text, onfile }: { cmd: string; status: 'done' | 'failed' | 'running' | 'already'; text: string; onfile: (path: string) => void } = $props();
  const s = $derived(shape(text));
  const { is, copy } = copier();
</script>

{#snippet rich(line: string)}
  {@const m = marks(line)}
  <span class="line" class:current={m.current}>{#if m.current}<span class="mark">›</span>{/if}{#each m.segs as seg, i (i)}{#if seg.tag === 'path' || seg.tag === 'url'}<button class="t {seg.tag}" onclick={() => (seg.tag === 'path' ? onfile(seg.text) : openUrl(seg.text).catch(() => {}))}>{seg.text}</button>{:else if seg.tag}<span class="t {seg.tag}">{seg.text}</span>{:else}{seg.text}{/if}{/each}</span>
{/snippet}

<div class="out">
  <div class="top dim small">
    <code class="clip" title={cmd}>$ {cmd}</code>
    {#if text}<button class="dim" onclick={() => copy(text)}>{is(text) ? 'copied' : 'copy'}</button>{/if}
  </div>
  {#if status === 'failed'}<p class="failed">that didn't work{text ? ', here is what it said' : ''}</p>{/if}
  {#if status === 'running' || status === 'already'}
    <p class="dim">{text}</p>
  {:else if s.kind === 'pairs'}
    <div class="pairs">{#each s.rows as [k, v], i (i)}<span class="k">{k}</span>{@render rich(v)}{/each}</div>
  {:else if s.kind === 'table'}
    <table>
      {#if s.head}<thead><tr>{#each s.head as h, i (i)}<th>{h}</th>{/each}</tr></thead>{/if}
      <tbody>{#each s.rows as r, i (i)}<tr>{#each r as c, j (j)}<td>{@render rich(c)}</td>{/each}</tr>{/each}</tbody>
    </table>
  {:else if s.kind === 'paths'}
    <div class="lines">{#each s.items as p (p)}<button class="t path" onclick={() => onfile(p)}>{p}</button>{/each}</div>
  {:else if s.text}
    <div class="lines">{#each s.text.split('\n') as l, i (i)}{@render rich(l)}{/each}</div>
  {:else if status === 'done'}
    <p class="dim">done, nothing printed</p>
  {/if}
</div>

<style>
  .out { display: flex; flex-direction: column; gap: 8px; min-width: 0; flex: 1; }
  .top { display: flex; align-items: center; gap: 10px; }
  .top code { flex: 1; min-width: 0; font: inherit; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  p { margin: 0; }
  .failed { color: #e06c75; }
  .pairs, table, .lines { max-height: 320px; overflow: auto; user-select: text; line-height: 1.6; }
  .lines { display: flex; flex-direction: column; align-items: flex-start; }
  .line { white-space: pre-wrap; word-break: break-word; }
  .line.current { font-weight: 700; }
  .mark { color: var(--accent); margin-right: 8px; }
  .pairs { display: grid; grid-template-columns: max-content 1fr; gap: 3px 16px; }
  .k { color: var(--accent); }
  table { border-collapse: collapse; display: block; }
  th { text-align: left; color: var(--dim); font-weight: normal; position: sticky; top: 0; background: var(--side); }
  th, td { padding: 2px 16px 2px 0; white-space: nowrap; vertical-align: top; }
  td:not(:last-child) .line { white-space: pre; }
  .t.id { color: var(--accent); }
  .t.num { color: #d19a66; }
  .t.str { color: var(--ok); }
  .t.chip { color: var(--dim); background: var(--soft); border-radius: 4px; padding: 0 4px; }
  .t.bad { color: #e06c75; font-weight: 700; }
  .t.warn { color: #e5c07b; font-weight: 700; }
  .t.good { color: var(--ok); font-weight: 700; }
  button.t { padding: 0; text-align: left; font: inherit; text-decoration: underline; text-decoration-color: color-mix(in srgb, currentColor 35%, transparent); text-underline-offset: 3px; }
  button.t:hover { color: var(--accent); }
</style>
