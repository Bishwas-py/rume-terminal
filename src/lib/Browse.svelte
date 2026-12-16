<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke, convertFileSrc } from '@tauri-apps/api/core';
  import { digits } from '$lib/digits';
  import { keyOf } from '$lib/os.svelte';
  import { base } from '$lib/paths';

  type Child = { path: string; name: string; at: number; icon: string | null };
  type Prompt = { folder: string; text: string; at: number };
  let { root, onpick, onhere, onclose, onproject }: { root: string; onpick: (path: string) => void; onhere: () => void; onclose: () => void; onproject?: () => void } = $props();

  let children = $state<Child[]>([]);
  let sessions = $state<Prompt[]>([]);
  let q = $state('');
  let active = $state(0);
  const name = $derived(base(root));
  const shown = $derived(children.filter((c) => c.name.toLowerCase().includes(q.trim().toLowerCase())));

  const ago = (t: number) => {
    const d = (Date.now() - t) / 86400000;
    return d < 1 ? 'today' : d < 2 ? 'yesterday' : d < 30 ? `${Math.floor(d)} days ago` : new Date(t).toLocaleDateString(undefined, { month: 'short', year: 'numeric' });
  };

  onMount(async () => {
    ({ children, sessions } = await invoke<{ children: Child[]; sessions: Prompt[] }>('browse', { root }));
  });

  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') onclose();
    else if (e.key === 'ArrowDown') { e.preventDefault(); active = Math.min(active + 1, shown.length - 1); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); active = Math.max(active - 1, 0); }
    else if (e.key === 'Enter' && shown[active]) onpick(shown[active].path);
  }

  const pickNth = (n: number) => shown[n] && onpick(shown[n].path);
</script>

<button class="scrim" aria-label="Close" onclick={onclose}></button>
<div class="palette" role="dialog" aria-label={name}>
  <div class="field">
    <b>{name}</b>
    <input use:digits={pickNth} bind:value={q} oninput={() => (active = 0)} onkeydown={key} aria-label="Filter projects" autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="Type to filter {children.length} projects" />
    <button class="do" onclick={onhere}>Terminal here</button>
  </div>
  <div class="list">
    {#each shown as c, i (c.path)}
      <button class="row" class:active={i === active} onmouseenter={() => (active = i)} onclick={() => onpick(c.path)}>
        {#if c.icon}<img src={convertFileSrc(c.icon)} alt="" />{:else}
          <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" class="dim" aria-hidden="true"><path d="M3 7.5A1.5 1.5 0 0 1 4.5 6h4.2l2 2h8.8A1.5 1.5 0 0 1 21 9.5v8a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z" /></svg>
        {/if}
        <span class="grow clip">{c.name}</span>
        <span class="dim small">{ago(c.at)}</span>
        <span class="dim small key">{i < 9 ? keyOf(`tab_${i + 1}`) : ''}</span>
      </button>
    {:else}
      <p class="dim pad">{children.length ? 'No project by that name.' : 'Looking…'}</p>
    {/each}
    {#if sessions.length && !q}
      <h3 class="dim">Sessions in {name} itself</h3>
      {#each sessions as s, i (i)}
        <button class="row session" onclick={onhere}><span class="grow clip mono small">{s.text}</span><span class="dim small">{ago(s.at)}</span></button>
      {/each}
    {/if}
  </div>
  {#if onproject}
    <button class="foot dim small" onclick={onproject}>{name} is one project, not a folder of projects</button>
  {/if}
</div>

<style>
  .list { max-height: min(520px, calc(100vh - 160px)); }
  .session:hover { background: var(--soft); }
  .row svg { width: 18px; height: 18px; flex-shrink: 0; }
  .foot { width: 100%; text-align: left; padding: 8px 16px; border-top: 1px solid var(--line); }
  .foot:hover { color: var(--text); }
  h3 { margin: 14px 10px 4px; font-size: 12px; font-weight: 600; }
</style>
