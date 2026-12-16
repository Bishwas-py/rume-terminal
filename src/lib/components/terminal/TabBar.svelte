<script lang="ts">
  import { fileIcon } from '$lib/fileicons';
  import { digitKey, keyOf, os } from '$lib/os.svelte';
  import { base as nameOf } from '$lib/paths';
  import { dropAt, shiftOf } from '$lib/tab-order';
  import { assetSrc } from '$lib/assets';
  import { moveMs } from '$lib/state/workspace.svelte';
  import { sessionTabs } from '$lib/state/session-tabs.svelte';
  import { appearance } from '$lib/state/appearance.svelte';
  import { closeTab, show } from '$lib/state/navigation.svelte';

  const t = sessionTabs;

  type TabDrag = { from: number; to: number; startX: number; dx: number; cells: DOMRect[]; moving: boolean; landing: boolean };
  let tabDrag = $state<TabDrag | null>(null);
  let settling = $state(false);
  function grabTab(e: PointerEvent, i: number) {
    if (e.button !== 0 || tabDrag || (e.target as HTMLElement).closest('.x')) return;
    const cells = [...(e.currentTarget as HTMLElement).parentElement!.children].map((c) => c.getBoundingClientRect());
    tabDrag = { from: i, to: i, startX: e.clientX, dx: 0, cells, moving: false, landing: false };
  }
  function dragTab(e: PointerEvent) {
    const d = tabDrag;
    if (!d || d.landing) return;
    const dx = e.clientX - d.startX;
    if (!d.moving) {
      if (Math.abs(dx) < 4) return;
      d.moving = true;
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      addEventListener('keydown', cancelTabDrag, true);
    }
    d.dx = dx;
    d.to = dropAt(d.cells.map((r) => r.left + r.width / 2), d.from, d.cells[d.from].left + d.cells[d.from].width / 2 + dx);
  }
  function landTab(to: number) {
    const d = tabDrag;
    removeEventListener('keydown', cancelTabDrag, true);
    if (!d) return;
    if (!d.moving) return void (tabDrag = null);
    const from = d.cells[d.from];
    d.to = to;
    d.landing = true;
    d.dx = to > d.from ? d.cells[to].right - from.right : d.cells[to].left - from.left;
    setTimeout(() => {
      if (tabDrag !== d) return;
      settling = true;
      if (to !== d.from) t.reorderBar(d.from, to);
      tabDrag = null;
      requestAnimationFrame(() => requestAnimationFrame(() => (settling = false)));
    }, moveMs ? 160 : 0);
  }
  const dropTab = () => tabDrag && !tabDrag.landing && landTab(tabDrag.to);
  function cancelTabDrag(e: KeyboardEvent) {
    if (e.key !== 'Escape' || !tabDrag?.moving || tabDrag.landing) return;
    e.preventDefault();
    e.stopPropagation();
    landTab(tabDrag.from);
  }
  function tabShift(i: number) {
    const d = tabDrag;
    if (!d?.moving) return 0;
    return i === d.from ? d.dx : shiftOf(i, d.from, d.to, d.cells[d.from].width);
  }
</script>

{#if t.barTabs.length > 1}
  {@const combined = appearance.settings.combined_tabs}
  <div class="tabs" class:settling role="tablist" style:--slide="{moveMs ? 160 : 0}ms"
    onwheel={(e) => Math.abs(e.deltaY) > Math.abs(e.deltaX) && (e.currentTarget.scrollLeft += e.deltaY)}>
    {#each t.barTabs as id, i (id)}
      {@const icon = combined ? t.iconOf(id) : undefined}
      <span class="tabcell" class:on={id === t.sid} class:lifted={tabDrag?.moving && tabDrag.from === i} class:landing={tabDrag?.landing && tabDrag.from === i} role="presentation"
        style:transform={tabShift(i) ? `translateX(${tabShift(i)}px)` : undefined}
        onpointerdown={(e) => grabTab(e, i)} onpointermove={dragTab} onpointerup={dropTab} onpointercancel={dropTab}
        onmousedown={(e) => e.button === 1 && e.preventDefault()} onauxclick={(e) => e.button === 1 && closeTab(id)}>
        <button role="tab" aria-selected={id === t.sid} onclick={() => show(id)} title={combined ? [digitKey(i), nameOf(t.folderOf(id))].filter(Boolean).join('  ') : digitKey(i) || undefined}>{i + 1} {#if icon}<img class="tabicon" src={assetSrc(icon)} alt="" />{/if}{#if t.readers[id]}<span class="ficon">{@html fileIcon(t.readers[id])}</span>{/if}<span class="tabname">{t.names[id] ?? t.titles[id] ?? os.shell}</span></button>
        <button class="x" onclick={() => closeTab(id)} aria-label="Close tab" title={keyOf('close_tab')}>×</button>
      </span>
    {/each}
  </div>
{/if}

<style>
  .tabs > * { zoom: var(--panel-zoom, 1); }
  .tabs { display: flex; height: calc(32px * var(--panel-zoom, 1)); font-weight: 600; flex-shrink: 0; border-bottom: 1px solid var(--line); overflow-x: auto; overflow-y: hidden; scrollbar-width: none; }
  .tabcell { display: flex; align-items: center; flex-shrink: 0; white-space: nowrap; border-right: 1px solid var(--line); color: var(--dim); }
  .tabcell.on { background: var(--soft); color: var(--text); box-shadow: inset 0 -1px 0 var(--term-bg), inset 0 2px 0 var(--accent); }
  .tabcell button:first-child { padding: 0 6px 0 12px; height: 100%; }
  .tabname { display: inline-block; max-width: 24ch; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; vertical-align: bottom; }
  .tabcell:hover { color: var(--text); }
  .tabcell { position: relative; transition: transform var(--slide) ease; touch-action: none; }
  .tabcell.lifted { z-index: 1; transition: none; background: var(--soft); color: var(--text); box-shadow: 0 2px 10px rgb(0 0 0 / 0.35); cursor: grabbing; }
  .tabcell.lifted button { cursor: grabbing; }
  .tabcell.landing { transition: transform var(--slide) ease; }
  .tabs.settling .tabcell { transition: none; }
  .tabicon { width: 14px; height: 14px; border-radius: 3px; vertical-align: -2px; margin-right: 5px; object-fit: cover; }
  .tabcell .x { width: 22px; height: 100%; text-align: center; opacity: 0.5; }
  .tabcell .x:hover { opacity: 1; }
</style>
