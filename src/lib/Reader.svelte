<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import hljs from 'highlight.js/lib/common';
  import { fileIcon } from '$lib/fileicons';

  import type { Snippet } from 'svelte';

  let { path, folder, visible, tools }: { path: string; folder: string; visible: boolean; tools?: Snippet } = $props();
  let area = $state<HTMLTextAreaElement>();
  let box = $state<HTMLDivElement>();

  function mark(start: number, end: number) {
    if (!layer || plain || !('highlights' in CSS)) return;
    const walk = document.createTreeWalker(layer, NodeFilter.SHOW_TEXT);
    const range = document.createRange();
    let seen = 0;
    for (let n = walk.nextNode(); n; n = walk.nextNode()) {
      const len = n.textContent?.length ?? 0;
      if (start >= seen && start <= seen + len) range.setStart(n, start - seen);
      if (end >= seen && end <= seen + len) { range.setEnd(n, end - seen); break; }
      seen += len;
    }
    CSS.highlights.set('find', new Highlight(range));
  }
  const unmark = () => 'highlights' in CSS && CSS.highlights.delete('find');
  let layer = $state<HTMLPreElement>();
  function find(e: Event) {
    const { q, back } = (e as CustomEvent<{ q: string; back: boolean }>).detail;
    if (!visible || !text || !area || !box) return;
    view = 'file';
    const hay = text.toLowerCase();
    const needle = q.toLowerCase();
    const at = back ? hay.lastIndexOf(needle, Math.max(0, area.selectionStart - 1)) : hay.indexOf(needle, area.selectionEnd);
    const i = at >= 0 ? at : back ? hay.lastIndexOf(needle) : hay.indexOf(needle);
    if (i < 0) return;
    area.setSelectionRange(i, i + q.length);
    mark(i, i + q.length);
    const line = text.slice(0, i).split('\n').length - 1;
    box.scrollTop = Math.max(0, line * parseFloat(getComputedStyle(area).lineHeight) - box.clientHeight / 3);
  }
  let view = $state<'file' | 'changes'>('file');
  let text = $state<string | null | undefined>(undefined);
  let disk = $state<string | null | undefined>(undefined);
  let diff = $state<string | null | undefined>(undefined);
  let stale = $state(false);
  let failed = $state('');
  const edited = $derived(text != null && text !== disk);

  async function save() {
    if (text == null) return;
    const t = text;
    failed = await invoke('write_file', { path, text: t }).then(() => '', (e) => String(e));
    if (failed) return;
    disk = t;
    stale = false;
    diff = await invoke<string | null>('file_diff', { path }).catch(() => null);
  }

  function reload() {
    text = disk;
    stale = false;
  }

  function editKey(e: KeyboardEvent) {
    if (e.metaKey && e.key === 's') { e.preventDefault(); save(); }
    else if (e.key === 'Tab' && !e.metaKey) {
      e.preventDefault();
      document.execCommand('insertText', false, /^\t/m.test(text ?? '') ? '\t' : '  ');
    }
  }

  const ALIAS: Record<string, string> = { svelte: 'xml', vue: 'xml', html: 'xml', jsonc: 'json', mjs: 'js', cjs: 'js' };
  const rel = $derived(path.startsWith(folder + '/') ? path.slice(folder.length + 1) : path);
  const ext = $derived((path.split('/').pop() ?? '').split('.').pop()?.toLowerCase() ?? '');
  const escape = (s: string) => s.replace(/[&<>]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' })[c]!);
  const plain = $derived((text?.length ?? 0) > 100_000);
  let shape = $state('');
  $effect(() => {
    if (!plain) return;
    const t = text ?? '';
    const wait = setTimeout(() => (shape = t), shape ? 300 : 0);
    return () => clearTimeout(wait);
  });
  const html = $derived.by(() => {
    if (!text) return '';
    if (plain) return escape(shape);
    const lang = ALIAS[ext] ?? ext;
    if (hljs.getLanguage(lang)) return hljs.highlight(text, { language: lang }).value;
    return text.length < 50_000 ? hljs.highlightAuto(text).value : escape(text);
  });
  const lines = $derived(text ? text.split('\n').length : 0);
  const changes = $derived(
    (diff ?? '').split('\n').filter((l) => !/^(diff --git|index |--- |\+\+\+ |new file mode|similarity|rename )/.test(l)).filter(Boolean),
  );
  const added = $derived(changes.filter((l) => l.startsWith('+')).length);
  const removed = $derived(changes.filter((l) => l.startsWith('-')).length);

  onMount(() => {
    const pull = async () => {
      if (!visible && text !== undefined) return;
      const [t, d] = await Promise.all([
        invoke<string | null>('read_file', { path }).catch(() => null),
        invoke<string | null>('file_diff', { path }).catch(() => null),
      ]);
      if (t !== disk) {
        if (!edited) text = t;
        else stale = true;
        disk = t;
      }
      if (d !== diff) diff = d;
    };
    pull();
    const t = setInterval(pull, 1500);
    window.addEventListener('rume-find', find);
    return () => {
      clearInterval(t);
      window.removeEventListener('rume-find', find);
    };
  });
</script>

<div class="reader" class:gone={!visible}>
  <div class="head">
    <span class="clip" title={path}><span class="ficon">{@html fileIcon(path)}</span>{rel}</span>
    {#if failed}<span class="del small">couldn't save: {failed}</span>
    {:else if stale}<span class="small">changed on disk. <button class="link" onclick={reload}>load it</button> or ⌘S keeps yours</span>
    {:else if edited}<span class="dim small">edited · ⌘S saves</span>{/if}
    {#if tools}<span class="tools">{@render tools()}</span>{/if}
    <span class="views" role="tablist">
      <button role="tab" aria-selected={view === 'file'} class:on={view === 'file'} onclick={() => (view = 'file')}>file</button>
      <button role="tab" aria-selected={view === 'changes'} class:on={view === 'changes'} onclick={() => (view = 'changes')}>
        changes{#if added || removed}<span class="ok"> +{added}</span><span class="del"> −{removed}</span>{/if}
      </button>
    </span>
  </div>
  {#if view === 'file'}
    {#if text === undefined}
      <p class="dim note">reading…</p>
    {:else if text === null}
      <p class="dim note">can't show this file. it's missing, binary, or bigger than 4 MB.</p>
    {:else}
      <div class="code" bind:this={box}><pre class="nums dim" aria-hidden="true">{Array.from({ length: lines }, (_, i) => i + 1).join('\n')}</pre><div class="edit" class:plain><pre class="hljs" aria-hidden="true" bind:this={layer}>{@html html}{' '}</pre><textarea bind:this={area} bind:value={text} onkeydown={editKey} onfocus={unmark} oninput={unmark} aria-label="Edit {rel}" spellcheck="false" autocomplete="off" autocapitalize="off"></textarea></div></div>
    {/if}
  {:else if diff === null}
    <p class="dim note">this folder isn't a git repository, so there is nothing to compare against.</p>
  {:else if diff === '' || !changes.length}
    <p class="dim note">{diff === undefined ? 'reading…' : 'no changes since the last commit.'}</p>
  {:else}
    <div class="code"><pre class="diff">{#each changes as l, i (i)}<span class:add={l.startsWith('+')} class:rem={l.startsWith('-')} class:hunk={l.startsWith('@@')} class:dim={!/^[+@-]/.test(l) || l.startsWith('new file')}>{l}
</span>{/each}</pre></div>
  {/if}
</div>

<style>
  .reader { position: absolute; inset: 0; display: flex; flex-direction: column; padding: 8px 12px; font-size: calc(var(--ui-size) * var(--panel-zoom, 1)); }
  .gone { visibility: hidden; content-visibility: hidden; }
  .head { display: flex; align-items: center; gap: 12px; padding-bottom: 6px; border-bottom: 1px solid var(--line); white-space: nowrap; }
  .head .clip { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .views { display: flex; gap: 2px; }
  .views button { padding: 2px 8px; border-radius: 5px; color: var(--dim); }
  .views button.on { background: var(--sel); color: var(--text); }
  .ok { color: var(--ok); }
  .del { color: #e06c75; }
  .note { padding-top: 10px; }
  .code { flex: 1; display: flex; align-items: flex-start; overflow: auto; padding-top: 6px; }
  .tools { display: contents; }
  .tools :global(.findbar) { position: static; border: 1px solid var(--line); border-radius: 6px; padding: 2px 8px; }
  .tools :global(.findbar input) { width: 160px; }
  pre { margin: 0; font: inherit; line-height: 1.5; tab-size: 4; }
  .nums { text-align: right; padding: 0 12px 0 6px; margin-right: 12px; user-select: none; position: sticky; left: 0; z-index: 1;
    background: color-mix(in srgb, var(--term-bg) 60%, transparent); backdrop-filter: blur(10px); border-right: 1px solid var(--line); }
  .diff { flex: 1; user-select: text; }
  .edit { position: relative; flex: 1; min-height: 100%; }
  .edit pre { width: max-content; min-width: 100%; }
  .edit textarea { position: absolute; inset: 0; width: 100%; height: 100%; margin: 0; padding: 0; border: 0; outline: none; resize: none; overflow: hidden;
    background: transparent; color: transparent; caret-color: var(--text); font: inherit; line-height: 1.5; tab-size: 4; white-space: pre; }
  .edit textarea::selection { background: color-mix(in srgb, var(--term-sel, var(--sel)) 45%, transparent); color: transparent; }
  .edit.plain pre { visibility: hidden; }
  .edit.plain textarea { color: var(--text); }
  .edit.plain textarea::selection { color: var(--text); }
  :global(::highlight(find)) { background-color: color-mix(in srgb, var(--term-sel, var(--sel)) 55%, transparent); }
  .small { font-size: 0.85em; white-space: nowrap; }
  .link { color: var(--accent); text-decoration: underline; padding: 0; }
  .diff span { display: block; padding: 0 6px; }
  .diff .add { background: color-mix(in srgb, var(--ok) 16%, transparent); }
  .diff .rem { background: color-mix(in srgb, #e06c75 16%, transparent); }
  .diff .hunk { color: var(--accent); margin-top: 6px; }
  .reader {
    --syn-key: light-dark(#a626a4, #c678dd); --syn-str: light-dark(#50a14f, #98c379); --syn-num: light-dark(#986801, #d19a66);
    --syn-fn: light-dark(#4078f2, #61afef); --syn-tag: light-dark(#e45649, #e06c75); --syn-type: light-dark(#c18401, #e5c07b); --syn-prop: light-dark(#0184bc, #56b6c2);
  }
  .reader :global(.hljs-keyword), .reader :global(.hljs-built_in), .reader :global(.hljs-selector-pseudo) { color: var(--syn-key); }
  .reader :global(.hljs-string), .reader :global(.hljs-regexp) { color: var(--syn-str); }
  .reader :global(.hljs-comment), .reader :global(.hljs-meta) { color: var(--dim); font-style: italic; }
  .reader :global(.hljs-number), .reader :global(.hljs-literal), .reader :global(.hljs-symbol), .reader :global(.hljs-attr) { color: var(--syn-num); }
  .reader :global(.hljs-title), .reader :global(.hljs-section) { color: var(--syn-fn); font-weight: 600; }
  .reader :global(.hljs-name), .reader :global(.hljs-selector-tag) { color: var(--syn-tag); }
  .reader :global(.hljs-tag) { color: var(--dim); }
  .reader :global(.hljs-type), .reader :global(.hljs-variable), .reader :global(.hljs-selector-class), .reader :global(.hljs-selector-id), .reader :global(.hljs-selector-attr) { color: var(--syn-type); }
  .reader :global(.hljs-attribute), .reader :global(.hljs-property) { color: var(--syn-prop); }
</style>
