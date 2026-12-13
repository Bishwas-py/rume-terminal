<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { Text, Transaction } from '@codemirror/state';
  import { EditorView } from '@codemirror/view';
  import { fileIcon } from '$lib/fileicons';
  import { base, keyLabel, mod, within } from '$lib/os.svelte';
  import { createEditor, nextMatch } from '$lib/editor';
  import { markdownHtml } from '$lib/markdown';
  import { convertFileSrc } from '@tauri-apps/api/core';
  import { openUrl } from '@tauri-apps/plugin-opener';
  import DOMPurify from 'dompurify';

  import type { Snippet } from 'svelte';

  let { path, folder, visible, tools }: { path: string; folder: string; visible: boolean; tools?: Snippet } = $props();
  const SAFE_URL = /^(?:(?:https?|mailto|asset):|[^a-z]|[a-z+.-]+(?:[^a-z+.\-:]|$))/i;
  const markdown = $derived(/\.mdx?$/i.test(path));
  let shown = $state<'preview' | 'file' | 'changes'>('file');
  $effect.pre(() => {
    shown = markdown ? 'preview' : 'file';
  });
  let previewText = $state('');
  const rendered = $derived(
    shown === 'preview' ? DOMPurify.sanitize(markdownHtml(previewText, path.slice(0, path.lastIndexOf('/')), convertFileSrc), { ALLOWED_URI_REGEXP: SAFE_URL }) : '',
  );
  function showPreview() {
    previewText = editor?.state.doc.toString() ?? disk ?? '';
    shown = 'preview';
  }
  function follow(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest('a');
    if (!a) return;
    e.preventDefault();
    if (/^(https?|mailto):/i.test(a.href)) openUrl(a.href);
  }
  let disk = $state<string | null | undefined>(undefined);
  let diskDoc = Text.empty;
  let diff = $state<string | null | undefined>(undefined);
  let stale = $state(false);
  let failed = $state('');
  let edited = $state(false);
  let host = $state<HTMLDivElement>();
  let editor: EditorView | undefined;

  const differs = (doc: Text) => doc.length !== diskDoc.length || !doc.eq(diskDoc);
  function replaceDoc(text: string) {
    if (!editor) return;
    editor.dispatch({ changes: { from: 0, to: editor.state.doc.length, insert: text }, annotations: Transaction.addToHistory.of(false) });
  }
  function setDisk(t: string | null) {
    disk = t;
    diskDoc = t == null ? Text.empty : Text.of(t.split('\n'));
    if (!edited) previewText = t ?? '';
  }

  $effect(() => {
    if (!host) return;
    if (editor) return void (editor.dom.parentNode !== host && host.append(editor.dom));
    if (typeof disk !== 'string') return;
    editor = createEditor(host, disk, path, { change: () => (edited = !!editor && differs(editor.state.doc)), save });
    diskDoc = editor.state.doc;
  });
  $effect(() => {
    if (visible && shown === 'file') editor?.requestMeasure();
  });

  function find(e: Event) {
    const { q, back } = (e as CustomEvent<{ q: string; back: boolean }>).detail;
    if (!visible || !editor) return;
    shown = 'file';
    const m = nextMatch(editor.state, q, back);
    if (m) editor.dispatch({ selection: { anchor: m.from, head: m.to }, effects: EditorView.scrollIntoView(m.from, { y: 'center' }) });
  }

  async function save() {
    if (!editor) return;
    const doc = editor.state.doc;
    const t = doc.toString();
    failed = await invoke('write_file', { path, text: t }).then(() => '', (e) => String(e));
    if (failed) return;
    disk = t;
    diskDoc = doc;
    edited = differs(editor.state.doc);
    stale = false;
    diff = await invoke<string | null>('file_diff', { path }).catch(() => null);
  }

  function reload() {
    if (typeof disk === 'string') replaceDoc(disk);
    stale = false;
  }

  const rel = $derived(within(path, folder) ? path.slice(folder.length + 1) : path);
  const saveKey = $derived(keyLabel('CmdOrCtrl+S'));
  const changes = $derived(
    (diff ?? '').split('\n').filter((l) => !/^(diff --git|index |--- |\+\+\+ |new file mode|similarity|rename )/.test(l)).filter(Boolean),
  );
  const added = $derived(changes.filter((l) => l.startsWith('+')).length);
  const removed = $derived(changes.filter((l) => l.startsWith('-')).length);

  onMount(() => {
    const pull = async () => {
      if (!visible && disk !== undefined) return;
      const [t, d] = await Promise.all([
        invoke<string | null>('read_file', { path }).catch(() => null),
        invoke<string | null>('file_diff', { path }).catch(() => null),
      ]);
      if (t !== disk) {
        const keep = edited;
        setDisk(t);
        if (keep) stale = true;
        else if (t != null) replaceDoc(t);
      }
      if (d !== diff) diff = d;
    };
    pull();
    const t = setInterval(pull, 1500);
    window.addEventListener('rume-find', find);
    return () => {
      clearInterval(t);
      window.removeEventListener('rume-find', find);
      editor?.destroy();
    };
  });
