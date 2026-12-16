<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { invoke, convertFileSrc } from '@tauri-apps/api/core';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { digits } from '$lib/digits';
  import Output from '$lib/Output.svelte';
  import Prose from '$lib/Prose.svelte';
  import { marks, opensFiles } from '$lib/shape';
  import { isQuestion, recents, remembered, whenReady, type Past, type Recent } from '$lib/memory';
  import { fileIcon } from '$lib/fileicons';
  import { keyOf, mod, os } from '$lib/os.svelte';
  import { base, isAbs, joinRelative } from '$lib/paths';

  export type Item = { kind: string; title: string; sub: string; folder: string; path?: string };
  export type Thinking = { key: string; request: string; folder: string; at: number };
  export type Did = { done?: string; find?: string; cmd?: string; risky?: boolean; say?: string; unsure?: { id: string; say: string }[] };
  type Run = { id: string; key: string; title: string; cmd: string; folder: string; at: number; log: string; doing: string };
  export type Later = { request: string; cmd: string; folder: string; risky: boolean };
  let { extra, start, seed = '', plan, current, tab, screen, harness, agent, icons, thinking, ontune, oncommand, onteach, onlog, onlater, ondone, onpick, onresume, onclose }: {
    extra: Item[];
    tab: string;
    screen: () => string;
    start?: string;
    seed?: string;
    plan?: Later | null;
    current: string;
    harness: string;
    agent: string | null | undefined;
    icons: Record<string, string | null>;
    thinking: Thinking[];
    ontune: (request: string) => Promise<string>;
    oncommand: (request: string) => Promise<Did>;
    onteach: (request: string, id: string) => Promise<Did>;
    onlog: (run: Run) => void;
    onlater: (later: Later) => void;
    ondone: (run: Run, ok: boolean) => void;
    onpick: (it: Item) => void;
    onresume: (folder: string, session: string, cmd: string, live: number | null, anyway: boolean) => boolean;
    onclose: () => void;
  } = $props();

  const KINDS = ['project', 'command', 'file', 'settings', 'qq'];
  const ACTS = ['command', 'settings', 'qq'];
  const HINT: Record<string, string> = { project: `every project on this ${os.machine}, ⏎ adds it`, command: 'push this, kill port 3000, or type c twice', settings: 'change settings, or type s twice', qq: 'quick question, or type q twice' };
  const off = (k: string) => (k === 'qq' && noAi ? 'needs the AI, turn it on in #settings' : '');
  const TWICE: Record<string, string> = { q: 'qq', s: 'settings', c: 'command' };
  let tapped = { key: '', at: 0 };
  let unsure = $state<{ id: string; say: string }[]>([]);
  let q = $state(untrack(() => seed));
  let scope = $state<string | null>(untrack(() => (start && !off(start) ? start : null)));
  let results = $state<Item[]>([]);
  const typingScope = $derived(q.match(/^#(\w*)$/)?.[1]);
  const scopes = $derived(typingScope === undefined ? [] : KINDS.filter((k) => (k + 's').startsWith(typingScope.toLowerCase())));
  let active = $state(0);
  let answer = $state('');
  let ran = $state<{ cmd: string; status: 'done' | 'failed' | 'running' | 'already'; text: string } | null>(null);
  let asking = $state(false);
  let planned = $state('');
  let working = $state('');
  let answeredBy = $state('');
  let running = $state<Run[]>([]);
  let now = $state(Date.now());
  const since = (at: number) => { const s = Math.max(0, Math.round((now - at) / 1000)); return s < 60 ? `${s}s` : s < 3600 ? `${Math.floor(s / 60)}m` : `${Math.floor(s / 3600)}h`; };
  let alive = true;
  $effect(() => () => { alive = false; });
  let past = $state<Past[]>([]);
  const loadPast = () => invoke<Past[]>('history').then((p) => (past = p)).catch(() => {});
  const recentList = $derived(
    scope !== 'command' || planned || unsure.length || asking ? [] : recents(past, now, current).filter((r) => !said.trim() || r.request.toLowerCase().includes(said.trim().toLowerCase())),
  );
  $effect(() => {
    if (scope !== 'command') return;
    loadPast();
    const load = () => invoke<Run[]>('running_commands').then((r) => { running = r; now = Date.now(); }).catch(() => {});
    load();
    const t = setInterval(load, 1000);
    return () => clearInterval(t);
  });
  let timer: ReturnType<typeof setTimeout>;
  let look = $state('');
  const noAi = $derived(agent === null);
  $effect(() => {
    const r = noAi && !acting ? results[active] : undefined;
    if (!r) return void (look = '');
    let gone = false;
    const t = setTimeout(async () => {
      const at = r.kind === 'project' ? r.folder : r.kind === 'file' ? r.path : undefined;
      const text = at ? await invoke<string>('peek', { path: at }).catch(() => '') : '';
      if (!gone) look = text;
    }, 120);
    return () => { clearTimeout(t); gone = true; };
  });

  const icon = (folder: string) => {
    const i = icons[folder];
    return i ? convertFileSrc(i) : null;
  };
  const name = base;
  const GROUP: Record<string, string> = { session: 'pick up where you left off', usual: 'usually around now', task: 'run here', log: 'latest notes' };
  const empty = $derived(!q.trim() && !scope);
  let resume = $state<{ it: Item; cmd: string; live: number | null } | null>(null);
  const shown = $derived(!!resume || (scope === 'command' && !!(ran || answer || planned)));
  const acting = $derived(!!scope && ACTS.includes(scope));

  async function home() {
    const found = await invoke<Item[]>('palette_home', { current }).catch(() => [] as Item[]);
    const tasks = await invoke<Item[]>('find', { query: '', extra: [], kind: 'task' }).catch(() => [] as Item[]);
    const runHere = tasks.filter((x) => x.folder === current).slice(0, 3);
    if (empty) { results = [...found, ...runHere]; active = 0; }
  }

  let says = $state<string[]>([]);
  $effect(() => {
    const s = scope;
    says = [];
    if (s && ACTS.includes(s)) invoke<string[]>('phrases', { scope: s }).then((p) => (says = p)).catch(() => {});
  });
  let said = $state('');
  let sayAt = $state(-1);
  const sayList = $derived(
    planned || unsure.length || asking ? [] : says.filter((s) => s.includes(said.trim().toLowerCase())).slice(0, said.trim() ? undefined : Math.max(0, 6 - recentList.length)),
  );
  const offers = $derived<{ text: string; recent?: Recent }[]>([...recentList.map((r) => ({ text: r.request, recent: r })), ...sayList.map((text) => ({ text }))]);

  function typed() {
    said = q;
    sayAt = -1;
    answer = '';
    ran = null;
    planned = '';
    later = null;
    resume = null;
    unsure = [];
    active = 0;
    const m = q.match(/^#(\w+)\s+(.*)$/);
    const k = m?.[1].toLowerCase().replace(/s$/, '');
    if (m && k && KINDS.includes(k) && !off(k)) { scope = k; q = m[2]; }
    clearTimeout(timer);
    if (scope === 'qq' && q.trim()) {
      const asked = q.trim();
      timer = setTimeout(async () => {
        const doable = await invoke<string | null>('is_action', { query: asked }).catch(() => null);
        if (scope !== 'qq' || q.trim() !== asked) return;
        results = suggest(doable, asked, `qq only answers. click or ${keyOf('tab_1')} to switch, Enter still asks`);
      }, 120);
      return;
    }
    if (scope === 'command' && isQuestion(q) && !off('qq')) {
      return void (results = [{ kind: 'do', title: `#qq ${q.trim()}`, sub: 'this is a question, qq answers it. ⇥ or click switches, Enter still runs it', folder: '' }]);
    }
    if (typingScope !== undefined || acting) return void (results = []);
    timer = setTimeout(async () => {
      if (empty) return home();
      const asked = q;
      const [found, doable] = await Promise.all([
        invoke<Item[]>('find', { query: q, extra, kind: scope, current }),
        !scope ? invoke<string | null>('is_action', { query: q }).catch(() => null) : null,
      ]);
      if (q !== asked) return;
      results = [...suggest(doable, q.trim(), `Enter switches to #${doable}, nothing changes yet`), ...found];
      active = 0;
    }, 90);
  }

  let handed = untrack(() => plan);
  let later = $state<Later | null>(null);
  $effect(() => {
    extra;
    untrack(() => {
      if (empty) home();
      else typed();
      if (handed) [planned, later, handed] = [handed.cmd, handed, null];
    });
  });

  const suggest = (doable: string | null, text: string, tail: string): Item[] =>
    doable && !off(doable) ? [{ kind: 'do', title: `#${doable} ${text}`, sub: `${doable === 'settings' ? 'this changes how Rume looks or works' : 'this asks for something to be done'}. ${tail}`, folder: '' }] : [];

  const fileItem = (p: string): Item => ({ kind: 'file', title: base(p), sub: p, folder: current, path: isAbs(p) ? p : joinRelative(current, p) });

  async function pick(r: Item) {
    if (r.kind === 'session' && r.path) {
      let found: [string, number | null];
      try { found = await invoke<[string, number | null]>('resume_for', { session: r.path }); } catch (e) { return void (answer = String(e)); }
      const [cmd, live] = found;
      if (!onresume(r.folder, r.path, cmd, live, false)) resume = { it: r, cmd, live };
      return;
    }
    if (r.kind !== 'do') return onpick(r);
    const keep = q.trim();
    setScope(r.title.match(/^#(\w+)/)?.[1] ?? 'command');
    q = keep;
    said = keep;
  }

  function setScope(k: string | null) {
    if (k && off(k)) return;
    scope = k;
    q = '';
    typed();
  }

  async function stop(r: Run) {
    await invoke('stop_run', { key: r.key });
    running = await invoke<Run[]>('running_commands');
  }

  async function run(cmd: string, folder = current, title = q.trim()) {
    working = `$ ${cmd}`;
    const r = await invoke<{ run: Run; already: boolean; done: boolean; ok: boolean; output: string }>('run_command', { cmd, title, folder });
    if (r.done && !alive) return ondone(r.run, r.ok);
    if (r.done) invoke('history_opened', { id: r.run.id }).then(loadPast);
    const found = r.done && r.ok ? r.output.trim().split('\n').filter(Boolean) : [];
    if (found.length === 1 && opensFiles(q) && marks(found[0]).segs.every((s) => s.tag === 'path')) return pick(fileItem(found[0]));
    ran = r.already ? { cmd, status: 'already', text: `started ${since(r.run.at)} ago, not started twice` }
      : r.done ? { cmd, status: r.ok ? 'done' : 'failed', text: r.output }
      : { cmd, status: 'running', text: 'it keeps going in the background, see the running list below' };
    running = await invoke<Run[]>('running_commands');
  }

  async function did(r: Did, request = q.trim(), folder = current) {
    const onIt = alive && scope === 'command' && q.trim() === request;
    const when = r.cmd ? whenReady({ risky: !!r.risky, here: await getCurrentWindow().isFocused(), onIt }) : null;
    if (when === 'hold') return onlater({ request, cmd: r.cmd!, folder, risky: !!r.risky });
    unsure = r.unsure ?? [];
    if (r.find) {
      if (!alive) return;
      setScope(null);
      q = said = r.find;
      return typed();
    }
    if (r.done) answer = r.done;
    else if (r.say) answer = r.say;
    else if (when === 'ask') planned = r.cmd ?? '';
    else if (r.cmd) await run(r.cmd, folder, request);
    else if (!unsure.length) answer = 'not sure how to do that yet. say it another way, or try #project or #file';
    active = 0;
  }

  async function meant(id: string) {
    const request = q;
    unsure = [];
    asking = true;
    working = 'got it, remembering that…';
    try { await did(await onteach(request, id)); } catch (e) { answer = String(e); }
    asking = false;
  }

  async function ask() {
    if (resume) return void onresume(resume.it.folder, resume.it.path!, resume.cmd, resume.live, true);
    if (!q.trim() && !planned && results[active] && !scope) return pick(results[active]);
    if ((!q.trim() && !planned) || asking) return;
    const top = results[active];
    const lookup = q.trim().toLowerCase();
    if (!acting && top && (top.kind === 'do' || !/\s/.test(lookup) || [top.title, top.sub].some((x) => x.toLowerCase() === lookup))) return pick(top);
    asking = true;
    answer = '';
    ran = null;
    try {
      if (scope === 'command') {
        const request = q.trim();
        const offer = offers[sayAt];
        const hit = remembered(past, request, current, offer?.text === request ? offer.recent : undefined);
        if (planned) {
          const cmd = planned;
          planned = '';
          await run(cmd, later?.folder ?? current);
        } else if (hit) {
          await run(hit.cmd, hit.folder, hit.request);
        } else {
          working = agent ? `${harness} is working out how…` : 'working out how…';
          const folder = current;
          await did(await oncommand(request), request, folder);
        }
      } else if (scope === 'settings') answer = await ontune(q);
      else if (scope === 'qq') {
        const doing = running.filter((r) => r.folder === current).map((r) => `${r.cmd} for ${since(r.at)}`).join('; ');
        answer = await invoke<string>('quick_question', { query: q, folder: current, harness, doing, tab, screen: screen() });
        answeredBy = harness;
      }
      else if (isQuestion(q) && !off('qq')) {
        const keep = q.trim();
        asking = false;
        setScope('qq');
        q = keep;
        said = keep;
        return ask();
      } else if (results[active]) pick(results[active]);
    } catch (e) {
      answer = String(e);
    }
    asking = false;
  }

  function key(e: KeyboardEvent) {
    const twice = TWICE[e.key];
    if (twice && !e.metaKey && !e.ctrlKey && !scope && q === e.key && !e.repeat && tapped.key === e.key && Date.now() - tapped.at < 180 && !off(twice)) {
      e.preventDefault();
      return setScope(twice);
    }
    tapped = { key: e.key, at: Date.now() };
    if (scopes.length && ['Enter', 'Tab', ' '].includes(e.key)) { e.preventDefault(); return setScope(scopes[Math.min(active, scopes.length - 1)]); }
    if (scopes.length && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) { e.preventDefault(); active = (active + (e.key === 'ArrowDown' ? 1 : scopes.length - 1)) % scopes.length; return; }
    if (e.key === 'Backspace' && !q && scope) { e.preventDefault(); return setScope(null); }
    if (unsure.length && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) { e.preventDefault(); active = (active + (e.key === 'ArrowDown' ? 1 : unsure.length - 1)) % unsure.length; return; }
    if (unsure.length && e.key === 'Enter') { e.preventDefault(); return void meant(unsure[Math.min(active, unsure.length - 1)].id); }
    if (e.key === 'Tab' && !e.shiftKey && results[0]?.kind === 'do') { e.preventDefault(); return pick(results[0]); }
    if (offers.length && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
      e.preventDefault();
      const n = offers.length;
      sayAt = e.key === 'ArrowDown' ? (sayAt + 1) % n : sayAt <= 0 ? n - 1 : sayAt - 1;
      q = offers[sayAt].text;
      tick().then(() => document.querySelector('.say.active')?.scrollIntoView({ block: 'nearest' }));
      return;
    }
    if (e.key === 'Escape' && resume) { e.preventDefault(); resume = null; }
    else if (e.key === 'Escape') { e.preventDefault(); onclose(); }
    else if (e.key === 'ArrowDown') { e.preventDefault(); active = Math.min(active + 1, results.length - 1); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); active = Math.max(active - 1, 0); }
    else if (e.key === 'Enter' && scope === 'project') { e.preventDefault(); if (results[active]) onpick(results[active]); }
    else if (e.key === 'Enter' && mod(e) && results[active]) pick(results[active]);
    else if (e.key === 'Enter') { e.preventDefault(); ask(); }
  }

  function pickNth(n: number) {
    if (scopes[n]) setScope(scopes[n]);
    else if (unsure[n]) meant(unsure[n].id);
    else if (results[n]) pick(results[n]);
  }
</script>

<button class="scrim" aria-label="Close search" onclick={onclose}></button>
<div class="palette" role="dialog" aria-label="Search" tabindex="-1"
  onmousedown={(e) => { if ((e.target as Element).closest('button')) e.preventDefault(); }}
  onkeydown={(e) => { if (!(e.target as Element).closest('input')) key(e); }}>
  <div class="field">
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></svg>
    {#if scope}<button class="chip" onclick={() => setScope(null)} title="⌫">#{scope} ×</button>{/if}
    <input use:digits={pickNth} bind:value={q} oninput={typed} onkeydown={key} aria-label="Search" autocomplete="off" autocapitalize="off" spellcheck="false"
      placeholder={scope === 'qq' ? 'quick question, about what you are doing or anything else' : scope === 'settings' ? 'change settings in plain words' : scope === 'command' ? 'say what to do, like: clone github.com/you/repo' : scope ? `search ${scope}s` : !noAi ? 'Search projects, files, notes and prompts. A question goes to qq, # narrows it' : 'Search projects, files, notes and prompts. # narrows it'} />
    <span class="dim small">esc</span>
  </div>

  {#if resume}
    <div class="answer"><div class="stack"><pre class="shellout">$ {resume.cmd}</pre><span class="dim small">{resume.it.title}. {resume.live ? 'It is already open in another terminal, a second copy can clash. ' : ''}Perform? Enter runs it in {name(resume.it.folder)}, Esc goes back.</span></div></div>
  {:else if asking}
    <div class="answer dim">{scope === 'settings' ? 'changing the settings…' : scope === 'command' ? working : `${harness} is thinking…`}</div>
  {:else if planned}
    <div class="answer"><div class="stack"><pre class="shellout">$ {planned}</pre><span class="dim small">{later ? 'Worked out while you were away. ' : ''}{planned.includes('git commit') ? 'Rume wrote this commit for you, so look it over. ' : !later || later.risky ? 'This one can delete or overwrite things. ' : ''}Perform? Enter runs it in {name(later?.folder ?? current) || '~'}, or change your words.</span></div></div>
  {:else if answer && scope === 'command' && answer.includes(`git isn't on this ${os.machine}`)}
    <div class="answer"><div class="stack">
      <p>Git isn't on this {os.machine} yet. {os.git_help[0]}, about a five minute install.</p>
      <div><button class="do main" onclick={() => { invoke('install_git'); answer = 'The installer is open. Come back here when it finishes and say it again.'; }}>{os.git_help[1]}</button></div>
    </div></div>
  {:else if ran && scope === 'command'}
    <div class="answer"><Output {...ran} onfile={(p) => pick(fileItem(p))} /></div>
  {:else if answer && scope === 'command'}
    <div class="answer"><pre class="shellout">{answer}</pre></div>
  {:else if answer}
    <div class="answer">
      <div class="stack">
        <Prose text={answer} />
        <span class="dim small">Answered by {answeredBy || harness}</span>
      </div>
    </div>
  {/if}

  <div class="list">
    {#each scopes as k, i (k)}
      <button class="row" class:active={i === active} class:off={!!off(k)} disabled={!!off(k)} onmouseenter={() => (active = i)} onclick={() => setScope(k)}>
        <span class="blank hash">#</span><span class="grow">{k}</span><span class="dim small">{off(k) || (HINT[k] ?? `only ${k}s`)}</span><span class="dim small key">{keyOf(`tab_${i + 1}`)}</span>
      </button>
    {/each}
    {#each shown ? [] : results as r, i (r.kind + r.title + r.folder + i)}
      {#if empty && r.kind !== results[i - 1]?.kind}<h3 class="group dim small">{GROUP[r.kind] ?? r.kind}</h3>{/if}
      <button class="row" class:active={i === active} onmouseenter={() => (active = i)} onclick={() => pick(r)}>
        {#if r.kind === 'do'}<span class="blank hash">#</span>{:else if r.kind === 'file'}<span class="ficon">{@html fileIcon(r.path ?? r.title)}</span>{:else if icon(r.folder)}<img src={icon(r.folder)} alt="" />{:else}<span class="blank"></span>{/if}
        <span class="stack grow">
          <span class="clip">{r.title}</span>
          <span class="clip dim small">{r.sub || name(r.folder)}</span>
        </span>
        {#if !empty}<span class="dim small">{r.kind === 'do' ? 'try' : r.kind}</span>{/if}
        <span class="dim small key">{i < 9 ? keyOf(`tab_${i + 1}`) : ''}</span>
      </button>
    {/each}
    {#if unsure.length}
      <h3 class="group dim small">did you mean</h3>
      {#each unsure as u, i (u.id)}
        <button class="row" class:active={i === active} onmouseenter={() => (active = i)} onclick={() => meant(u.id)}>
          <span class="blank hash">?</span>
          <span class="grow">{u.say}</span>
          <span class="dim small">Rume remembers your words</span>
          <span class="dim small key">{keyOf(`tab_${i + 1}`)}</span>
        </button>
      {/each}
    {/if}
    {#if scope === 'command' && (running.length || thinking.length)}
      <h3 class="group dim small">running</h3>
      {#each thinking as t (t.key)}
        <div class="row" title={t.key}>
          {#if icon(t.folder)}<img src={icon(t.folder)} alt="" />{:else}<span class="blank"></span>{/if}
          <span class="stack grow"><span class="clip">{t.request}</span><span class="clip dim small">{name(t.folder)}</span></span>
          <span class="dim small">working out how · {since(t.at)}</span>
        </div>
      {/each}
      {#each running as r (r.key)}
        <div class="runrow">
          <button class="row" onclick={() => onlog(r)} title={r.cmd}>
            {#if icon(r.folder)}<img src={icon(r.folder)} alt="" />{:else}<span class="blank"></span>{/if}
            <span class="stack grow"><span class="clip">{r.title}</span><span class="clip dim small">{r.doing || 'working…'}</span><span class="clip dim small">{name(r.folder)} · {r.cmd}</span></span>
            <span class="dim small">{since(r.at)}</span>
          </button>
          <button class="halt dim small" onclick={() => stop(r)} title="stop it">stop</button>
        </div>
      {/each}
    {/if}
    {#if acting && !asking && !shown && !unsure.length}
      {#if !answer && !said.trim()}
        <p class="dim pad">{scope === 'command'
          ? 'Say it your way, or ↑↓ to pick one. A git link gets cloned, a project name opens it, deleting waits for a second Enter. Leave before it is ready and Rume asks before doing it.'
          : 'Say it your way, or ↑↓ to pick one. Enter applies it.'}</p>
      {/if}
      {#if recentList.length}
        <h3 class="group dim small">recent</h3>
        {#each recentList as r, i (r.id)}
          <button class="row say" class:active={i === sayAt} onclick={() => { sayAt = i; q = r.request; ask(); }} title={r.cmd}>
            <span class="hash blank">{r.state === 'ok' ? '✓' : '✗'}</span>
            <span class="stack grow"><span class="clip">{r.request}</span><span class="clip dim small">{name(r.folder)} · {r.cmd}</span></span>
            <span class="dim small">{r.times > 1 ? `${r.times}× · ` : ''}{since(r.at)}</span>
          </button>
        {/each}
      {/if}
      {#if sayList.length}
        <h3 class="group dim small">try saying</h3>
        {#each sayList as s, i (s)}
          <button class="row say" class:active={i + recentList.length === sayAt} onclick={() => { q = s; ask(); }}>
            <span class="hash blank">#</span><span class="grow clip">{s}</span>
          </button>
        {/each}
      {/if}
    {:else if scope === 'project' && !results.length}
      <p class="dim pad">{q.trim() ? `No project by that name. ${keyOf('open_folder')} picks any folder.` : 'Looking…'}</p>
    {:else if !acting && q.trim().length > 2 && !scopes.length && !results.length && !answer && !asking}
      <p class="dim pad">No match on this {os.machine}.{isQuestion(q) && !off('qq') ? ' Enter asks qq.' : ''}</p>
    {/if}
  </div>
  {#if look}<pre class="peek">{look}</pre>{/if}
  <div class="foot dim small"><span>{acting ? `⌫ to leave ${scope}` : scope ? `only ${scope}s, ⌫ to widen` : noAi ? '#project #command #file #settings' : '#project #command #file #settings, qq asks'}</span><span>{scope === 'project' ? 'Enter adds it to the sidebar' : scope === 'command' ? 'Enter does it' : scope === 'settings' ? 'Enter applies it' : scope === 'qq' ? `Enter asks ${harness}` : !noAi ? 'Enter opens, a question goes to qq' : 'Enter opens'}</span></div>
</div>

<style>
  .answer { display: flex; gap: 12px; padding: 16px; animation: rise 0.2s ease-out; }
  .answer + .list { border-top: 1px solid var(--line); }
  .answer p { margin: 0; line-height: 1.5; user-select: text; white-space: pre-line; word-break: break-word; }
  .shellout { margin: 0; font: inherit; white-space: pre-wrap; word-break: break-word; max-height: 40vh; overflow: auto; user-select: text; -webkit-user-select: text; cursor: text; }
  .stack { display: flex; flex-direction: column; gap: 8px; min-width: 0; }
  .row .stack { gap: 1px; }
  .runrow { display: flex; align-items: center; gap: 4px; }
  .runrow .row { flex: 1; min-width: 0; }
  .halt { flex-shrink: 0; padding: 4px 8px; border-radius: var(--r); cursor: pointer; }
  .halt:hover { color: var(--text); background: var(--soft); }
  .list { max-height: 360px; }
  .row.off { opacity: 0.45; cursor: default; }
  .blank { width: 18px; height: 18px; border-radius: 4px; flex-shrink: 0; background: var(--soft); }
  .hash { display: grid; place-items: center; color: var(--accent); font-size: 12px; }
  .chip { padding: 1px 6px; border-radius: var(--r); background: var(--soft); color: var(--text); white-space: nowrap; }
  .chip:hover { background: var(--sel); }
  .peek { margin: 0; padding: 10px 16px; max-height: 30vh; overflow: auto; border-top: 1px solid var(--line); color: var(--dim); font-size: 11px; white-space: pre-wrap; word-break: break-word; }
  .group { margin: 0; padding: 8px 10px 3px; font-weight: 400; }
  .group:first-child { padding-top: 2px; }
  .foot { display: flex; justify-content: space-between; padding: 9px 16px; border-top: 1px solid var(--line); background: var(--side); }
</style>
