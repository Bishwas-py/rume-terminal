<script lang="ts">
  import { sessionTabs } from '$lib/state/session-tabs.svelte';
  import { commandPicks } from '$lib/state/picks.svelte';

  const cp = commandPicks;
</script>

{#if cp.curPicks.length && cp.pickTop !== null}
  <div class="picks" style:top="{cp.pickTop}px" style:--row="{cp.rowH}px" role="listbox" aria-label="Suggested commands">
    {#each cp.curPicks as p, i (p.cmd)}
      <button role="option" aria-selected={i === cp.pickAt} class:on={i === cp.pickAt} onmouseenter={() => (cp.pickAt = i)} onclick={() => cp.putPick(sessionTabs.sid, p.cmd)}>
        <span class="mark">{i === cp.pickAt ? '›' : ''}</span><span class="cmd">{p.cmd}</span><span class="why">{p.why}</span>
      </button>
    {/each}
    <div class="foot"><span>↑↓ move</span><span>⏎ put on the prompt</span><span>esc close</span><span>↓ on an empty prompt reopens</span></div>
  </div>
{/if}

<style>
  .picks { position: absolute; left: 14px; width: min(72ch, calc(100% - 28px)); z-index: 2; display: flex; flex-direction: column;
    font: var(--term-font-size)/var(--row, 1.25) var(--term-font); color: var(--term-fg); background: var(--term-g); }
  .picks button { display: flex; gap: 2ch; width: 100%; min-width: 0; overflow: hidden; height: var(--row); align-items: center; white-space: pre; }
  .picks button.on { background: var(--term-sel); }
  .picks .mark { width: 2ch; flex-shrink: 0; color: var(--accent); text-align: center; }
  .picks .cmd { flex: 1 1 auto; min-width: 6ch; max-width: 100%; overflow: hidden; text-overflow: ellipsis; }
  .picks .why { flex: 0 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; padding-right: 1ch; color: var(--dim); }
  .picks .foot { display: flex; flex-wrap: wrap; column-gap: 2ch; line-height: var(--row); padding-left: 2ch; color: var(--dim); min-width: 0; }
  .picks .foot span { white-space: normal; overflow-wrap: anywhere; min-width: 0; max-width: 100%; }
  .cmd { display: flex; gap: 10px; align-items: baseline; justify-content: space-between; padding: 4px 0; min-width: 0; }
</style>
