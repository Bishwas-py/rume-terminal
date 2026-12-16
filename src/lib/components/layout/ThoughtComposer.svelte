<script lang="ts">
  import { keyOf } from '$lib/os.svelte';
  import { thoughtLog } from '$lib/state/thought-log.svelte';
  import { overlays } from '$lib/state/overlays.svelte';
  import { chipNode, insertAtCaret, numberChips, readComposer } from '$lib/composer';
  import { imageFiles, saveImage } from '$lib/images';

  const log = thoughtLog;
  const renumber = () => (log.blank = numberChips(log.composer));
  function composerKey(e: KeyboardEvent) {
    if (e.key !== 'Enter' || e.isComposing) return;
    e.preventDefault();
    if (e.shiftKey) return void document.execCommand('insertLineBreak');
    const { text, images } = readComposer(log.composer);
    log.keep(text, images);
    if (log.composer) log.composer.innerHTML = '';
    renumber();
  }
  async function composerPaste(e: ClipboardEvent) {
    e.preventDefault();
    const files = imageFiles(e.clipboardData?.files ?? []);
    if (!files.length) return void document.execCommand('insertText', false, e.clipboardData?.getData('text/plain') ?? '');
    for (const file of files) insertAtCaret(log.composer, [chipNode(await saveImage(file)), document.createTextNode(' ')]);
    renumber();
  }
  function composerClick(e: MouseEvent) {
    const t = e.target as HTMLElement;
    const chip = t.closest<HTMLElement>('.chip');
    if (t.closest('.x') && chip) { chip.remove(); renumber(); log.composer?.focus(); }
    else if (chip) overlays.preview = chip.dataset.path ?? null;
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div class="writebox">
  <div class="compose" bind:this={log.composer} contenteditable="true" role="textbox" tabindex="0" aria-multiline="true" aria-label="Write a thought"
    onkeydown={composerKey} onpaste={composerPaste} oninput={renumber} onclick={composerClick}></div>
  {#if log.blank}<div class="writehint" aria-hidden="true">think here, or paste an image. enter keeps it, ⇧enter new line, {keyOf('keep')} keeps the terminal selection</div>{/if}
</div>

<style>
  .compose { position: relative; flex-shrink: 0; min-height: calc(3lh + 12px); max-height: 40vh; overflow-y: auto; background: var(--bg); border: 1px solid var(--line); border-radius: var(--r); padding: 6px 8px; line-height: 1.7; white-space: pre-wrap; word-break: break-word; outline: none; cursor: text; }
  .compose:focus { border-color: var(--accent); }
  .writebox { position: relative; flex-shrink: 0; }
  .writehint { position: absolute; inset: 7px 9px; overflow: hidden; line-height: 1.7; color: var(--dim); pointer-events: none; }
</style>