</script>

<div class="reader" class:gone={!visible}>
  <div class="head">
    <span class="clip" title={path}><span class="ficon">{@html fileIcon(path)}</span>{rel}</span>
    {#if failed}<span class="del small">couldn't save: {failed}</span>
    {:else if stale}<span class="small">changed on disk. <button class="link" onclick={reload}>load it</button> or {saveKey} keeps yours</span>
    {:else if edited}<span class="dim small">edited · {saveKey} saves</span>{/if}
    {#if tools}<span class="tools">{@render tools()}</span>{/if}
    <span class="views" role="tablist">
      {#if markdown}<button role="tab" aria-selected={shown === 'preview'} class:on={shown === 'preview'} onclick={showPreview}>preview</button>{/if}
      <button role="tab" aria-selected={shown === 'file'} class:on={shown === 'file'} onclick={() => (shown = 'file')}>file</button>
      <button role="tab" aria-selected={shown === 'changes'} class:on={shown === 'changes'} onclick={() => (shown = 'changes')}>
        changes{#if added || removed}<span class="ok"> +{added}</span><span class="del"> −{removed}</span>{/if}
      </button>
    </span>
  </div>
  {#if typeof disk === 'string'}
    <div class="editor" hidden={shown !== 'file'} bind:this={host} aria-label="Edit {rel}"></div>
  {/if}
  {#if shown === 'preview' && typeof disk === 'string'}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="mdview" onclick={follow}>{@html rendered}</div>
  {:else if shown !== 'changes'}
    {#if disk === undefined}
      <p class="dim note">reading…</p>
    {:else if disk === null}
      <p class="dim note">can't show this file. it's missing, binary, or bigger than 4 MB.</p>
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
  .diff { flex: 1; user-select: text; }
  .editor { flex: 1; min-height: 0; }
  .editor[hidden] { display: none; }
  .small { font-size: 0.85em; white-space: nowrap; }
  .link { color: var(--accent); text-decoration: underline; padding: 0; }
  .diff span { display: block; padding: 0 6px; }
  .mdview { flex: 1; overflow: auto; padding: 10px 6px 40px; line-height: 1.6; user-select: text; max-width: 90ch; }
  .mdview :global(:is(h1, h2, h3, h4)) { margin: 1.2em 0 0.4em; line-height: 1.3; }
  .mdview :global(h1) { font-size: 1.5em; }
  .mdview :global(h2) { font-size: 1.25em; padding-bottom: 4px; border-bottom: 1px solid var(--line); }
  .mdview :global(h3) { font-size: 1.1em; }
  .mdview :global(:is(p, ul, ol, pre, table, blockquote)) { margin: 0 0 0.9em; }
  .mdview :global(:is(ul, ol)) { padding-left: 1.6em; }
  .mdview :global(a) { color: var(--accent); }
  .mdview :global(code) { background: var(--sel); border-radius: 4px; padding: 1px 4px; }
  .mdview :global(pre) { background: var(--sel); border-radius: 6px; padding: 10px 12px; overflow: auto; }
  .mdview :global(pre code) { background: none; padding: 0; }
  .mdview :global(blockquote) { border-left: 3px solid var(--line); border-radius: 0 6px 6px 0; padding: 8px 12px; color: var(--dim); background: color-mix(in srgb, var(--sel) 60%, transparent); }
  .mdview :global(blockquote > :last-child) { margin-bottom: 0; }
  .mdview :global(table) { border-collapse: collapse; background: color-mix(in srgb, var(--sel) 45%, transparent); }
  .mdview :global(:is(th, td)) { border: 1px solid var(--line); padding: 4px 10px; text-align: left; }
  .mdview :global(th) { background: var(--sel); }
  .mdview :global(img) { max-width: 100%; }
  .mdview :global(hr) { border: 0; border-top: 1px solid var(--line); margin: 1.2em 0; }
  .diff .add { background: color-mix(in srgb, var(--ok) 16%, transparent); }
  .diff .rem { background: color-mix(in srgb, #e06c75 16%, transparent); }
  .diff .hunk { color: var(--accent); margin-top: 6px; }
  .reader {
    --syn-key: light-dark(#a626a4, #c678dd); --syn-str: light-dark(#50a14f, #98c379); --syn-num: light-dark(#986801, #d19a66);
    --syn-fn: light-dark(#4078f2, #61afef); --syn-tag: light-dark(#e45649, #e06c75); --syn-type: light-dark(#c18401, #e5c07b); --syn-prop: light-dark(#0184bc, #56b6c2);
  }
</style>
