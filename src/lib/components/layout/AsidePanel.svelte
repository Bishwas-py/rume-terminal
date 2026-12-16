<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { base as nameOf } from '$lib/paths';
  import { duration, timeOfDay } from '$lib/format';
  import { assetSrc } from '$lib/assets';
  import { carryEntry, segments } from '$lib/thoughts';
  import { clock } from '$lib/state/clock.svelte';
  import { workspace } from '$lib/state/workspace.svelte';
  import { sessionTabs } from '$lib/state/session-tabs.svelte';
  import { panels } from '$lib/state/panels.svelte';
  import { thoughtLog } from '$lib/state/thought-log.svelte';
  import { folderActivity } from '$lib/state/folder-activity.svelte';
  import { overlays } from '$lib/state/overlays.svelte';
  import { expand, select } from '$lib/state/navigation.svelte';
  import Files from '../assets/Files.svelte';
  import ResizeGrip from './ResizeGrip.svelte';
  import SectionHead from './SectionHead.svelte';
  import ThoughtComposer from './ThoughtComposer.svelte';

  const ws = workspace;
  const activity = folderActivity;
  const tabNumber = (tab: string) => sessionTabs.barTabs.indexOf(tab) + 1;
</script>

<aside aria-label="Log and assets">
  <ResizeGrip side="aside" label="Resize log" />
  {#if ws.cur?.said}
    <section class="said">
      <SectionHead title="last time" />
      <p>{ws.cur.said}</p>
    </section>
  {/if}
  <section class="log">
    <SectionHead title="log"><span class="dim tiny">drag a thought into any terminal</span></SectionHead>
    <ThoughtComposer />
    <div class="entries">
      {#each thoughtLog.days as [day, entries] (day)}
        <h3 class="dim">{day}</h3>
        {#each entries ?? [] as e (e.at + e.text)}
          <div class="entry" role="listitem" draggable="true"
            ondragstart={(ev) => { ws.dragFrom = ''; carryEntry(ev.dataTransfer, e); }}>
            <span class="dim stamp">{timeOfDay(e.at)}</span>
            <div class="grow">
              <p>{#each segments(e) as s, i (i)}{#if s.image}<button class="chip" title="preview and copy" onclick={() => { overlays.preview = s.image!; invoke('copy_image', { path: s.image }); }}><span>image {s.n}</span><img src={assetSrc(s.image)} alt="" draggable="false" /></button>{:else}{s.text}{/if}{/each}</p>
              <div class="emeta dim">
                {#if e.folder}
                  <button class="flink" onclick={() => select(e.folder)}>
                    {#if ws.icons[e.folder]}<img src={assetSrc(ws.icons[e.folder])} alt="" />{/if}{nameOf(e.folder)}
                  </button>
                {/if}
                <span class="grow"></span>
                <button class="act" onclick={() => thoughtLog.forget(e)}>delete</button>
              </div>
            </div>
          </div>
        {/each}
      {:else}
        <p class="dim tiny">ideas, decisions, prompts you will reuse. each one remembers the folder it came from.</p>
      {/each}
    </div>
  </section>

  <div class="rowgrip" role="separator" aria-orientation="horizontal" aria-label="Resize assets" title="drag to resize, double click to reset"
    onpointerdown={panels.resizeAssets} ondblclick={panels.resetAssetsHeight}></div>
  <section class="assets" style:flex={panels.assetsH ? `0 0 ${panels.assetsH}px` : null}>
    <SectionHead title="assets">{' '}<div class="seg" role="tablist">
        <button class:on={activity.tab === 'files'} role="tab" aria-selected={activity.tab === 'files'} onclick={() => (activity.tab = 'files')}>files</button>
        <button class:on={activity.tab === 'task'} role="tab" aria-selected={activity.tab === 'task'} onclick={() => { activity.tab = 'task'; activity.pollTasks(); }}>task{activity.curTasks.length ? ` ${activity.curTasks.length}` : ''}</button>
      </div></SectionHead>

    {#if activity.tab === 'files'}
      <Files list={activity.curAssets} folder={ws.current} now={clock.now} bind:picked={activity.selPath} />
    {:else}
      {#each activity.curTasks as t (t.pid)}
        <div class="task">
          <button class="run" onclick={() => expand(t)} title={t.log ? 'open its output in a tab' : 'go to its tab'}>
            <span class="ok">●</span><span class="clip" title={t.cmd}>{t.name}</span><span class="dim tiny">{duration(t.secs)}</span><span class="dim">↗</span>
          </button>
          <div class="taskinfo dim tiny">
            {#each t.ports as p (p)}<button class="port" onclick={() => openUrl(`http://localhost:${p}`)}>localhost:{p}</button>{/each}
            <span>{t.by ? `${t.by} in tab ${tabNumber(t.tab)}` : `tab ${tabNumber(t.tab)}`}</span>
          </div>
        </div>
      {:else}<p class="dim">things running in {ws.cur?.name ?? 'this folder'}, like npm run dev or a build, show up here.</p>{/each}
    {/if}
  </section>
</aside>

<style>
  aside { zoom: var(--panel-zoom, 1); }
  aside { position: relative; width: calc(var(--aside-w) / var(--panel-zoom, 1)); flex-shrink: 1; min-width: 180px; border-left: 1px solid var(--line); background: var(--side-g); display: flex; flex-direction: column; min-height: 0; }
  aside section { padding: 10px 12px; display: flex; flex-direction: column; gap: 8px; min-height: 0; overflow-y: auto; }
  aside :global(.head) { padding: 0; container-type: inline-size; }
  aside :global(.head .tiny) { white-space: nowrap; }
  @container (max-width: 300px) { aside :global(.head .tiny) { display: none; } }
  aside p { margin: 0; line-height: 1.5; }
  .log { flex: 1 1 55%; }
  .said { flex: 0 0 auto; border-bottom: 1px solid var(--line); }
  .assets { flex: 1 1 45%; border-top: 1px solid var(--line); gap: 12px; }
  .rowgrip { position: relative; height: 0; flex: none; z-index: 5; }
  .rowgrip::after { content: ''; position: absolute; left: 0; right: 0; top: -3px; height: 6px; cursor: row-resize; }
  .rowgrip:hover::after { background: var(--line); }
  .said p { user-select: text; -webkit-user-select: text; cursor: text; }
  .log > .entries > p.tiny { font-size: 10.5px; user-select: text; -webkit-user-select: text; cursor: text; }
  .log :global(.chip) { display: inline-flex; align-items: center; gap: 5px; height: 1.5em; padding: 0 6px; margin: 0 1px; vertical-align: middle; border: 1px solid var(--line); border-radius: var(--r); background: var(--soft); color: var(--text); font: inherit; font-size: 0.9em; line-height: 1; white-space: nowrap; user-select: none; cursor: pointer; }
  .log :global(.chip:hover) { background: var(--sel); }
  .log :global(.chip img) { width: 1.15em; height: 1.15em; border-radius: 2px; object-fit: cover; }
  .log :global(.chip .x) { width: 1.1em; height: 1.1em; display: grid; place-items: center; margin-right: -3px; color: var(--dim); border-radius: 2px; }
  .log :global(.chip .x:hover) { color: var(--text); background: var(--line); }
  .entries { display: flex; flex-direction: column; }
  h3 { margin: 8px 0 2px; font-size: inherit; font-weight: 400; }
  h3::before { content: '── '; }
  .entry { display: flex; gap: 8px; padding: 4px 6px; margin: 0 -6px; border-radius: var(--r); }
  .entry:hover { background: var(--soft); }
  .stamp { flex-shrink: 0; }
  .entry p { white-space: pre-wrap; word-break: break-word; display: -webkit-box; -webkit-line-clamp: 8; line-clamp: 8; -webkit-box-orient: vertical; overflow: hidden; }
  .emeta { display: flex; align-items: center; gap: 8px; font-size: 11px; }
  .flink { display: inline-flex; align-items: center; gap: 4px; color: var(--dim); }
  .flink:hover { color: var(--text); }
  .flink img { width: 12px; height: 12px; border-radius: 3px; }
  .act { color: var(--dim); opacity: 0; }
  .entry:hover .act { opacity: 1; }
  .act:hover { color: var(--text); }
  .task { padding: 4px 0 6px; }
  .run { display: grid; grid-template-columns: 2ch 1fr auto 2ch; gap: 1ch; align-items: baseline; width: 100%; text-align: left; font: inherit; color: inherit; padding: 2px 4px; border-radius: 3px; }
  .run:hover { background: color-mix(in srgb, var(--term-sel) 50%, transparent); }
  .taskinfo { display: flex; gap: 2ch; padding-left: calc(3ch + 4px); }
  .port { font: inherit; color: var(--accent); }
  .port:hover { text-decoration: underline; }
</style>
