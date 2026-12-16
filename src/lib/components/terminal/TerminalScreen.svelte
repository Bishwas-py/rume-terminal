<script lang="ts">
  import { keyOf } from '$lib/os.svelte';
  import { shellPath } from '$lib/format';
  import { ASSET } from '$lib/assets';
  import { droppedEntry } from '$lib/thoughts';
  import { register } from '$lib/state/terminals';
  import { workspace } from '$lib/state/workspace.svelte';
  import { sessionTabs } from '$lib/state/session-tabs.svelte';
  import { appearance } from '$lib/state/appearance.svelte';
  import { commandPicks } from '$lib/state/picks.svelte';
  import { overlays } from '$lib/state/overlays.svelte';
  import { bringSession } from '$lib/state/handoff.svelte';
  import { dropFromOutside, oncwd, openPrinted, pasteInto } from '$lib/state/navigation.svelte';
  import { intercept, onopen, onprompt, onsize } from '$lib/state/terminal-events.svelte';
  import Term from './Term.svelte';
  import TaskLog from './TaskLog.svelte';
  import Reader from '../reader/Reader.svelte';
  import CommandPicks from './CommandPicks.svelte';
  import FindBar from './FindBar.svelte';
  import HandoffPicker from './HandoffPicker.svelte';
  import IndexingProgress from './IndexingProgress.svelte';

  const ws = workspace;
  const t = sessionTabs;

  function onDrop(e: DragEvent) {
    e.preventDefault();
    e.stopPropagation();
    const current = ws.current;
    const entry = droppedEntry(e.dataTransfer);
    const asset = e.dataTransfer?.getData(ASSET);
    if (asset && current) pasteInto(current, `${shellPath(asset)} `);
    else if (entry && current) pasteInto(current, entry);
    else if (ws.dragFrom && current && ws.dragFrom !== current) bringSession(ws.dragFrom, current);
    else if (!ws.dragFrom && e.dataTransfer && current) dropFromOutside(e.dataTransfer, current);
  }
</script>

{#snippet findbox()}<FindBar />{/snippet}

<div class="screen" class:dropping={!!ws.dragFrom && ws.dragFrom !== ws.current} role="region" aria-label="Terminal" bind:clientHeight={commandPicks.screenH} ondragover={(e) => e.preventDefault()}
  ondropcapture={onDrop}>
  {#each Object.entries(t.tabs).flatMap(([folder, ids]) => ids.map((id) => ({ folder, id }))) as { folder, id } (id)}
      {#if t.logs[id]}
        <TaskLog path={t.logs[id].path} title={t.logs[id].title} visible={id === t.sid} />
      {:else if t.readers[id]}
        <Reader path={t.readers[id]} {folder} visible={id === t.sid} tools={overlays.finding && id === t.sid ? findbox : undefined} />
      {:else}
      <Term {id} visible={id === t.sid} {folder} icon={ws.icons[folder] ?? null} category={ws.folderAt(folder)?.category ?? 'folder'}
        harness={ws.harness} showRow={appearance.settings.prompt_row} {register} {onopen} {onsize} {onprompt} {oncwd} {intercept} onfile={openPrinted} />
      {/if}
  {/each}
  {#if overlays.indexing}
    <IndexingProgress steps={overlays.indexing} />
  {:else if !t.curTabs.length}
    <p class="empty dim">{ws.folders.length ? `pick a folder, or ${keyOf('new_tab')} for a shell here` : 'open a folder with + to start'}</p>
  {/if}

  <CommandPicks />

  {#if overlays.finding && !t.readers[t.sid]}<FindBar />{/if}

  <HandoffPicker />
</div>

<style>
  .screen { position: relative; flex: 1; min-height: 0; }
  .screen.dropping { box-shadow: inset 0 0 0 1px var(--accent); }
  .empty { position: absolute; inset: 0; display: grid; place-items: center; margin: 0; }
</style>
