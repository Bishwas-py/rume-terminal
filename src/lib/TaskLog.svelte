<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';

  let { path, title, visible }: { path: string; title: string; visible: boolean } = $props();
  let text = $state('');
  let box: HTMLPreElement;

  const clean = (s: string) => s.replace(/\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b\][^\x07]*\x07/g, '').replace(/^.*\r(?!\n)/gm, '');

  onMount(() => {
    let at = 0;
    const pull = async () => {
      if (!visible && at) return;
      const [chunk, next] = await invoke<[string, number]>('read_log', { path, from: at }).catch(() => ['', at] as [string, number]);
      if (!chunk) return;
      const stick = box.scrollTop + box.clientHeight >= box.scrollHeight - 8;
      text = (at ? text : '') + clean(chunk);
      if (text.length > 400_000) text = text.slice(-300_000);
      at = next;
      if (stick) requestAnimationFrame(() => (box.scrollTop = box.scrollHeight));
    };
    pull();
    const t = setInterval(pull, 1000);
    return () => clearInterval(t);
  });
</script>

<div class="log" class:gone={!visible}>
  <div class="head dim">› {title}  <span class="tiny">{path}</span></div>
  <pre bind:this={box}>{text || 'no output yet'}</pre>
</div>

<style>
  .log { position: absolute; inset: 0; display: flex; flex-direction: column; padding: 8px 12px; }
  .gone { visibility: hidden; }
  .head { padding-bottom: 6px; border-bottom: 1px solid var(--line); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  pre { flex: 1; margin: 0; padding-top: 6px; overflow: auto; white-space: pre-wrap; word-break: break-word; font: inherit; user-select: text; }
</style>
