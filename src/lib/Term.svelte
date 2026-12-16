<script module lang="ts">
  export const screenKey = (id: string) => `rume-screen-${id}`;
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { SerializeAddon } from '@xterm/addon-serialize';
  import { invoke, convertFileSrc } from '@tauri-apps/api/core';
  import { Terminal, type IDecoration, type IMarker } from '@xterm/xterm';
  import { FitAddon } from '@xterm/addon-fit';
  import { SearchAddon } from '@xterm/addon-search';
  import { WebLinksAddon } from '@xterm/addon-web-links';
  import { wheelLines, wheelReport } from '$lib/wheel';
  import { resizer } from '$lib/resize';
  import { wordAt } from '$lib/shape';
  import { replay } from '$lib/restore';
  import { inside } from '$lib/tabs';
  import '@xterm/xterm/css/xterm.css';
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { svg } from '$lib/categories';
  import { base, slash, tilde, within } from '$lib/os.svelte';

  export type TermApi = {
    write: (d: string, done?: () => void) => void;
    text: (lines: number) => string;
    selection: () => string;
    unselect: () => void;
    paste: (text: string) => void;
    find: (q: string, back?: boolean) => void;
    focus: () => void;
    selectAll: () => void;
    clear: () => void;
    scroll: (to: 'top' | 'bottom' | 'up' | 'down') => void;
    cursorRow: () => { top: number; height: number };
    atPrompt: () => boolean;
    atShell: () => boolean;
  };
  export type Pick = { cmd: string; why: string };

  let { id, visible, folder, icon, category, harness, showRow, register, onopen, onsize, onprompt, oncwd, intercept, onfile }: {
    id: string;
    visible: boolean;
    folder: string;
    icon: string | null;
    category: string;
    harness: string;
    showRow: boolean;
    register: (id: string, api: TermApi | null) => void;
    onopen: (id: string, picks: Pick[]) => void;
    onsize: (id: string, cols: number, rows: number) => void;
    onprompt: (id: string) => void;
    oncwd: (id: string, cwd: string) => void;
    intercept: (id: string, e: KeyboardEvent) => boolean;
    onfile: (path: string) => void;
  } = $props();
  let el: HTMLDivElement;

  const ANSI = ['black', 'red', 'green', 'yellow', 'blue', 'magenta', 'cyan', 'white'];
  const css = () => {
    const s = getComputedStyle(document.documentElement);
    const v = (n: string) => s.getPropertyValue(n).trim();
    const palette = Object.fromEntries(
      ANSI.flatMap((c) => [[c, v(`--ansi-${c}`)], [`bright${c[0].toUpperCase()}${c.slice(1)}`, v(`--ansi-bright-${c}`)]]).filter(([, x]) => x),
    );
    return {
      theme: { background: '#00000000', foreground: v('--term-fg'), cursor: v('--term-cursor'), cursorAccent: v('--term-bg'), selectionBackground: v('--term-sel'), ...palette },
      fontFamily: v('--term-font'),
      fontSize: parseFloat(v('--term-font-size')) || 13,
    };
  };

  const MAC_KEYS: Record<string, string> = {
    'meta+ArrowLeft': '\x01',
    'meta+ArrowRight': '\x05',
    'meta+Backspace': '\x15',
    'alt+ArrowLeft': '\x1bb',
    'alt+ArrowRight': '\x1bf',
    'alt+Backspace': '\x1b\x7f',
  };

  onMount(() => {
    const dark = matchMedia('(prefers-color-scheme: dark)');
    const term = new Terminal({ ...css(), lineHeight: 1.25, cursorBlink: true, scrollback: 20000, allowProposedApi: true, allowTransparency: true,
      linkHandler: { activate: (_e, uri) => openUrl(uri).catch(() => {}), allowNonHttpProtocols: false } });
    const fit = new FitAddon();
    const search = new SearchAddon();
    term.loadAddon(fit);
    term.loadAddon(search);
    term.loadAddon(new WebLinksAddon((_e, uri) => openUrl(uri).catch(() => {})));
    term.registerLinkProvider({
      provideLinks(y, done) {
        const line = term.buffer.active.getLine(y - 1)?.translateToString(true) ?? '';
        const links = [...line.matchAll(/(?<![\w/:.@-])(?:file:\/\/\/|~\/|\.{1,2}\/|\/)?(?:[\w@%+-][\w@.%+-]*\/)*[\w@%+-][\w@%+-]*\.[A-Za-z][\w]{0,7}(?![\w/(])/g)].map((m) => ({
          range: { start: { x: m.index + 1, y }, end: { x: m.index + m[0].length, y } },
          text: m[0],
          activate: () => m[0].startsWith('file://') ? openUrl(m[0]).catch(() => {}) : onfile(/^[~/]/.test(m[0]) ? m[0] : `${info.cwd}/${m[0].replace(/^\.\//, '')}`),
        }));
        done(links.length ? links : undefined);
      },
    });
    const keep = new SerializeAddon();
    term.loadAddon(keep);
    term.open(el);
    const saved = localStorage.getItem(screenKey(id));
    // what the tab showed last time, then a dim rule, so an old screen (say a chat that already ended) doesn't pass for a live one
    const replayed = new Promise<void>((done) => (saved ? term.write(replay(saved), done) : done()));
    let changed = false;
    term.onWriteParsed(() => (changed = true));
    const save = () => {
      if (!changed) return;
      changed = false;
      try { localStorage.setItem(screenKey(id), keep.serialize({ scrollback: 300, excludeModes: true, excludeAltBuffer: true })); } catch {}
    };
    const saver = setInterval(save, 3000);
    window.addEventListener('pagehide', save);
    const send = (data: string) => invoke('pty_write', { id, data }).catch(() => {});
    el.addEventListener('webkitmouseforcedown', (e) => {
      const screen = el.querySelector('.xterm-screen')?.getBoundingClientRect();
      if (!screen?.height) return;
      const [cw, ch] = [screen.width / term.cols, screen.height / term.rows];
      const row = Math.floor(((e as MouseEvent).clientY - screen.top) / ch);
      const b = term.buffer.active;
      const word = wordAt(b.getLine(b.viewportY + row)?.translateToString(true) ?? '', Math.floor(((e as MouseEvent).clientX - screen.left) / cw));
      const font = (term.options.fontFamily ?? '').split(',')[0].trim().replace(/^["']|["']$/g, '');
      if (word) invoke('look_up', { word: word.text, x: screen.left + word.start * cw, y: screen.top + (row + 0.8) * ch, font, size: term.options.fontSize ?? 13 }).catch(() => {});
    });
    let sgr = false;
    let carry = 0;
    const sgrMode = (on: boolean) => (params: (number | number[])[]) => {
      if (params.includes(1006)) sgr = on;
      return false;
    };
    term.parser.registerCsiHandler({ prefix: '?', final: 'h' }, sgrMode(true));
    term.parser.registerCsiHandler({ prefix: '?', final: 'l' }, sgrMode(false));
    term.attachCustomWheelEventHandler((e) => {
      if (!sgr || term.modes.mouseTrackingMode === 'none' || e.shiftKey) return true;
      const screen = el.querySelector('.xterm-screen')?.getBoundingClientRect();
      if (!screen?.height) return true;
      const cell = screen.height / term.rows;
      const { lines, carry: left } = wheelLines(e.deltaY, e.deltaMode, cell, devicePixelRatio, term.rows, carry);
      carry = left;
      const col = Math.min(term.cols, Math.max(1, Math.ceil((e.clientX - screen.left) / (screen.width / term.cols))));
      const row = Math.min(term.rows, Math.max(1, Math.ceil((e.clientY - screen.top) / cell)));
      if (lines) send(wheelReport(lines, col, row));
      e.preventDefault();
      return false;
    });
    term.attachCustomKeyEventHandler((e) => {
      if (intercept(id, e)) return false;
      const mod = e.metaKey ? 'meta+' : e.altKey ? 'alt+' : '';
      const seq = mod && MAC_KEYS[mod + e.key];
      if (seq) {
        if (e.type === 'keydown') send(seq);
        return false;
      }
      return !e.metaKey && !(e.ctrlKey && e.key === 'Tab');
    });
    const size = resizer(
      () => {
        const d = el.offsetWidth ? fit.proposeDimensions() : undefined;
        return d && d.cols > 0 && d.rows > 0 ? d : undefined;
      },
      (cols, rows) => {
        term.resize(cols, rows);
        onsize(id, cols, rows);
        invoke('pty_resize', { id, cols, rows }).catch(() => {});
      },
    );
    const onScheme = () => requestAnimationFrame(() => {
      Object.assign(term.options, css());
      size();
    });
    dark.addEventListener('change', onScheme);
    window.addEventListener('rume-theme', onScheme);
    const ro = new ResizeObserver(size);
    ro.observe(el);
    fit.fit();
    onsize(id, term.cols, term.rows);
    replayed.then(() => invoke<Pick[]>('pty_open', { id, folder, cols: term.cols || 100, rows: term.rows || 30, row: term.buffer.active.cursorY }))
      .then((picks) => onopen(id, picks))
      .catch((e) => term.write(`\r\ncould not start the shell: ${e}\r\n`));
    term.onData(send);

    let info = { status: '0', cwd: folder, branch: '', dirty: false };
    let inputAt: { y: number; x: number } | null = null;
    const label = (cwd: string) => (cwd === folder ? base(folder) : within(cwd, folder) ? `${base(folder)}/${cwd.slice(folder.length + 1)}` : tilde(cwd));
    const span = (text: string, cls: string) => Object.assign(document.createElement('span'), { textContent: text, className: cls });
    term.parser.registerOscHandler(6973, (data) => {
      const [status, cwd, branch, dirty] = data.split(';');
      info = { status, cwd: cwd ? slash(cwd) : folder, branch: branch ?? '', dirty: dirty === 'dirty' };
      if (cwd) oncwd(id, slash(cwd));
      return true;
    });
    const rows = new Map<IDecoration, IMarker>();
    term.parser.registerOscHandler(133, (data) => {
      const b = term.buffer.active;
      if (data === 'C') inputAt = null;
      if (data === 'B') {
        inputAt = { y: b.baseY + b.cursorY, x: b.cursorX };
        onprompt(id);
      }
      if (data !== 'A' || !showRow) return true;
      const marker = term.registerMarker(0);
      const at = { ...info };
      const deco = marker && term.registerDecoration({ marker, width: term.cols, layer: 'top' });
      for (const [old, line] of rows) if (line.line === marker?.line || line.isDisposed) { old.dispose(); rows.delete(old); }
      if (deco && marker) rows.set(deco, marker);
      const extra = invoke<{ pr: { number: number; url: string } | null; about: string | null }>('prompt_extra', { folder: at.cwd, branch: at.branch, harness }).catch(() => null);
      deco?.onRender((node) => {
        if (node.dataset.done) return;
        node.dataset.done = '1';
        node.classList.add('brow-host');
        const row = Object.assign(document.createElement('div'), { className: 'brow' });
        node.append(row);
        const home = inside(at.cwd, folder);
        if (icon && home) row.append(Object.assign(document.createElement('img'), { src: convertFileSrc(icon), alt: '' }));
        else row.append(Object.assign(document.createElement('span'), { className: 'cat', innerHTML: svg(home ? category : 'folder') }));
        row.append(span(label(at.cwd), 'name'));
        if (at.branch) row.append(span(` ${at.branch}${at.dirty ? '*' : ''}`, 'branch'));
        if (at.status !== '0') row.append(span(` ✗ ${at.status}`, 'fail'));
        extra.then((x) => {
          if (x?.pr) {
            const a = span(` #${x.pr.number}`, 'pr');
            a.title = x.pr.url;
            a.onclick = () => openUrl(x.pr!.url);
            row.insertBefore(a, row.querySelector('.fail'));
          }
          if (x?.about) row.append(span(x.about, 'about'));
        });
      });
      return true;
    });

    const HEX = /#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{3})(?![0-9a-zA-Z])/g;
    const seen = new Map<string, () => boolean>();
    let scan = 0;
    const swatches = () => {
      cancelAnimationFrame(scan);
      scan = requestAnimationFrame(() => {
        const b = term.buffer.active;
        for (const [key, alive] of seen) if (!alive()) seen.delete(key);
        for (let y = b.viewportY; y < b.viewportY + term.rows; y++) {
          const text = b.getLine(y)?.translateToString(true) ?? '';
          if (!text.includes('#')) continue;
          for (const m of text.matchAll(HEX)) {
            const key = `${y}:${m.index}:${m[0]}`;
            if (seen.has(key)) continue;
            const marker = term.registerMarker(y - (b.baseY + b.cursorY));
            const deco = marker && term.registerDecoration({ marker, x: m.index!, width: m[0].length, layer: 'top' });
            if (!deco) continue;
            seen.set(key, () => {
              const live = (b.getLine(marker.line)?.translateToString(true) ?? '').slice(m.index!, m.index! + m[0].length) === m[0];
              if (!live) { deco.dispose(); marker.dispose(); }
              return live;
            });
            deco.onRender((node) => {
              node.classList.add('hex');
              node.style.setProperty('--c', m[0]);
              node.style.setProperty('--n', String(m[0].length));
            });
          }
        }
      });
    };
    term.onWriteParsed(swatches);
    term.onScroll(swatches);

    register(id, {
      write: (d, done) => term.write(d, done),
      text: (n) => {
        const b = term.buffer.active;
        const out: string[] = [];
        for (let i = Math.max(0, b.length - n); i < b.length; i++) out.push(b.getLine(i)?.translateToString(true) ?? '');
        return out.join('\n').trim();
      },
      selection: () => term.getSelection().trim(),
      unselect: () => term.clearSelection(),
      paste: (t) => term.paste(t),
      find: (q, back) => (back ? search.findPrevious(q) : search.findNext(q)),
      focus: () => term.focus(),
      selectAll: () => term.selectAll(),
      clear: () => term.clear(),
      scroll: (to) => (to === 'top' ? term.scrollToTop() : to === 'bottom' ? term.scrollToBottom() : term.scrollPages(to === 'up' ? -1 : 1)),
      cursorRow: () => {
        const screen = el.querySelector('.xterm-screen')?.getBoundingClientRect();
        const height = screen ? screen.height / term.rows : 16;
        const b = term.buffer.active;
        return { top: el.offsetTop + (b.baseY + b.cursorY - b.viewportY) * height, height };
      },
      atShell: () => !!inputAt,
      atPrompt: () => {
        const b = term.buffer.active;
        return !!inputAt && inputAt.y === b.baseY + b.cursorY && inputAt.x === b.cursorX;
      },
    });
    term.focus();

    return () => {
      ro.disconnect();
      clearInterval(saver);
      window.removeEventListener('pagehide', save);
      dark.removeEventListener('change', onScheme);
      window.removeEventListener('rume-theme', onScheme);
      register(id, null);
      term.dispose();
    };
  });
</script>

<div class="term" class:hidden={!visible} bind:this={el}></div>

<style>
  .term { position: absolute; inset: 10px 6px 6px 14px; }
  .hidden { visibility: hidden; pointer-events: none; }
  .term :global(.xterm-viewport), .term :global(.xterm-screen) { background-color: transparent !important; }
  .term :global(.xterm-decoration.brow-host) { width: 100% !important; overflow: hidden; }
  .term :global(.xterm.enable-mouse-events) { cursor: text; }
  .term :global(.brow) { container-type: inline-size; display: flex; align-items: center; height: 100%; cursor: default; pointer-events: auto; font: var(--term-font-size)/1 var(--term-font); color: var(--term-fg); white-space: pre; overflow: hidden; }
  .term :global(.brow img), .term :global(.brow .cat) { display: block; flex-shrink: 0; width: 1.1em; height: 1.1em; border-radius: 3px; margin-right: 1ch; object-fit: cover; color: var(--dim); }
  .term :global(.brow .cat svg) { display: block; width: 100%; height: 100%; }
  .term :global(.brow .pr) { color: var(--accent); font-weight: 400; cursor: pointer; pointer-events: auto; }
  .term :global(.brow .pr:hover) { text-decoration: underline; }
  .term :global(.brow > span) { flex-shrink: 0; }
  .term :global(.brow .about) { flex: 0 1 auto; min-width: 0; max-width: 32ch; margin-left: auto; padding-left: 4ch; color: var(--dim); font-weight: 400; overflow: hidden; text-overflow: ellipsis; }
  @container (max-width: 70ch) { .term :global(.brow .about) { display: none; } }
  .term :global(.hex) { box-shadow: inset 0 0 0 1px var(--line); border-radius: 3px; pointer-events: none; }
  .term :global(.hex::before) { content: ''; position: absolute; left: 1px; top: 15%; width: calc(100% / var(--n) - 2px); height: 70%; border-radius: 2px; background: var(--c); box-shadow: inset 0 0 0 1px rgba(127, 127, 127, 0.35); }
  .term :global(.brow .branch) { color: var(--dim); font-weight: 400; }
  .term :global(.brow .fail) { color: var(--ansi-red, #d66); font-weight: 400; }
</style>
