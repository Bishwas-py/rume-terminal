<script lang="ts">
  import '../app.css';
  import { onMount } from 'svelte';
  import { flip } from 'svelte/animate';
  import { invoke, convertFileSrc } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWindow, currentMonitor, LogicalSize } from '@tauri-apps/api/window';
  import { isPermissionGranted, requestPermission, sendNotification } from '@tauri-apps/plugin-notification';
  import { stepSizes, sizesOn, textSize, type Sizes } from '$lib/zoom';
  import { open as pick } from '@tauri-apps/plugin-dialog';
  import { openPath, openUrl, revealItemInDir } from '@tauri-apps/plugin-opener';
  import TaskLog from '$lib/TaskLog.svelte';
  import Reader from '$lib/Reader.svelte';
  import Term, { type TermApi, type Pick, screenKey } from '$lib/Term.svelte';
  import { snapshot, unpack } from '$lib/restore';
  import Search, { type Item, type Did, type Thinking, type Later } from '$lib/Search.svelte';
  import SettingsBox, { type Settings } from '$lib/Settings.svelte';
  import { svg } from '$lib/categories';
  import { fileIcon } from '$lib/fileicons';
  import { seenLinks } from '$lib/shape';
  import { base, caps, isKeyLabel, keyFor, keyOf, os, slash, tilde, within } from '$lib/os.svelte';
  import { copyText, pasteText } from '$lib/copy.svelte';
  import { inField, rightClick } from '$lib/platform';
  import { ago as agoAt, droppedText, shellPath } from '$lib/format';
  import { dropAt, insertAfter, keepOrder, moved, picksTop, projectAt, shiftOf, tabState, working } from '$lib/tabs';
  import { selectAllIn } from '$lib/editor';
  import Files, { ASSET, type Asset } from '$lib/Files.svelte';

  type Folder = { path: string; name: string; last: string; at: number; icon: string | null; category: string; harness: string; root: boolean; said: string | null; pinned?: boolean; transient?: boolean; missing?: boolean; state?: 'running' | 'waiting' | 'idle'; out?: number };
  type Entry = { text: string; folder: string; at: number; image?: string; images?: string[] };

  const BUILT_IN = ['system', 'paper', 'night', 'focus'];
  const ENTRY = 'text/x-rume-entry';
  const SEP = '\u0001';
  const folderOf = (id: string) => Object.keys(tabs).find((f) => tabs[f].includes(id)) ?? id.split(SEP)[0];

  let folders = $state<Folder[]>([]);
  let current = $state('');
  let tabs = $state<Record<string, string[]>>({});
  let active = $state<Record<string, string>>({});
  let titles = $state<Record<string, string>>({});
  type Sess = { last: string; at: number; out: number; state: 'running' | 'waiting' | 'idle'; done?: boolean };
  let sess = $state<Record<string, Sess>>({});
  let sizes = $state<Record<string, [number, number]>>({});
  let log = $state<Entry[]>([]);
  let blank = $state(true);
  let preview = $state<string | null>(null);
  let harness = $state('');
  let found = $state<string | null | undefined>(undefined);
  let assets = $state<Record<string, Asset[]>>({});
  let commands = $state<Record<string, { cmd: string; at: number }[]>>({});
  let picks = $state<Record<string, Pick[]>>({});
  let pickAt = $state(0);
  let pickTop = $state<number | null>(null);
  let rowH = $state(16);
  let screenH = $state(0);
  let selPath = $state('');
  let tab = $state<'files' | 'task'>('files');
  type Task = { pid: number; cmd: string; name: string; secs: number; ports: number[]; log: string | null; tab: string; by: string };
  let tasks = $state<{ folder: string; list: Task[] }>({ folder: '', list: [] });
  let logs = $state<Record<string, { path: string; title: string }>>({});
  let readers = $state<Record<string, string>>({});
  const dur = (s: number) => (s < 60 ? `${s}s` : s < 3600 ? `${Math.floor(s / 60)}m` : s < 86400 ? `${Math.floor(s / 3600)}h` : `${Math.floor(s / 86400)}d`);
  let searching = $state(false);
  let scopeAt = $state<string | undefined>();
  let projects = $state<Item[]>([]);
  let finding = $state(false);
  let findQ = $state('');
  let link = $state<{ from: string; to: string; on: string } | null>(null);
  const quoted = (p: string) => (/^[\w@%+=:,./~-]+$/.test(p) ? p : `'${p.replaceAll("'", `'\\''`)}'`);
  $effect(() => {
    if (link && sid !== link.on) link = null;
  });
  type Choice = { key: string; name: string; at: number; file: string };
  let choices = $state<Choice[] | null>(null);
  let chosen = $state('');
  const HANDOFF_KEYS = ['ArrowUp', 'ArrowDown', 'Enter', 'Escape'];
  function handoffKey(e: KeyboardEvent) {
    if (!link || e.metaKey || e.ctrlKey || !HANDOFF_KEYS.includes(e.key)) return false;
    e.preventDefault();
    if (e.type !== 'keydown') return true;
    if (e.key === 'Escape') link = null;
    else if (e.key === 'Enter') handOver();
    else if (choices?.length) {
      const i = choices.findIndex((c) => c.key === chosen);
      chosen = choices[Math.min(choices.length - 1, Math.max(0, i + (e.key === 'ArrowUp' ? -1 : 1)))].key;
      requestAnimationFrame(() => document.querySelector('.sessions .on')?.scrollIntoView({ block: 'nearest' }));
    }
    return true;
  }
  async function openLink(from: string, to: string) {
    const tab = active[to] ?? to;
    if (!(await invoke<string | null>('agent_in_tab', { id: tab }).catch(() => null))) {
      select(to);
      return void setTimeout(() => invoke('pty_write', { id: active[to] ?? to, data: quoted(from) + ' ' }), 200);
    }
    link = { from, to, on: sid };
    choices = null;
    const saved = await invoke<{ file: string; name: string; at: number }[]>('folder_sessions', { folder: from }).catch(() => []);
    if (link?.from !== from) return;
    choices = [...saved.map((s) => ({ key: s.file, ...s })), { key: 'path', name: from, at: 0, file: from }];
    chosen = choices[0]?.key ?? '';
  }
  let themes = $state({ dir: '', list: [] as string[], current: 'system' });
  let themeOpen = $state(false);
  let maximized = $state(false);
  let settings = $state<Settings>({ see_through: 5, font_size: 0, panel_size: 0, fit_screen: false, screen_sizes: {}, font: '', suggest_on_open: true, prompt_row: true, combined_tabs: false, ai: true, bg: '' });
  const agent = $derived(settings.ai === false ? null : found);
  let settingsOpen = $state(false);
  let tip = $state<{ text: string; x: number; y: number } | null>(null);
  let now = $state(Date.now());
  let indexing = $state<{ label: string; detail: string }[] | null>(null);
  let spin = $state(0);
  let showNav = $state(localStorage.getItem('rume-nav') !== '0');
  let showAside = $state(localStorage.getItem('rume-aside') !== '0');
  // Small or tiled windows: panels fold away below these widths; the header buttons still peek one open.
  const NAV_MIN = 760, ASIDE_MIN = 1100;
  let vw = $state(window.innerWidth);
  let peek = $state<'nav' | 'aside' | null>(null);
  const folds = (min: number) => os.pc && vw < min;
  const navOn = $derived(folds(NAV_MIN) ? peek === 'nav' : showNav);
  const asideOn = $derived(folds(ASIDE_MIN) ? peek === 'aside' : showAside);
  $effect(() => {
    const onResize = () => { vw = window.innerWidth; if (vw >= ASIDE_MIN) peek = null; };
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  });
  const W = { nav: 256, aside: 320 };
  let widths = $state({ nav: +localStorage.getItem('rume-nav-w')! || W.nav, aside: +localStorage.getItem('rume-aside-w')! || W.aside });

  function resize(e: PointerEvent, which: 'nav' | 'aside') {
    const start = e.clientX, from = widths[which], dir = which === 'nav' ? 1 : -1;
    const move = (m: PointerEvent) => { widths[which] = Math.min(640, Math.max(180, from + dir * (m.clientX - start))); };
    const up = () => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
      document.body.classList.remove('resizing');
      localStorage.setItem(`rume-${which}-w`, String(widths[which]));
    };
    document.body.classList.add('resizing');
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
  }

  let assetsH = $state(+localStorage.getItem('rume-assets-h')! || 0);
  function readLayout() {
    showNav = localStorage.getItem('rume-nav') !== '0';
    showAside = localStorage.getItem('rume-aside') !== '0';
    widths = { nav: +localStorage.getItem('rume-nav-w')! || W.nav, aside: +localStorage.getItem('rume-aside-w')! || W.aside };
    assetsH = +localStorage.getItem('rume-assets-h')! || 0;
  }
  function resizeAssets(e: PointerEvent) {
    const box = (e.currentTarget as HTMLElement).nextElementSibling as HTMLElement;
    const start = e.clientY, from = box.offsetHeight, max = box.parentElement!.clientHeight - 120;
    const move = (m: PointerEvent) => { assetsH = Math.min(max, Math.max(100, from - (m.clientY - start))); };
    const up = () => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
      document.body.classList.remove('resizing', 'rows');
      localStorage.setItem('rume-assets-h', String(assetsH));
    };
    document.body.classList.add('resizing', 'rows');
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
  }

  function resetWidth(which: 'nav' | 'aside') {
    widths[which] = W[which];
    localStorage.removeItem(`rume-${which}-w`);
  }
  let composer = $state<HTMLDivElement>();
  let themeStyle: HTMLStyleElement;
  const terms: Record<string, TermApi> = {};
  let dragFrom = $state('');

  const roots = $derived(folders.filter((f) => f.root));
  const home = $derived(roots.find((r) => r.name === '~')?.path ?? os.home);
  const sorted = $derived(
    folders.filter((f) => f.pinned && !f.root && !f.transient).sort((a, b) => Number(b.state === 'waiting') - Number(a.state === 'waiting') || b.at - a.at),
  );
  let held = $state<string[]>([]);
  let navHover = false;
  let holdTimer: ReturnType<typeof setTimeout>;
  const list = $derived(
    held.length ? [...held.flatMap((p) => sorted.filter((f) => f.path === p)), ...sorted.filter((f) => !held.includes(f.path))] : sorted,
  );
  function hold(ms = 0) {
    clearTimeout(holdTimer);
    if (!held.length) held = sorted.map((f) => f.path);
    if (ms) holdTimer = setTimeout(() => (held = []), ms);
  }
  const moveMs = matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 220;
  const cur = $derived(folders.find((f) => f.path === current));
  const sid = $derived(active[current] ?? current);
  const curTabs = $derived(tabs[current] ?? []);
  const order = $derived([...roots, ...list].flatMap((f) => tabs[f.path] ?? []));
  let combinedOrder = $state<string[]>([]);
  const barTabs = $derived(settings.combined_tabs ? keepOrder(combinedOrder, order) : curTabs);
  $effect(() => {
    if (settings.combined_tabs && barTabs.join() !== combinedOrder.join()) combinedOrder = barTabs;
  });
  function reorderBar(from: number, to: number) {
    const next = moved(barTabs, from, to);
    if (settings.combined_tabs) combinedOrder = next;
    else tabs[current] = next;
  }
  const iconOf = (id: string) => folders.find((f) => f.path === folderOf(id))?.icon;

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
      if (to !== d.from) reorderBar(d.from, to);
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
  const curAssets = $derived(assets[current] ?? []);
  const curTasks = $derived(tasks.folder === current ? tasks.list : []);

  function pollTasks() {
    const folder = current;
    if (!folder || !asideOn) return;
    invoke<Task[]>('folder_tasks', { folder, ai: agent ?? '' }).then((list) => { if (folder === current) tasks = { folder, list }; }).catch(() => {});
  }

  function expand(t: Task) {
    if (!t.log) return show(t.tab);
    logTab(`log${t.pid}`, t.log, t.name);
  }

  function sideTab(folder: string, key: string, title: string) {
    const id = `${folder}${SEP}${key}`;
    if (!tabs[folder]?.includes(id)) tabs[folder] = [...(tabs[folder] ?? []), id];
    titles[id] = title.length > 24 ? `${title.slice(0, 23)}…` : title;
    return id;
  }

  function logTab(key: string, path: string, cmd: string, folder = current) {
    if (folder !== current) select(folder);
    const id = sideTab(folder, key, cmd);
    logs[id] = { path, title: cmd };
    active[folder] = id;
  }
  type Finished = { id: string; title: string; cmd: string; folder: string; log: string; ok: boolean };
  type Notice = { kind: 'done'; run: Finished } | { kind: 'ready'; later: Later } | { kind: 'open'; request: string; path: string };
  let notice = $state<Notice | null>(null);
  let waiting: Notice | null = null;
  let noticeTimer: ReturnType<typeof setTimeout>;
  function openNotice(n: Notice) {
    notice = null;
    if (n.kind === 'open') return void openFolder(n.path);
    if (n.kind === 'ready') {
      if (n.later.folder !== current) select(n.later.folder);
      return void openSearch('command', n.later.request, n.later);
    }
    searching = false;
    invoke('history_opened', { id: n.run.id });
    logTab(n.run.id, n.run.log, n.run.title, n.run.folder);
  }
  async function tell(n: Notice) {
    if (await getCurrentWindow().isFocused()) {
      if (n.kind === 'ready') return openNotice(n);
      notice = n;
      clearTimeout(noticeTimer);
      noticeTimer = setTimeout(() => (notice = null), 10000);
      return;
    }
    waiting = n;
    let ok = await isPermissionGranted();
    if (!ok) ok = (await requestPermission()) === 'granted';
    if (!ok) return;
    if (n.kind === 'open') sendNotification({ title: n.request, body: `ready to open ${nameOf(n.path)}, click to open it` });
    else if (n.kind === 'ready') sendNotification({ title: n.later.request, body: 'ready to do, click to see it and say go' });
    else sendNotification({ title: n.run.title, body: n.run.ok ? 'done, click to see the result' : 'it failed, click to see why' });
  }
  const readyLater = (later: Later) => tell({ kind: 'ready', later });

  function openFile(path: string, folder?: string) {
    const owner = folders.filter((f) => within(path, f.path)).sort((a, b) => b.path.length - a.path.length)[0]?.path;
    const f = folder ?? owner ?? current;
    if (!f) return;
    const id = sideTab(f, `file:${path}`, nameOf(path));
    readers[id] = path;
    show(id);
  }

  function findNext(back = false) {
    if (!findQ) return void (finding = true);
    if (readers[sid]) window.dispatchEvent(new CustomEvent('rume-find', { detail: { q: findQ, back } }));
    else terms[sid]?.find(findQ, back);
  }

  async function openPrinted(path: string) {
    const full = path.replace(/^~(?=\/)/, os.home);
    if ((await invoke<string | null>('read_file', { path: full }).catch(() => null)) != null) openFile(full);
  }
  let extraIcons = $state<Record<string, string | null>>({});
  const icons = $derived({ ...extraIcons, ...Object.fromEntries(folders.map((f) => [f.path, f.icon])) });
  const projectRoots = $derived(roots.filter((r) => r.name !== '~'));
  const curPicks = $derived(picks[sid] ?? []);
  const days = $derived(Object.entries(Object.groupBy(log, (e) => dayOf(e.at))));
  const searchExtra = $derived<Item[]>([
    ...projects,
    ...Object.values(assets).flat().map((a) => ({ kind: 'file', title: a.name, sub: a.by, folder: a.folder, path: a.path })),  ]);

  const src = (p: string | null | undefined) => (p ? convertFileSrc(p) : '');
  const nameOf = base;
  const SPIN = '⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏';
  function toggle(which: 'nav' | 'aside', peekable = true) {
    if (peekable && folds(which === 'nav' ? NAV_MIN : ASIDE_MIN)) {
      peek = peek === which ? null : which;
      setTimeout(() => window.dispatchEvent(new Event('resize')), 0);
      return;
    }
    if (which === 'nav') showNav = !showNav;
    else showAside = !showAside;
    localStorage.setItem('rume-nav', showNav ? '1' : '0');
    localStorage.setItem('rume-aside', showAside ? '1' : '0');
    setTimeout(() => window.dispatchEvent(new Event('resize')), 0);
  }
  async function suggestNow(id = sid) {
    if (!id || !terms[id]?.atPrompt()) return;
    picks[id] = await invoke<Pick[]>('suggest_now', { id });
    pickAt = 0;
    placePicks();
  }
  const ago = (t: number) => agoAt(t, now);
  const clock = (t: number) => new Date(t).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit', hour12: false });
  function dayOf(t: number) {
    const d = Math.floor(now / 86400000) - Math.floor(t / 86400000);
    return d <= 0 ? 'today' : d === 1 ? 'yesterday' : new Date(t).toLocaleDateString(undefined, { weekday: 'short', day: 'numeric', month: 'short' }).toLowerCase();
  }
  const stateText = (f: { state?: string; at: number }) => (f.state === 'waiting' ? 'waiting on you' : f.state === 'running' ? 'running' : f.at ? ago(f.at) : '');
  const WAITING = /\(y\/n\)|\[y\/N\]|Do you want to|Allow .{1,80}\?|❯ 1\. Yes/i;
  const plain = (s: string) => s.replace(/\x1b\[[0-9;?]*[A-Za-z]|\x1b\][^\x07]*\x07/g, '');
  const focusNow = () => setTimeout(() => terms[sid]?.focus(), 30);

  function select(path: string) {
    const f = folders.find((x) => x.path === path);
    if (!f) return;
    if (!tabs[path]?.length) {
      const id = Object.values(tabs).flat().includes(path) ? path + SEP + Date.now() : path;
      tabs[path] = [id];
      active[path] = id;
    }
    current = path;
    pickAt = 0;
    requestAnimationFrame(() => document.querySelector('.folder.sel')?.scrollIntoView({ block: 'nearest' }));
    if (f.state === 'waiting') f.state = 'idle';
    if (!f.root) invoke('statements', { folders: [path], harness: agent ?? '' }).catch(() => {});
    placePicks();
    focusNow();
  }

  $effect(() => {
    const [id, folder, turn] = [sid, current, sess[sid]?.state];
    if (!id || !folder || turn === 'running') return;
    invoke<Asset[]>('session_assets', { id }).then((list) => { if (sid === id) assets[folder] = list; }, () => {});
  });

  let restored = $state(false);
  const KEEP = 'rume-tabs';
  type Kept = { current: string; tabs: Record<string, string[]>; active: Record<string, string>; titles: Record<string, string>; last: Record<string, string>; chats?: Record<string, string>; combined?: string[] };
  let chats = $state<Record<string, string>>({});
  $effect(() => {
    if (!restored) return;
    const live = (id: string) => !logs[id] && !readers[id];
    const kept: Kept = {
      current,
      tabs: Object.fromEntries(Object.entries(tabs).map(([f, ids]) => [f, ids.filter(live)]).filter(([, ids]) => ids.length)),
      active: { ...active },
      titles: { ...titles },
      last: Object.fromEntries(Object.entries(sess).filter(([id]) => live(id)).map(([id, s]) => [id, s.last])),
      chats: { ...chats },
      combined: combinedOrder.filter(live),
    };
    localStorage.setItem(KEEP, JSON.stringify(kept));
  });

  async function restoreTabs() {
    let k: Kept | null = null;
    try { k = JSON.parse(localStorage.getItem(KEEP) ?? 'null'); } catch { return false; }
    if (!k?.tabs) return false;
    await Promise.all(Object.entries(k.chats ?? {}).map(async ([id, session]) => {
      const [cmd, live] = await invoke<[string, number | null]>('resume_for', { session }).catch(() => ['', null]);
      if (!cmd || live) return;
      startWith[id] = `${cmd}\r`;
      localStorage.removeItem(screenKey(id));
    }));
    const kept = new Set(Object.values(k.tabs).flat().map(screenKey));
    for (const key of Object.keys(localStorage)) if (key.startsWith(screenKey('')) && !kept.has(key)) localStorage.removeItem(key);
    for (const [f, ids] of Object.entries(k.tabs)) {
      if (!folders.some((x) => x.path === f && !x.missing)) continue;
      tabs[f] = ids;
      active[f] = ids.includes(k.active?.[f]) ? k.active[f] : ids[0];
      for (const id of ids) {
        if (k.titles?.[id]) titles[id] = k.titles[id];
        if (k.last?.[id]) sess[id] = { last: k.last[id], at: 0, out: 0, state: 'idle', done: true };
      }
    }
    combinedOrder = k.combined ?? [];
    if (!k.current || !tabs[k.current]) return false;
    select(k.current);
    return true;
  }

  let names = $state<Record<string, string>>({});
  let busy = $state<Record<string, boolean>>({});
  const agentPid: Record<string, number> = {};
  const heard: Record<string, number> = {};
  const tellOf = (id: string) => tabState({ busy: !!busy[id], agent: !!agentPid[id], quiet: now - (heard[id] ?? 0), waiting: sess[id]?.state === 'waiting' });
  async function readNames() {
    const ids = Object.values(tabs).flat().filter((id) => !logs[id] && !readers[id]);
    if (!ids.length) return;
    const got = await invoke<Record<string, { pid: number | null; name: string; session: string | null; busy: boolean }>>('tab_names', { ids, ai: agent ?? '' }).catch(() => ({}));
    for (const [id, r] of Object.entries(got)) {
      if (names[id] !== r.name) names[id] = r.name;
      if (busy[id] !== r.busy) busy[id] = r.busy;
      if (r.pid) agentPid[id] = r.pid;
      else delete agentPid[id];
      if (r.session) chats[id] = r.session;
      else if (!r.pid) delete chats[id];
    }
  }

  function show(id: string) {
    active[folderOf(id)] = id;
    if (sess[id]?.state === 'waiting') sess[id].state = 'idle';
    select(folderOf(id));
    requestAnimationFrame(() => document.querySelector('.tabcell.on')?.scrollIntoView({ block: 'nearest', inline: 'nearest' }));
  }

  function newTab() {
    if (!current) return;
    const id = current + SEP + Date.now();
    if (settings.combined_tabs) combinedOrder = insertAfter(barTabs, sid, id);
    tabs[current] = [...(tabs[current] ?? []), id];
    active[current] = id;
    focusNow();
  }

  async function hideFolder(path = current) {
    const f = folders.find((x) => x.path === path);
    if (!f || f.name === '~') return;
    await invoke('hide_folder', { path });
    for (const id of tabs[path] ?? []) closeTab(id);
    f.pinned = false;
    if (current === path) { current = ''; if (list[0]) select(list[0].path); }
  }

  function moveKey<T>(map: Record<string, T>, from: string, to: string) {
    if (!(from in map)) return;
    map[to] = map[from];
    delete map[from];
  }

  async function followFolders() {
    const watched = folders.filter((f) => !f.root && !f.missing).map((f) => f.path);
    const moves = await invoke<[string, string | null][]>('follow_folders', { paths: watched }).catch(() => []);
    for (const [old, now] of moves) {
      const f = folders.find((x) => x.path === old);
      if (!f) continue;
      if (!now) { f.missing = true; continue; }
      f.path = now;
      f.name = nameOf(now);
      moveKey(tabs, old, now);
      moveKey(active, old, now);
      moveKey(assets, old, now);
      moveKey(extraIcons, old, now);
      if (current === old) current = now;
    }
    for (const f of folders.filter((x) => x.missing && !x.root && !tabs[x.path]?.length)) {
      await invoke('hide_folder', { path: f.path }).catch(() => {});
      folders = folders.filter((x) => x !== f);
      if (current === f.path) { current = ''; if (list[0]) select(list[0].path); }
    }
  }

  // Windows draws native menus in its own light style, so Rume draws its menus itself there
  type CtxItem = { label: string; keys?: string; disabled?: boolean; action: () => void } | 'sep';
  let ctx = $state<{ x: number; y: number; items: CtxItem[] } | null>(null);
  let ctxEl = $state<HTMLDivElement>();
  function openCtx(e: MouseEvent, items: CtxItem[]) {
    ctx = { x: e.clientX, y: e.clientY, items };
    requestAnimationFrame(() => {
      if (!ctx || !ctxEl) return;
      const r = ctxEl.getBoundingClientRect();
      ctx.x = Math.max(4, Math.min(ctx.x, innerWidth - r.width - 4));
      ctx.y = Math.max(4, Math.min(ctx.y, innerHeight - r.height - 4));
      ctxEl.querySelector<HTMLButtonElement>('button:not(:disabled)')?.focus();
    });
  }
  function ctxKey(e: KeyboardEvent) {
    if (e.key === 'Escape') { e.preventDefault(); ctx = null; return; }
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const all = [...(ctxEl?.querySelectorAll<HTMLButtonElement>('button:not(:disabled)') ?? [])];
    const i = all.indexOf(document.activeElement as HTMLButtonElement);
    all[(i + (e.key === 'ArrowDown' ? 1 : -1) + all.length) % all.length]?.focus();
  }

  async function folderMenu(e: MouseEvent, f: Folder) {
    e.preventDefault();
    if (os.pc) {
      return openCtx(e, [
        { label: 'open', action: () => select(f.path) },
        { label: 'new tab here', action: () => { select(f.path); if (tabs[f.path]?.length) newTab(); } },
        'sep',
        { label: `show in ${os.files.toLowerCase()}`, keys: os.keys.reveal, action: () => revealItemInDir(f.path) },
        { label: 'copy path', action: () => navigator.clipboard.writeText(f.path) },
        'sep',
        { label: 'remove from sidebar', keys: os.keys.hide_folder, disabled: f.name === '~', action: () => hideFolder(f.path) },
      ]);
    }
    const { Menu, PredefinedMenuItem } = await import('@tauri-apps/api/menu');
    const menu = await Menu.new({
      items: [
        { id: 'open', text: 'Open', action: () => select(f.path) },
        { id: 'tab', text: 'New Tab Here', action: () => { select(f.path); if (tabs[f.path]?.length) newTab(); } },
        await PredefinedMenuItem.new({ item: 'Separator' }),
        { id: 'reveal', text: `Show in ${os.files}`, accelerator: os.keys.reveal, action: () => revealItemInDir(f.path) },
        { id: 'copy', text: 'Copy Path', action: () => copyText(f.path) },
        await PredefinedMenuItem.new({ item: 'Separator' }),
        { id: 'hide', text: 'Remove from Sidebar', accelerator: os.keys.hide_folder, enabled: f.name !== '~', action: () => hideFolder(f.path) },
      ],
    });
    menu.popup();
  }

  let closeWarn = $state<{ id: string; text: string; last: string } | null>(null);
  let closeTimer: ReturnType<typeof setTimeout>;
  async function busyIn(id: string) {
    if (logs[id] || readers[id]) return null;
    const b = await invoke<{ what: string; agent: boolean; title: string | null; secs: number; asked: string | null } | null>('tab_busy', { id }).catch(() => null);
    const screen = terms[id]?.text(12) ?? '';
    if (!b || !working({ agent: b.agent, quiet: Date.now() - (sess[id]?.out ?? 0), waiting: WAITING.test(plain(screen)) })) return null;
    const n = barTabs.indexOf(id);
    const last = b.asked ?? screen.split('\n').filter((l) => l.trim()).pop()?.trim() ?? '';
    return { name: b.title ? `${b.what} "${b.title}"` : b.what, tab: n < 0 ? '' : ` in tab ${n + 1}`, secs: b.secs, last: b.asked ? `last asked: ${last}` : last };
  }

  async function closeTab(id = sid) {
    if (!id) return;
    if (closeWarn?.id !== id) {
      const b = await busyIn(id);
      if (b) {
        closeWarn = { id, text: `${b.name} is running${b.tab}, started ${agoAt(Date.now() - b.secs * 1000, Date.now())}`, last: b.last };
        clearTimeout(closeTimer);
        closeTimer = setTimeout(() => (closeWarn = null), 8000);
        return;
      }
    }
    closeWarn = null;
    invoke('pty_close', { id });
    drop(id);
  }

  function drop(id: string) {
    const f = folderOf(id);
    const rest = (tabs[f] ?? []).filter((x) => x !== id);
    delete picks[id];
    delete sess[id];
    delete logs[id];
    delete readers[id];
    delete names[id];
    delete agentPid[id];
    localStorage.removeItem(screenKey(id));
    if (!tabs[f]) return;
    if (rest.length) {
      tabs[f] = rest;
      if (active[f] === id) active[f] = rest[rest.length - 1];
    } else {
      delete tabs[f];
      delete active[f];
      const fo = folders.find((x) => x.path === f);
      if (fo) fo.state = 'idle';
      if (current === f) {
        const next = order.find((x) => folderOf(x) !== f);
        if (next) return show(next);
      }
    }
    focusNow();
  }

  function oncwd(id: string, cwd: string) {
    const from = folderOf(id);
    const to = projectAt(cwd, folders.filter((f) => !f.root && !f.missing && !f.transient).map((f) => f.path));
    if (!to || to === from) return;
    const looking = id === sid;
    const rest = (tabs[from] ?? []).filter((x) => x !== id);
    if (rest.length) {
      tabs[from] = rest;
      if (active[from] === id) active[from] = rest[rest.length - 1];
    } else {
      delete tabs[from];
      delete active[from];
    }
    tabs[to] = [...(tabs[to] ?? []), id];
    invoke('move_tab', { id, folder: to }).catch(() => {});
    if (!looking) return void (active[to] ??= id);
    active[to] = id;
    select(to);
  }

  function cycle(d: number) {
    if (!order.length) return;
    const i = order.indexOf(sid);
    show(order[(i + d + order.length) % order.length]);
  }

  function register(id: string, api: TermApi | null) {
    if (api) terms[id] = api;
    else delete terms[id];
  }

  function placePicks() {
    setTimeout(() => {
      const c = terms[sid]?.cursorRow();
      if (!c) return (pickTop = null);
      rowH = c.height;
      pickTop = picksTop({ atPrompt: !!terms[sid]?.atPrompt(), top: c.top, height: c.height, count: curPicks.length, screenH });
    });
  }

  async function openFolder(path: string) {
    const f = folders.find((x) => x.path === path);
    if (!f?.pinned && !f?.root) {
      const [icon, category] = await invoke<[string | null, string]>('add_folder', { path });
      if (f) f.pinned = true;
      else folders.push({ path, name: nameOf(path), last: '', at: Date.now(), icon, category, harness: os.shell, root: false, said: null, pinned: true });
    }
    select(path);
  }

  let followed = $state<[string, string][]>([]);
  let seedQuery = $state('');
  let planAt = $state<Later | null>(null);
  async function openSearch(scope?: string, query = '', plan: Later | null = null) {
    scopeAt = scope;
    seedQuery = query;
    planAt = plan;
    searching = true;
    const found = await invoke<{ path: string; name: string; at: number; icon: string | null }[]>('projects', {
      roots: roots.map((r) => r.path),
      known: folders.filter((f) => !f.root && !f.transient).map((f) => f.path),
    }).catch(() => []);
    for (const p of found) extraIcons[p.path] ??= p.icon;
    projects = found.map((p) => ({ kind: 'project', title: p.name, sub: tilde(p.path.slice(0, -p.name.length - 1)), folder: p.path }));
    if (os.home) projects.push({ kind: 'project', title: '~', sub: 'home', folder: os.home });
  }

  async function addFolder() {
    const path = await pick({ directory: true, defaultPath: roots.find((r) => r.name !== '~')?.path });
    if (typeof path === 'string') openFolder(slash(path));
  }

  function pasteInto(folder: string, text: string | string[]) {
    const fresh = !tabs[folder];
    select(folder);
    const id = active[folder];
    picks[id] = [];
    setTimeout(() => { [text].flat().forEach((t) => terms[id]?.paste(t)); terms[id]?.focus(); }, fresh ? 800 : 30);
  }

  async function dropFromOutside(dt: DataTransfer, folder: string) {
    const files = [...dt.files];
    // WebView2 keeps a dropped file's real path from the page; handing it the files lets Rume read them
    const webview = (window as { chrome?: { webview?: { postMessageWithAdditionalObjects?: (m: string, o: File[]) => void } } }).chrome?.webview;
    if (files.length) webview?.postMessageWithAdditionalObjects?.('rume-drop', files);
    const uris = dt.getData('text/uri-list');
    const text = dt.getData('text/plain');
    let paths = files.length || dt.types.includes('Files') ? await invoke<string[]>('dropped_paths').catch(() => []) : [];
    if (!paths.length) {
      const images = files.filter((f) => f.type.startsWith('image/'));
      paths = await Promise.all(images.map(async (f) => invoke<string>('save_image', { bytes: [...new Uint8Array(await f.arrayBuffer())], ext: f.type.split('/')[1] ?? 'png' })));
    }
    const typed = droppedText(paths, uris, text);
    if (typed) pasteInto(folder, typed);
  }

  function dropOnFolder(e: DragEvent, f: Folder) {
    e.preventDefault();
    const text = e.dataTransfer?.getData(ENTRY);
    if (text) return pasteInto(f.path, JSON.parse(text));
    if (dragFrom && dragFrom !== f.path) openLink(dragFrom, f.path);
  }

  function saveLog() {
    invoke('save_log', { log: $state.snapshot(log) }).catch(() => {});
  }
  function keep(text: string, images: string[] = []) {
    if (!text.trim() && !images.length) return;
    log.unshift({ text: text.trim(), folder: current, at: Date.now(), ...(images.length ? { images } : {}) });
    saveLog();
  }
  function keepSelection() {
    const s = terms[sid]?.selection();
    if (s) keep(s);
    else composer?.focus();
  }
  function chipNode(path: string) {
    const chip = document.createElement('span');
    chip.className = 'chip';
    chip.contentEditable = 'false';
    chip.dataset.path = path;
    const img = document.createElement('img');
    img.src = src(path);
    img.alt = '';
    const x = document.createElement('button');
    x.className = 'x';
    x.textContent = '×';
    x.setAttribute('aria-label', 'Remove image');
    chip.append(document.createElement('span'), img, x);
    return chip;
  }
  function renumber() {
    composer?.querySelectorAll<HTMLElement>('.chip').forEach((c, i) => (c.firstElementChild!.textContent = `image ${i + 1}`));
    blank = !composer?.querySelector('.chip') && !composer?.textContent?.trim();
  }
  function insertAtCaret(nodes: Node[]) {
    if (!composer) return;
    const sel = getSelection();
    let r = sel?.rangeCount ? sel.getRangeAt(0) : null;
    if (!r || !composer.contains(r.startContainer)) {
      r = document.createRange();
      r.selectNodeContents(composer);
      r.collapse(false);
    }
    r.deleteContents();
    for (const n of nodes) {
      r.insertNode(n);
      r.setStartAfter(n);
      r.collapse(true);
    }
    sel?.removeAllRanges();
    sel?.addRange(r);
  }
  function readComposer() {
    const images: string[] = [];
    let text = '';
    const walk = (n: Node) => {
      for (const c of n.childNodes) {
        if (c.nodeType === Node.TEXT_NODE) text += c.textContent;
        else if (c instanceof HTMLElement && c.classList.contains('chip')) { images.push(c.dataset.path!); text += `[image ${images.length}]`; }
        else if (c instanceof HTMLElement && c.tagName === 'BR') text += '\n';
        else if (c instanceof HTMLElement) { if (c.tagName === 'DIV' && text && !text.endsWith('\n')) text += '\n'; walk(c); }
      }
    };
    if (composer) walk(composer);
    return { text: text.replaceAll(' ', ' '), images };
  }
  function composerKey(e: KeyboardEvent) {
    if (e.key !== 'Enter' || e.isComposing) return;
    e.preventDefault();
    if (e.shiftKey) return void document.execCommand('insertLineBreak');
    const { text, images } = readComposer();
    keep(text, images);
    if (composer) composer.innerHTML = '';
    renumber();
  }
  async function composerPaste(e: ClipboardEvent) {
    e.preventDefault();
    const files = [...(e.clipboardData?.files ?? [])].filter((f) => f.type.startsWith('image/'));
    if (!files.length) return void document.execCommand('insertText', false, e.clipboardData?.getData('text/plain') ?? '');
    for (const file of files) {
      const bytes = [...new Uint8Array(await file.arrayBuffer())];
      const path = await invoke<string>('save_image', { bytes, ext: file.type.split('/')[1] ?? 'png' });
      insertAtCaret([chipNode(path), document.createTextNode(' ')]);
    }
    renumber();
  }
  function composerClick(e: MouseEvent) {
    const t = e.target as HTMLElement;
    const chip = t.closest<HTMLElement>('.chip');
    if (t.closest('.x') && chip) { chip.remove(); renumber(); composer?.focus(); }
    else if (chip) preview = chip.dataset.path ?? null;
  }
  const imagesOf = (e: Entry) => e.images ?? (e.image ? [e.image] : []);
  const MARK = /\[image (\d+)\]/;
  function segments(e: Entry) {
    const imgs = imagesOf(e);
    const out: { text?: string; image?: string; n?: number }[] = [];
    if (!MARK.test(e.text)) imgs.forEach((image, i) => out.push({ image, n: i + 1 }));
    e.text.split(MARK).forEach((s, i) => {
      if (i % 2 === 0) { if (s) out.push({ text: s }); }
      else if (imgs[+s - 1]) out.push({ image: imgs[+s - 1], n: +s });
    });
    return out;
  }
  const dragText = (e: Entry) =>
    segments(e).map((s) => s.text ?? ` ${s.image!.replaceAll(' ', '\\ ')} `).join('').replace(/\s+/g, ' ').trim();
  const dragPieces = (e: Entry) =>
    segments(e).map((s) => s.text?.replace(/\s+/g, ' ') ?? s.image!.replaceAll(' ', '\\ ')).filter((s) => s.trim());
  function forget(e: Entry) {
    log.splice(log.indexOf(e), 1);
    saveLog();
  }

  const startWith: Record<string, string> = {};
  function onopen(id: string, found: Pick[]) {
    if (startWith[id]) {
      invoke('pty_write', { id, data: startWith[id] });
      delete startWith[id];
      return;
    }
    picks[id] = settings.suggest_on_open ? found : [];
    pickAt = 0;
    setTimeout(placePicks, 350);
  }
  function onprompt(id: string) {
    const s = sess[id];
    if (s) { s.done = true; s.state = 'idle'; }
    delete chats[id];
    readNames();
    const f = folders.find((x) => x.path === folderOf(id));
    if (f && !(tabs[f.path] ?? []).some((t) => sess[t] && !sess[t].done)) {
      f.harness = os.shell;
      if (f.state === 'running') f.state = 'idle';
    }
    if (id === sid && picks[id]?.length) placePicks();
  }
  function onsize(id: string, cols: number, rows: number) {
    sizes[id] = [cols, rows];
    if (id === sid && picks[id]?.length) requestAnimationFrame(placePicks);
  }
  function putPick(id: string, cmd: string) {
    picks[id] = [];
    invoke('pty_write', { id, data: cmd });
    terms[id]?.focus();
  }
  let eatEnter = false;
  function intercept(id: string, e: KeyboardEvent) {
    if (handoffKey(e)) return true;
    if (e.metaKey && !e.altKey && !e.ctrlKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
      e.preventDefault();
      if (e.type === 'keydown') stepFolder(e.key === 'ArrowUp' ? -1 : 1);
      return true;
    }
    if (eatEnter && e.key === 'Enter') {
      if (e.type === 'keyup') eatEnter = false;
      return true;
    }
    const p = picks[id];
    if (!terms[id]?.atShell()) {
      if (p?.length) picks[id] = [];
      return false;
    }
    const open = (e.ctrlKey && e.code === 'Space') || (!p?.length && e.key === 'ArrowDown' && !e.altKey && !e.metaKey && terms[id]?.atPrompt());
    if (open) {
      if (e.type === 'keydown') suggestNow(id);
      return true;
    }
    const OWN = ['ArrowUp', 'ArrowDown', 'Enter', 'Escape'];
    if (!p?.length || ['Shift', 'Meta', 'Control', 'Alt', 'CapsLock'].includes(e.key) || e.metaKey) return false;
    if (e.type !== 'keydown') return OWN.includes(e.key);
    if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      pickAt = (pickAt + (e.key === 'ArrowUp' ? p.length - 1 : 1)) % p.length;
      return true;
    }
    if (e.key === 'Enter') {
      putPick(id, (p[pickAt] ?? p[0]).cmd);
      eatEnter = true;
      return true;
    }
    if (e.key === 'Escape') { picks[id] = []; return true; }
    picks[id] = [];
    return false;
  }

  let ease = 1;
  let glideFrame = 0;
  function glide(from: number) {
    cancelAnimationFrame(glideFrame);
    const t0 = performance.now();
    const frame = (t: number) => {
      const k = Math.min(1, (t - t0) / 180);
      ease = from + (1 - from) * (1 - (1 - k) ** 3);
      paint();
      if (k < 1) glideFrame = requestAnimationFrame(frame);
    };
    glideFrame = requestAnimationFrame(frame);
  }
  function themeText() {
    const root = document.documentElement;
    const own = root.style.getPropertyValue('--term-font-size');
    root.style.removeProperty('--term-font-size');
    const size = parseFloat(getComputedStyle(root).getPropertyValue('--term-font-size')) || 13;
    if (own) root.style.setProperty('--term-font-size', own);
    return size;
  }
  function paint() {
    const root = document.documentElement.style;
    const ui = (settings.panel_size || 100) / 100;
    // Linux windows are solid (no blur to see through), so see_through has nothing to show there
    root.setProperty('--alpha', String(os.pc && !os.win ? 1 : 1 - settings.see_through / 100));
    root.setProperty('--term-font-size', `${+((settings.font_size || themeText()) * ease).toFixed(2)}px`);
    root.setProperty('--panel-zoom', String(ui * ease));
    if (settings.font) root.setProperty('--term-font', `"${settings.font}", var(--mono)`);
    else root.removeProperty('--term-font');
    window.dispatchEvent(new Event('rume-theme'));
  }
  function setSettings(s: Settings) {
    const before = settings.panel_size;
    settings = {
      ...s,
      see_through: Math.min(60, Math.max(0, Math.round(+s.see_through || 0))),
      font_size: s.font_size ? textSize(+s.font_size) : 0,
      panel_size: s.panel_size && +s.panel_size !== 100 ? Math.min(200, Math.max(50, Math.round(+s.panel_size))) : 0,
    };
    if (settings.panel_size !== before) {
      const z = (settings.panel_size || 100) / 100;
      getCurrentWindow().setMinSize(new LogicalSize(Math.min(900 * z, window.screen.availWidth), Math.min(560 * z, window.screen.availHeight))).catch(() => {});
    }
    paint();
    invoke('set_settings', { settings: $state.snapshot(settings) });
  }
  async function tune(request: string) {
    const patch = await invoke<Record<string, unknown>>('tune', {
      request,
      current: { ...$state.snapshot(settings), theme: themes.current, folders: showNav, log: showAside },
      themes: themes.list,
      harness: agent ?? '',
    });
    const { theme, folders: nav, log: aside, bg, ...rest } = patch;
    if (typeof bg === 'string') await setBg(bg);
    if (!bg && typeof theme === 'string' && themes.list.includes(theme)) await applyTheme(theme);
    if (typeof nav === 'boolean' && nav !== showNav) toggle('nav', false);
    if (typeof aside === 'boolean' && aside !== showAside) toggle('aside', false);
    const known = Object.fromEntries(Object.entries(rest).filter(([k]) => k in settings));
    setSettings({ ...settings, ...known } as Settings);
    const onOff = (v: unknown, what: string) => `${what} ${v ? 'on' : 'off'}`;
    const said: Record<string, (v: unknown) => string> = {
      theme: (v) => `theme is ${v}`,
      font_size: (v) => (v ? `text is ${v}px` : 'text size is back to the theme default'),
      see_through: (v) => (v ? `${v}% see-through` : 'solid again'),
      panel_size: (v) => (v ? `interface at ${v}%` : 'interface back to normal size'),
      folders: (v) => `sidebar ${v ? 'shown' : 'hidden'}`,
      log: (v) => `log ${v ? 'shown' : 'hidden'}`,
      suggest_on_open: (v) => onOff(v, 'suggestions'),
      prompt_row: (v) => onOff(v, 'project row'),
      combined_tabs: (v) => (v ? 'every session in one tab bar' : 'each project has its own tabs'),      ai: (v) => onOff(v, 'AI'),
      bg: (v) => (v ? `background is ${v}` : "theme's own background"),
      font: (v) => (v ? `font is ${v}` : "theme's own font"),
    };
    const changed = Object.entries(patch).map(([k, v]) => said[k]?.(v) ?? k.replaceAll('_', ' '));
    return changed.length ? changed.join(', ') : 'nothing to change';
  }
  let screen = '';
  function setSizes(next: Sizes) {
    ease = (settings.panel_size || 100) / (next.panel_size || 100);
    setSettings({ ...settings, ...next, screen_sizes: settings.fit_screen && screen ? { ...settings.screen_sizes, [screen]: next } : settings.screen_sizes });
    glide(ease);
  }
  function zoom(step: number) {
    setSizes(stepSizes(settings, step, themeText()));
  }
  async function followScreen() {
    const m = await currentMonitor().catch(() => null);
    if (!m) return;
    const here = `${m.name ?? 'screen'} ${Math.round(m.size.width / m.scaleFactor)}x${Math.round(m.size.height / m.scaleFactor)}`;
    if (here === screen) return;
    screen = here;
    if (settings.fit_screen) setSizes(sizesOn(settings.screen_sizes, here, settings));
  }

  async function applyTheme(name: string) {
    themeStyle.textContent = await invoke<string>('theme_css', { name });
    themes.current = name;
    invoke('set_theme', { name });
    window.dispatchEvent(new Event('rume-theme'));
    if (name !== 'tint' && settings.bg) setSettings({ ...settings, bg: '' });
  }
  async function setBg(bg: string) {
    if (bg) {
      await invoke('tint', { bg });
      await refreshThemes();
      await applyTheme('tint');
    } else if (themes.current === 'tint') await applyTheme('system');
    setSettings({ ...settings, bg });
  }
  async function refreshThemes() {
    themes = await invoke('themes');
  }
  async function copyTheme(from: string) {
    for (let i = 1; i < 50; i++) {
      try {
        const name = await invoke<string>('copy_theme', { from, name: i === 1 ? 'mine' : `mine-${i}` });
        await refreshThemes();
        await applyTheme(name);
        return name;
      } catch {}
    }
  }
  async function editTheme() {
    themeOpen = false;
    if (BUILT_IN.includes(themes.current)) await copyTheme(themes.current);
    if (!folders.some((f) => f.path === themes.dir))
      folders.push({ path: themes.dir, name: 'themes', last: '', at: Date.now(), icon: null, category: 'notes', harness: os.shell, root: false, said: null, transient: true });
    select(themes.dir);
    setTimeout(() => invoke('pty_write', { id: active[themes.dir] ?? themes.dir, data: `${harness}\r` }), 800);
  }
  async function installTheme() {
    themeOpen = false;
    const file = await pick({});
    if (typeof file !== 'string') return;
    const name = await invoke<string>('install_theme', { path: file });
    await refreshThemes();
    applyTheme(name);
  }

  function handOver() {
    const pick = choices?.find((c) => c.key === chosen);
    if (!link || !pick) return;
    const { from, to } = link;
    link = null;
    select(to);
    const data = pick.key === 'path'
      ? `${quoted(from)} `
      : `read the "${pick.name.replaceAll('"', "'")}" session from ${nameOf(from)}: ${pick.file} `;
    setTimeout(() => invoke('pty_write', { id: active[to] ?? to, data }), 200);
  }

  let thinking = $state<Thinking[]>([]);
  async function runCommand(request: string): Promise<Did> {
    const folder = current ?? '';
    const key = `${folder} :: ${request.toLowerCase().replace(/[^\p{L}\p{N}#@./:~-]+/gu, ' ').trim()}`;
    const same = thinking.find((t) => t.key === key);
    if (same) return { say: `already working on "${same.request}" here, not started twice` };
    thinking.push({ key, request, folder, at: Date.now() });
    try { return await workOut(request); } finally { thinking = thinking.filter((t) => t.key !== key); }
  }

  async function workOut(request: string): Promise<Did> {
    const root = roots.find((r) => r.name !== '~')?.path ?? roots[0]?.path ?? '';
    const path = await invoke<string | null>('clone_repo', { text: request, root }).catch((e) => { throw new Error(`git clone failed: ${e}`); });
    if (path) {
      searching = false;
      await openFolder(path);
      return { done: `opened ${nameOf(path)}` };
    }
    const here = { request, folder: current ?? '', projects: projects.map((p) => p.folder), seen: onScreen() };
    const u = await invoke<Understood>('understand', here);
    const wordsNeeded = u.act?.kind === 'run' && u.act.value.cmd.includes('git commit');
    const answered = u.act?.kind === 'ask' && u.id.startsWith('git.');
    if (agent && !answered && (!u.act || u.act.kind === 'ask' || wordsNeeded)) return byAgent(request);
    return u.act ? doAct(u.act) : { unsure: u.unsure };
  }

  type Act = { kind: 'run'; value: { cmd: string; risky: boolean } } | { kind: 'open'; value: string } | { kind: 'move'; value: string } | { kind: 'ask'; value: string } | { kind: 'copy' } | { kind: 'clip'; value: string };
  type Understood = { id: string; act: Act | null; unsure: { id: string; say: string }[] };

  async function doAct(act: Act) {
    if (act.kind === 'open') {
      searching = false;
      await openFolder(act.value);
      return { done: `opened ${nameOf(act.value)}` };
    }
    if (act.kind === 'move') {
      const from = sid;
      const chat = await invoke<[string, string]>('carry_chat', { id: from, to: act.value }).catch((e) => ({ error: String(e) }));
      if (!Array.isArray(chat)) return { say: chat.error };
      searching = false;
      invoke('pty_write', { id: from, data: '/exit\r' });
      await resumeIn(act.value, chat[1]);
      return { done: `moved this chat to ${nameOf(act.value)}` };
    }
    if (act.kind === 'clip') {
      const failed = await copyText(act.value).then(() => '', (e) => String(e));
      return failed ? { say: failed } : { done: `copied ${act.value}` };
    }
    if (act.kind === 'copy') {
      const lines = await invoke<number>('copy_last_block', { id: sid }).catch((e) => ({ error: String(e) }));
      if (typeof lines !== 'number') return { say: lines.error };
      return { done: `copied ${lines} line${lines === 1 ? '' : 's'}` };
    }
    return act.kind === 'ask' ? { say: act.value } : act.value;
  }

  function resumeSession(folder: string, _session: string, cmd: string, live: number | null, anyway: boolean) {
    const open = live ? Object.keys(agentPid).find((t) => agentPid[t] === live) : undefined;
    if (live && !open && !anyway) return false;
    searching = false;
    if (open) show(open);
    else resumeIn(folder, cmd);
    return true;
  }

  async function resumeIn(folder: string, cmd: string) {
    await openFolder(folder);
    const to = folder + SEP + Date.now();
    startWith[to] = `${cmd}\r`;
    tabs[folder] = [...(tabs[folder] ?? []), to];
    active[folder] = to;
    return to;
  }

  async function teachCommand(request: string, id: string) {
    return doAct(await invoke<Act>('teach', { request, id, folder: current ?? '', projects: projects.map((p) => p.folder), seen: onScreen() }));
  }

  const onScreen = () => seenLinks(terms[sid]?.text(400) ?? '');

  async function byAgent(request: string) {
    const seen = onScreen();
    const [cmd, risky] = await invoke<[string, boolean]>('command_for', { request, folder: current ?? '', projects: projects.map((p) => p.folder), seen, harness });
    const find = cmd.match(/^FIND\s+(.+)$/)?.[1].trim();
    if (find) return { find };
    const open = cmd.match(/^OPEN\s+(\/.+)$/)?.[1].trim();
    if (open && !(searching && (await getCurrentWindow().isFocused()))) {
      tell({ kind: 'open', request, path: open });
      return { done: `ready to open ${nameOf(open)}, Rume asks first` };
    }
    if (open) {
      searching = false;
      await openFolder(open);
      return { done: `opened ${nameOf(open)}` };
    }
    return { cmd, risky };
  }

  async function pickResult(it: Item) {
    searching = false;
    if (it.kind === 'task' && it.folder) return pasteInto(it.folder, it.title);
    if (it.kind === 'file' && it.path && (await invoke<boolean>('is_folder', { path: it.path }).catch(() => false))) return openFolder(it.path);
    if (it.kind === 'project' || folders.some((f) => f.path === it.folder)) openFolder(it.folder);
    if (it.kind === 'file') {
      const a = (assets[it.folder] ?? []).find((x) => x.path === it.path);
      if (a) { selPath = a.path; tab = 'files'; }
      else if (it.path) openFile(it.path, it.folder);
    }
  }

  let stepped = 0;
  function stepFolder(d: number) {
    if (settingsOpen || searching || !list.length || Date.now() - stepped < 150) return;
    stepped = Date.now();
    if (!navHover) hold(1500);
    const i = list.findIndex((f) => f.path === current);
    const next = i < 0 ? (d > 0 ? 0 : list.length - 1) : Math.min(Math.max(i + d, 0), list.length - 1);
    select(list[next].path);
  }

  let quitWarn = $state<string | null>(null);
  let quitTimer: ReturnType<typeof setTimeout>;
  const bye = () => {
    dispatchEvent(new Event('pagehide'));
    return invoke('quit_now', { page: snapshot(localStorage) });
  };
  async function quit() {
    if (quitWarn) return bye();
    const runs = await invoke<{ cmd: string; folder: string }[]>('running_commands').catch(() => []);
    const busy = [
      ...(await Promise.all(Object.keys(terms).map(busyIn))).filter((b) => b !== null).map((b) => `${b.name}${b.tab}`),
      ...runs.map((r) => `${r.cmd} in ${nameOf(r.folder)}`),
      ...thinking.map((t) => `"${t.request}" in ${nameOf(t.folder)}`),
    ];
    if (!busy.length) return bye();
    quitWarn = busy.length > 1 ? `${busy[0]} and ${busy.length - 1} more are still running` : `${busy[0]} is still running`;
    clearTimeout(quitTimer);
    quitTimer = setTimeout(() => (quitWarn = null), 3000);
  }

  const MENU: Record<string, () => unknown> = {
    quit,
    prev_folder: () => stepFolder(-1),
    next_folder: () => stepFolder(1),
    new_tab: newTab,
    close_tab: () => closeTab(),
    browse: () => openSearch('project'),
    open_folder: addFolder,
    interrupt: () => invoke('pty_write', { id: sid, data: '\x03' }),
    select_all: () => (document.activeElement?.closest('.term') ? terms[sid]?.selectAll() : selectAllIn(document.activeElement) || document.execCommand('selectAll')),
    find: () => (finding = true),
    find_sel: () => { const s = terms[sid]?.selection(); if (s) { findQ = s; finding = true; } },
    keep: keepSelection,
    clear: () => terms[sid]?.clear(),
    search: () => (searching ? (searching = false) : openSearch()),
    suggest: () => suggestNow(),
    toggle_nav: () => toggle('nav'),
    toggle_aside: () => toggle('aside'),
    bigger: () => zoom(1),
    smaller: () => zoom(-1),
    actual: () => zoom(0),
    top: () => terms[sid]?.scroll('top'),
    bottom: () => terms[sid]?.scroll('bottom'),
    page_up: () => terms[sid]?.scroll('up'),
    page_down: () => terms[sid]?.scroll('down'),
    next_tab: () => cycle(1),
    prev_tab: () => cycle(-1),
    themes: () => (themeOpen = !themeOpen),
    settings: () => (settingsOpen = !settingsOpen),
    reveal: () => current && revealItemInDir(current),
    hide_folder: () => hideFolder(),
    copy: () => copyText(terms[sid]?.selection() ?? ''),
    paste: async () => terms[sid]?.paste(await pasteText()),
  };

  function menuAction(id: string) {
    const t = id.match(/^tab_(\d)$/);
    if (t && (settingsOpen || searching)) window.dispatchEvent(new CustomEvent('rume-digit', { detail: +t[1] }));
    else if (t) { const tab = barTabs[+t[1] - 1]; if (tab) show(tab); }
    else MENU[id]?.();
  }

  function keys(e: KeyboardEvent) {
    if (link && !e.defaultPrevented && handoffKey(e)) return;
    const field = inField(e.target);
    if (e.metaKey && !e.altKey && !e.ctrlKey && !field && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
      e.preventDefault();
      stepFolder(e.key === 'ArrowUp' ? -1 : 1);
    }
    else if (e.ctrlKey && e.key === 'Tab') { e.preventDefault(); cycle(e.shiftKey ? -1 : 1); }
    else if (e.key === 'Escape') { preview = null; searching = false; finding = false; link = null; themeOpen = false; settingsOpen = false; }
  }

  function besideCursor(node: HTMLElement, at: { x: number; y: number }) {
    const place = ({ x, y }: { x: number; y: number }) => {
      const [w, h] = [node.offsetWidth, node.offsetHeight];
      const left = x - w - 10 >= 4 ? x - w - 10 : Math.min(x + 26, innerWidth - w - 4);
      const top = y + 14 + h <= innerHeight - 4 ? y + 14 : y - h - 10;
      node.style.left = `${left}px`;
      node.style.top = `${Math.max(4, top)}px`;
    };
    place(at);
    return { update: place };
  }

  function autofocus(node: HTMLInputElement) {
    node.focus();
  }

  onMount(() => {
    const follow = setInterval(followFolders, 3000);
    window.addEventListener('focus', followFolders);
    return () => {
      clearInterval(follow);
      window.removeEventListener('focus', followFolders);
    };
  });

  onMount(() => {
    themeStyle = document.createElement('style');
    document.head.appendChild(themeStyle);
    localStorage.removeItem('rume-font');
    let tipTimer: ReturnType<typeof setTimeout>;
    let mouse = { x: 0, y: 0 };
    const track = (e: MouseEvent) => {
      mouse = { x: e.clientX, y: e.clientY };
      if (tip) tip = { ...tip, ...mouse };
    };
    const over = (e: MouseEvent) => {
      const el = (e.target as HTMLElement).closest<HTMLElement>('[title], [data-tip]');
      clearTimeout(tipTimer);
      tip = null;
      if (!el) return;
      if (el.title) { el.dataset.tip = el.title; el.removeAttribute('title'); }
      tipTimer = setTimeout(() => {
        tip = { text: el.dataset.tip ?? '', ...mouse };
      }, 450);
    };
    const hide = () => { clearTimeout(tipTimer); tip = null; };
    addEventListener('mousemove', track);
    addEventListener('mouseover', over);
    addEventListener('mousedown', hide);
    addEventListener('blur', hide);
    document.documentElement.addEventListener('mouseleave', hide);
    const noWebMenu = (e: MouseEvent) => {
      const t = e.target as HTMLElement;
      if (!inField(t)) e.preventDefault();
      const act = t.closest?.('.xterm') && rightClick(os.pc, !!terms[sid]?.selection());
      if (!act) return;
      menuAction(act);
      if (act === 'copy') terms[sid]?.unselect();
    };
    addEventListener('contextmenu', noWebMenu);
    const shortcut = (e: KeyboardEvent) => {
      const id = keyFor(e);
      const field = inField(e.target);
      if (!id || ((id === 'copy' || id === 'paste') && field) || (id === 'copy' && !terms[sid]?.selection())) return;
      e.preventDefault();
      e.stopPropagation();
      if (!e.repeat) menuAction(id);
    };
    addEventListener('keydown', shortcut, true);
    const offs: (() => void)[] = [];
    (async () => {
      indexing = [];
      const spinner = setInterval(() => (spin = (spin + 1) % SPIN.length), 80);
      await refreshThemes();
      await applyTheme(themes.current);
      const data = await invoke<{ folders: Folder[]; log: Entry[]; harness: string; indexed: boolean; settings: Settings; moved: [string, string][] }>('load');
      settings = data.settings;
      paint();
      followScreen();
      offs.push(await getCurrentWindow().onMoved(followScreen), await getCurrentWindow().onScaleChanged(followScreen));
      if (os.controls) {
        const w = getCurrentWindow();
        const sync = async () => { maximized = await w.isMaximized().catch(() => false); };
        await sync();
        offs.push(await w.onResized(sync));
      }
      folders = data.folders;
      followed = data.moved;
      log = data.log;
      harness = data.harness;
      if (os.pc) {
        document.documentElement.classList.add('win');
        if (!os.win) document.documentElement.classList.add('linux');
        // the webview's own right-click menu (back, refresh, print) is a browser's, not Rume's; text fields keep theirs
        const noMenu = (e: MouseEvent) => {
          const t = e.target as HTMLElement;
          if (!t.closest('input, textarea') || t.closest('.xterm')) e.preventDefault();
        };
        window.addEventListener('contextmenu', noMenu);
        offs.push(() => window.removeEventListener('contextmenu', noMenu));
      }
      // before any terminal opens, so none of a shell's first output is missed
      offs.push(await listen<[string, string, number]>('pty', ({ payload: [id, data, bytes] }) => {
        heard[id] = Date.now();
        const parsed = () => invoke('pty_parsed', { id, bytes }).catch(() => {});
        if (!terms[id]) parsed();
        terms[id]?.write(data, () => {
          parsed();
          if (!picks[id]?.length) return;
          if (terms[id]?.atShell() && !terms[id]?.atPrompt()) picks[id] = [];
          else if (id === sid) placePicks();
        });
        const f = folders.find((x) => x.path === folderOf(id));
        if (!f) return;
        f.out = Date.now();
        const cmds = commands[f.path];
        const s = sess[id];
        if (WAITING.test(plain(data))) {
          f.state = f.path === current ? 'idle' : 'waiting';
          if (s) s.state = id === sid ? 'idle' : 'waiting';
        } else {
          if (f.state !== 'waiting' && cmds?.[0] && Date.now() - cmds[0].at < 60000 && s && !s.done) f.state = 'running';
          if (s && !s.done && s.state !== 'waiting' && Date.now() - s.at < 60000) s.state = 'running';
        }
        if (s) s.out = Date.now();
      }));
      invoke<string | null>('ready_harness').then((h) => (found = h)).catch(() => (found = null));
      offs.push(await listen<[string, string]>('said', ({ payload: [path, text] }) => {
        const f = folders.find((x) => x.path === path);
        if (f) f.said = text;
      }));
      if (!data.indexed) {
        const off = await listen<{ label: string; detail: string }>('index-step', ({ payload }) => indexing?.push(payload));
        await invoke('index').catch((e) => indexing?.push({ label: 'could not read history', detail: String(e) }));
        await new Promise((r) => setTimeout(r, 700));
        off();
        folders = (await invoke<{ folders: Folder[] }>('load')).folders;
      }
      clearInterval(spinner);
      indexing = null;
      const page = await invoke<string | null>('kept_page').catch(() => null);
      if (page) { unpack(page, localStorage); readLayout(); }
      if (!(await restoreTabs()) && list[0]) select(list[0].path);
      setTimeout(readNames, 1500);
      restored = true;

      offs.push(await listen<[Omit<Finished, 'ok'>, boolean]>('run-done', ({ payload: [r, ok] }) => tell({ kind: 'done', run: { ...r, ok } })));
      offs.push(await getCurrentWindow().onFocusChanged(({ payload: on }) => {
        if (on && waiting) { openNotice(waiting); waiting = null; }
      }));
      offs.push(await listen<string>('menu', ({ payload }) => menuAction(payload)));
      offs.push(await listen<[string, string]>('command', ({ payload: [id, cmd] }) => {
        const folder = folderOf(id);
        (commands[folder] ??= []).unshift({ cmd, at: Date.now() });
        picks[id] = [];
        sess[id] = { last: cmd, at: Date.now(), out: Date.now(), state: 'running' };
        const f = folders.find((x) => x.path === folder);
        if (f) { f.last = cmd; f.at = Date.now(); f.state = 'running'; f.harness = cmd.split(' ')[0]; }
        setTimeout(readNames, 400);
      }));
      offs.push(await listen<[string, string]>('icon', ({ payload: [id, icon] }) => {
        const f = folders.find((x) => x.path === id);
        if (f) f.icon = icon;
      }));
      offs.push(await listen<string | null>('theme-file', async ({ payload: name }) => {
        await refreshThemes();
        if (name === themes.current) applyTheme(name);
      }));
      offs.push(await listen<string>('pty-exit', ({ payload: id }) => {
        invoke('pty_close', { id });
        drop(id);
      }));
    })();
    const tick = setInterval(() => {
      now = Date.now();
      for (const f of folders) if (f.state === 'running' && f.out && now - f.out > 2500) f.state = 'idle';
      for (const s of Object.values(sess)) if (s.state === 'running' && now - s.out > 2500) s.state = 'idle';
      if (Math.floor(now / 1000) % 2 === 0) pollTasks();
      else readNames();
    }, 1000);
    return () => { clearInterval(tick); offs.forEach((o) => o()); themeStyle.remove(); removeEventListener('mousemove', track); removeEventListener('mouseover', over); removeEventListener('mousedown', hide); removeEventListener('blur', hide); document.documentElement.removeEventListener('mouseleave', hide); removeEventListener('contextmenu', noWebMenu); removeEventListener('keydown', shortcut, true); };
  });
</script>

<svelte:window onkeydown={keys} />

{#if preview}
  <button class="preview" aria-label="Close preview" onclick={() => (preview = null)}><img src={src(preview)} alt="" /></button>
{/if}

<div class="app">
  <header data-tauri-drag-region={os.controls ? 'deep' : ''} class:selfdrawn={os.controls}>
    <div class="seg panels">
      <button class:on={navOn} aria-pressed={navOn} onclick={() => toggle('nav')} title={keyOf('toggle_nav')}>folders</button>
    </div>
    <div class="title" data-tauri-drag-region={os.controls ? 'deep' : ''}>
      {#if cur}{#if cur.icon}<img class="ticon" src={src(cur.icon)} alt="" />{:else if !cur.root}<span class="ticon dim">{@html svg(cur.category)}</span>{/if}{cur.name} <span class="dim">{[cur.harness, sizes[sid]?.join('×')].filter(Boolean).join('  ')}</span>{/if}
    </div>
    <button class="searchbar" onclick={() => openSearch()}>
      <span><span class="long">search folders, commands, files</span><span class="short">search</span></span>
      {@render keycaps(keyOf('search'))}
    </button>
    <div class="seg panels">
      <button class:on={asideOn} aria-pressed={asideOn} onclick={() => toggle('aside')} title={keyOf('toggle_aside')}>log</button>
    </div>
    {#if os.controls}
      <div class="wins">
        <button onclick={() => getCurrentWindow().minimize()} aria-label="Minimize"><svg viewBox="0 0 10 10" width="10" height="10" aria-hidden="true"><path d="M0 5.5h10" stroke="currentColor"/></svg></button>
        <button onclick={() => getCurrentWindow().toggleMaximize()} aria-label={maximized ? 'Restore' : 'Maximize'}><svg viewBox="0 0 10 10" width="10" height="10" aria-hidden="true">
          {#if maximized}<path d="M2.5 2.5v-2h7v7h-2" fill="none" stroke="currentColor"/><rect x="0.5" y="2.5" width="7" height="7" fill="none" stroke="currentColor"/>{:else}<rect x="0.5" y="0.5" width="9" height="9" fill="none" stroke="currentColor"/>{/if}
        </svg></button>
        <button class="shut" onclick={quit} aria-label="Close"><svg viewBox="0 0 10 10" width="10" height="10" aria-hidden="true"><path d="M0.5 0.5l9 9M9.5 0.5l-9 9" stroke="currentColor"/></svg></button>
      </div>
    {/if}
  </header>

  <div class="body" style:--nav-w="{widths.nav}px" style:--aside-w="{widths.aside}px">
    {#if navOn}
    <nav aria-label="Folders" onmouseenter={() => { navHover = true; hold(); }} onmouseleave={() => { navHover = false; hold(400); }}>
      <div class="grip" role="separator" aria-orientation="vertical" aria-label="Resize folders" title="drag to resize, double click to reset"
        onpointerdown={(e) => resize(e, 'nav')} ondblclick={() => resetWidth('nav')}></div>
      <div class="roots">
        <button class="root" onclick={() => openSearch('project')} title={projectRoots.map((r) => tilde(r.path)).join('\n') || 'find projects'}>
          {#if projectRoots[0]}
            <span class="dim">{tilde(projectRoots[0].path).slice(0, -projectRoots[0].name.length)}</span><b class="clip">{projectRoots[0].name}</b>
            {#if projectRoots.length > 1}<span class="dim">+{projectRoots.length - 1}</span>{/if}
          {:else}<b class="clip">projects</b>{/if}
          {@render keycaps(keyOf('browse'))}
          <span class="dim">›</span>
        </button>
      </div>
      <div class="head"><h2>folders</h2><button class="add" onclick={addFolder} aria-label="Add a folder" data-tip={`choose a folder in ${os.files}`}>+</button></div>
      {#if followed.length}
        <div class="followed tiny">
          <p>{#each followed as [from, to], i (from)}{#if i}<br />{/if}<b>{nameOf(to)}</b> moved to {tilde(to.slice(0, -nameOf(to).length - 1))}, so Rume followed it.{/each}</p>
          <button onclick={() => (followed = [])} aria-label="Dismiss">×</button>
        </div>
      {/if}
      <div class="folders">
        {#each list as f, i (f.path)}
          <div class="item" animate:flip={{ duration: moveMs }}>
            {#if f.missing}
            <div class="folder gone" title={f.path}>
              <span class="noicon dim">{@html svg(f.category)}</span>
              <span class="meta">
                <span class="row"><b class="clip">{f.name}</b></span>
                <span class="tiny acts"><span class="dim">moved or deleted</span><button onclick={() => openSearch('project', f.name)}>find it</button><button onclick={() => hideFolder(f.path)}>remove</button></span>
              </span>
            </div>
            {:else}
            <button
              class="folder"
              class:sel={f.path === current}
              class:live={!!tabs[f.path]}
              class:target={link?.to === f.path}
              draggable="true"
              title={f.path}
              ondragstart={(e) => { dragFrom = f.path; e.dataTransfer?.setData('text/plain', f.name); }}
              ondragend={() => (dragFrom = '')}
              ondragover={(e) => e.preventDefault()}
              ondrop={(e) => dropOnFolder(e, f)}
              oncontextmenu={(e) => folderMenu(e, f)}
              onclick={() => select(f.path)}
            >
              {#if f.icon}<img src={src(f.icon)} alt="" />{:else}<span class="noicon dim">{@html svg(f.category)}</span>{/if}
              <span class="meta">
                <span class="row"><b class="clip">{f.name}</b></span>
                <span class="tiny clip" class:waiting={f.state === 'waiting'} class:running={f.state === 'running'}>{f.harness} {stateText(f)}</span>
              </span>
            </button>
            {/if}
            {#if !settings.combined_tabs && (tabs[f.path]?.length ?? 0) > 1}
              {#each tabs[f.path] as t, i (t)}
                {@const s = sess[t]}
                {@const tell = tellOf(t)}
                <button class="sess" class:on={t === sid} onclick={() => show(t)} title={f.path === current && i < 9 ? keyOf(`tab_${i + 1}`) : undefined}>
                  <span class="dim">{i + 1}</span>
                  <span class="clip">{#if tell}<span class="tell" class:waiting={tell === 'waiting'} class:running={tell === 'running'}>●</span>{/if}{logs[t] || readers[t] ? titles[t] : names[t] ?? os.shell}</span>
                  <span class="tiny" class:waiting={tell === 'waiting'} class:running={tell === 'running'}>{tell === 'waiting' ? 'waiting on you' : tell ?? (s ? stateText(s) : '')}</span>
                </button>
              {/each}
            {/if}
          </div>
        {/each}
      </div>
      <p class="hint dim tiny">{list.length ? 'drag a folder into the terminal to bring its last session along' : `${keyOf('browse')} to add your projects`}</p>
    </nav>
    {/if}

    <main>
      {#if barTabs.length > 1}
        <div class="tabs" class:settling role="tablist" style:--slide="{moveMs ? 160 : 0}ms"
          onwheel={(e) => Math.abs(e.deltaY) > Math.abs(e.deltaX) && (e.currentTarget.scrollLeft += e.deltaY)}>
          {#each barTabs as t, i (t)}
            {@const icon = settings.combined_tabs ? iconOf(t) : undefined}
            <span class="tabcell" class:on={t === sid} class:lifted={tabDrag?.moving && tabDrag.from === i} class:landing={tabDrag?.landing && tabDrag.from === i} role="presentation"
              style:transform={tabShift(i) ? `translateX(${tabShift(i)}px)` : undefined}
              onpointerdown={(e) => grabTab(e, i)} onpointermove={dragTab} onpointerup={dropTab} onpointercancel={dropTab}
              onmousedown={(e) => e.button === 1 && e.preventDefault()} onauxclick={(e) => e.button === 1 && closeTab(t)}>
              <button role="tab" aria-selected={t === sid} onclick={() => show(t)} title={settings.combined_tabs ? `${i < 9 ? keyOf(`tab_${i + 1}`) + '  ' : ''}${nameOf(folderOf(t))}` : i < 9 ? keyOf(`tab_${i + 1}`) : undefined}>{i + 1} {#if icon}<img class="tabicon" src={src(icon)} alt="" />{/if}{#if readers[t]}<span class="ficon">{@html fileIcon(readers[t])}</span>{/if}<span class="tabname">{names[t] ?? titles[t] ?? os.shell}</span></button>
              <button class="x" onclick={() => closeTab(t)} aria-label="Close tab" title={keyOf('close_tab')}>×</button>
            </span>
          {/each}
        </div>
      {/if}
      <div class="screen" class:dropping={!!dragFrom && dragFrom !== current} role="region" aria-label="Terminal" bind:clientHeight={screenH} ondragover={(e) => e.preventDefault()}
        ondropcapture={(e) => {
          e.preventDefault();
          e.stopPropagation();
          const t = e.dataTransfer?.getData(ENTRY);
          const asset = e.dataTransfer?.getData(ASSET);
          if (asset && current) pasteInto(current, `${shellPath(asset)} `);
          else if (t && current) pasteInto(current, JSON.parse(t));
          else if (dragFrom && current && dragFrom !== current) openLink(dragFrom, current);
          else if (!dragFrom && e.dataTransfer && current) dropFromOutside(e.dataTransfer, current);
        }}>
        {#each Object.entries(tabs).flatMap(([folder, ids]) => ids.map((id) => ({ folder, id }))) as { folder, id } (id)}
            {#if logs[id]}
              <TaskLog path={logs[id].path} title={logs[id].title} visible={id === sid} />
            {:else if readers[id]}
              <Reader path={readers[id]} {folder} visible={id === sid} tools={finding && id === sid ? findbox : undefined} />
            {:else}
            <Term {id} visible={id === sid} {folder} icon={icons[folder] ?? null} category={folders.find((f) => f.path === folder)?.category ?? 'folder'}
              {harness} showRow={settings.prompt_row} {register} {onopen} {onsize} {onprompt} {oncwd} {intercept} onfile={openPrinted} />
            {/if}
        {/each}
        {#if indexing}
          <div class="indexing" role="status" aria-live="polite">
            <p>{indexing.length ? 'Rume is learning how you work' : 'opening your folders'}</p>
            {#each indexing as s, i (i)}
              <p><span class="ok">✓</span> {s.label} <span class="dim">{s.detail}</span></p>
            {/each}
            <p><span class="accent">{SPIN[spin]}</span> <span class="dim">{indexing.length < 6 ? 'reading…' : 'done'}</span></p>
            <p class="dim">everything stays on this {os.machine}. nothing is sent anywhere.</p>
          </div>
        {:else if !curTabs.length}
          <p class="empty dim">{folders.length ? `pick a folder, or ${keyOf('new_tab')} for a shell here` : 'open a folder with + to start'}</p>
        {/if}

        {#if curPicks.length && pickTop !== null}
          <div class="picks" style:top="{pickTop}px" style:--row="{rowH}px" role="listbox" aria-label="Suggested commands">
            {#each curPicks as p, i (p.cmd)}
              <button role="option" aria-selected={i === pickAt} class:on={i === pickAt} onmouseenter={() => (pickAt = i)} onclick={() => putPick(sid, p.cmd)}>
                <span class="mark">{i === pickAt ? '›' : ''}</span><span class="cmd">{p.cmd}</span><span class="why">{p.why}</span>
              </button>
            {/each}
            <div class="foot"><span>↑↓ move</span><span>⏎ put on the prompt</span><span>esc close</span><span>↓ on an empty prompt reopens</span></div>
          </div>
        {/if}

        {#if finding && !readers[sid]}{@render findbox()}{/if}

        {#if link}
          <div class="handoff" role="dialog" aria-label="Hand over a session">
            <div><span class="mark">❯</span> which <b>{nameOf(link.from)}</b> session should <b>{nameOf(link.to)}</b> read?</div>
            <div class="sessions" role="listbox" aria-label="Which session">
              {#each choices ?? [] as c (c.key)}
                <button class:on={c.key === chosen} role="option" aria-selected={c.key === chosen} onclick={() => { chosen = c.key; handOver(); }}>
                  <span class="mark">{c.key === chosen ? '❯' : ''}</span><span class="clip">{c.name}</span><span class="dim">{c.key === 'path' ? 'just the path' : ago(c.at)}</span>
                </button>
              {:else}
                <div class="dim">  looking for sessions…</div>
              {/each}
            </div>
            <div class="dim">  ↑↓ pick   ⏎ or click to send it   esc cancel</div>
          </div>
        {/if}
      </div>
      <footer class="status dim">
        {#if cur}<span class="clip">{tilde(cur.path)}</span>{/if}
        <span class="grow"></span><span>{keyOf('new_tab')} tab  {keyOf('keep')} keep  {keyOf('find')} find</span>
        <button class="themebtn" onclick={() => (themeOpen = !themeOpen)} aria-expanded={themeOpen} title={keyOf('settings')}>theme {themes.current}</button>
        {#if themeOpen}
          <div class="themes" role="menu">
            {#each themes.list as t (t)}
              <button role="menuitemradio" aria-checked={t === themes.current} class:on={t === themes.current} onclick={() => applyTheme(t)}><span class="mark">{t === themes.current ? '›' : ' '}</span>{t}</button>
            {/each}
            <div class="sep"></div>
            {#if agent}<button role="menuitem" onclick={editTheme}>change the look with {agent}</button>{/if}
            <button role="menuitem" onclick={() => { themeOpen = false; copyTheme(themes.current); }}>copy as a new theme</button>
            <button role="menuitem" onclick={installTheme}>import a theme (iTerm, Ghostty, Alacritty, VS Code, css)…</button>
            <button role="menuitem" onclick={() => { themeOpen = false; openPath(themes.dir); }}>open the themes folder</button>
          </div>
        {/if}
      </footer>
    </main>

    {#if asideOn}
    <aside aria-label="Log and assets">
      <div class="grip" role="separator" aria-orientation="vertical" aria-label="Resize log" title="drag to resize, double click to reset"
        onpointerdown={(e) => resize(e, 'aside')} ondblclick={() => resetWidth('aside')}></div>
      {#if cur?.said}
        <section class="said">
          <div class="head"><h2>last time</h2></div>
          <p>{cur.said}</p>
        </section>
      {/if}
      <section class="log">
        <div class="head"><h2>log</h2><span class="dim tiny">drag a thought into any terminal</span></div>
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div class="writebox">
          <div class="compose" bind:this={composer} contenteditable="true" role="textbox" tabindex="0" aria-multiline="true" aria-label="Write a thought"
            onkeydown={composerKey} onpaste={composerPaste} oninput={renumber} onclick={composerClick}></div>
          {#if blank}<div class="writehint" aria-hidden="true">think here, or paste an image. enter keeps it, ⇧enter new line, {keyOf('keep')} keeps the terminal selection</div>{/if}
        </div>
        <div class="entries">
          {#each days as [day, entries] (day)}
            <h3 class="dim">{day}</h3>
            {#each entries ?? [] as e (e.at + e.text)}
              <div class="entry" role="listitem" draggable="true"
                ondragstart={(ev) => { dragFrom = ''; ev.dataTransfer?.setData(ENTRY, JSON.stringify(dragPieces(e))); ev.dataTransfer?.setData('text/plain', dragText(e)); }}>
                <span class="dim stamp">{clock(e.at)}</span>
                <div class="grow">
                  <p>{#each segments(e) as s, i (i)}{#if s.image}<button class="chip" title="preview and copy" onclick={() => { preview = s.image!; invoke('copy_image', { path: s.image }); }}><span>image {s.n}</span><img src={src(s.image)} alt="" draggable="false" /></button>{:else}{s.text}{/if}{/each}</p>
                  <div class="emeta dim">
                    {#if e.folder}
                      <button class="flink" onclick={() => select(e.folder)}>
                        {#if icons[e.folder]}<img src={src(icons[e.folder])} alt="" />{/if}{nameOf(e.folder)}
                      </button>
                    {/if}
                    <span class="grow"></span>
                    <button class="act" onclick={() => forget(e)}>delete</button>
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
        onpointerdown={resizeAssets} ondblclick={() => { assetsH = 0; localStorage.removeItem('rume-assets-h'); }}></div>
      <section class="assets" style:flex={assetsH ? `0 0 ${assetsH}px` : null}>
        <div class="head">
          <h2>assets</h2>
          <div class="seg" role="tablist">
            <button class:on={tab === 'files'} role="tab" aria-selected={tab === 'files'} onclick={() => (tab = 'files')}>files</button>
            <button class:on={tab === 'task'} role="tab" aria-selected={tab === 'task'} onclick={() => { tab = 'task'; pollTasks(); }}>task{curTasks.length ? ` ${curTasks.length}` : ''}</button>
          </div>
        </div>

        {#if tab === 'files'}
          <Files list={curAssets} folder={current} {now} bind:picked={selPath} />
        {:else}
          {#each curTasks as t (t.pid)}
            <div class="task">
              <button class="run" onclick={() => expand(t)} title={t.log ? 'open its output in a tab' : 'go to its tab'}>
                <span class="ok">●</span><span class="clip" title={t.cmd}>{t.name}</span><span class="dim tiny">{dur(t.secs)}</span><span class="dim">↗</span>
              </button>
              <div class="taskinfo dim tiny">
                {#each t.ports as p (p)}<button class="port" onclick={() => openUrl(`http://localhost:${p}`)}>localhost:{p}</button>{/each}
                <span>{t.by ? `${t.by} in tab ${barTabs.indexOf(t.tab) + 1}` : `tab ${barTabs.indexOf(t.tab) + 1}`}</span>
              </div>
            </div>
          {:else}<p class="dim">things running in {cur?.name ?? 'this folder'}, like npm run dev or a build, show up here.</p>{/each}
        {/if}
      </section>
    </aside>
    {/if}
  </div>
</div>

{#if notice}
  {@const n = notice}
  <div class="donebar" role="status" aria-live="polite">
    {#if n.kind === 'open'}
      <span class="ok">›</span>
      <span class="what">{n.request}</span>
      <button onclick={() => openNotice(n)}>open {nameOf(n.path)}?</button>
    {:else if n.kind === 'ready'}
      <span class="ok">›</span>
      <span class="what">{n.later.request}</span>
      <span class="dim">ready</span>
      <button onclick={() => openNotice(n)}>perform?</button>
    {:else}
      <span class={n.run.ok ? 'ok' : 'bad'}>{n.run.ok ? '✓' : '✗'}</span>
      <span class="what">{n.run.title}</span>
      <span class="dim">{n.run.ok ? 'done' : 'failed'}</span>
      <button onclick={() => openNotice(n)}>open</button>
    {/if}
    <button class="dim" onclick={() => (notice = null)} aria-label="Dismiss">×</button>
  </div>
{/if}

{#if ctx}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="ctxback" onpointerdown={() => (ctx = null)} oncontextmenu={(e) => { e.preventDefault(); ctx = null; }}></div>
  <div class="ctx" role="menu" tabindex="-1" bind:this={ctxEl} style:left="{ctx.x}px" style:top="{ctx.y}px" onkeydown={ctxKey}>
    {#each ctx.items as it, i (i)}
      {#if it === 'sep'}<hr />{:else}
        <button role="menuitem" disabled={it.disabled} onclick={() => { ctx = null; it.action(); }}>
          <span>{it.label}</span>{#if it.keys}<span class="dim">{it.keys}</span>{/if}
        </button>
      {/if}
    {/each}
  </div>
{/if}

{#if searching}
  <Search extra={searchExtra} start={scopeAt} seed={seedQuery} plan={planAt} current={current ?? ''} tab={sid ?? ''} screen={() => terms[sid]?.text(60) ?? ''} harness={agent ?? harness} {agent} {icons} {thinking} ontune={tune} oncommand={runCommand} onteach={teachCommand} onlater={readyLater} ondone={(run, ok) => tell({ kind: 'done', run: { ...run, ok } })} onresume={resumeSession} onlog={(r) => { searching = false; invoke('history_opened', { id: r.id }); logTab(r.id, r.log, r.title); }} onpick={pickResult} onclose={() => { searching = false; terms[sid]?.focus(); }} />
{/if}
{#snippet findbox()}
  <div class="findbar">
    <span class="dim">find</span>
    <input use:autofocus bind:value={findQ} aria-label="Find" autocomplete="off" autocapitalize="off" spellcheck="false"
      onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); findNext(e.shiftKey); } if (e.key === 'Escape') { e.preventDefault(); finding = false; terms[sid]?.focus(); } }} />
    <span class="dim">↵ next ⇧↵ back</span>
  </div>
{/snippet}
{#snippet keycaps(combo: string)}
  <span class="keys">{#each caps(combo) as k, i}{#if i}<span class="plus">+</span>{/if}<kbd>{k}</kbd>{/each}</span>
{/snippet}
{#if quitWarn}
  <div class="quitwarn" role="alert"><span>{quitWarn}.</span> {@render keycaps(keyOf('quit'))} <span class="dim">again quits anyway</span></div>
{/if}
{#if closeWarn}
  <div class="quitwarn" role="alert"><span>{closeWarn.text}.{#if closeWarn.last}<span class="lastline dim">{closeWarn.last}</span>{/if}</span> {@render keycaps('⌘W')} <span class="dim">or × again closes it</span></div>
{/if}
{#if tip?.text}
  <div class="tip" role="tooltip" use:besideCursor={{ x: tip.x, y: tip.y }}>
    {#if isKeyLabel(tip.text)}{@render keycaps(tip.text)}{:else}{tip.text}{/if}
  </div>
{/if}
{#if settingsOpen}
  <SettingsBox {settings} {found} themes={themes.list} theme={themes.current} panels={{ folders: showNav, log: showAside }}
    onchange={setSettings} ontheme={applyTheme} onbg={setBg} onpanel={toggle} onclose={() => { settingsOpen = false; terms[sid]?.focus(); }} />
{/if}

<style>
  .app { height: 100vh; display: flex; flex-direction: column; }
  header > *, .status > * { zoom: var(--panel-zoom, 1); }
  header { height: calc(38px * var(--panel-zoom, 1)); flex-shrink: 0; display: flex; align-items: center; gap: 12px; padding: 0 10px 0 84px; background: var(--side-g); border-bottom: 1px solid var(--line); }
  header.selfdrawn { padding: 0 0 0 10px; }
  .wins { display: flex; align-self: stretch; margin-left: 6px; }
  .wins button { width: 44px; display: grid; place-items: center; border: 0; border-radius: 0; background: none; color: var(--dim); cursor: pointer; }
  .wins button:hover { background: var(--line); color: var(--text); }
  .wins .shut:hover { background: #c42b1c; color: #fff; }
  .tip { position: fixed; z-index: 50; max-width: 320px; padding: 3px 8px; border: 1px solid var(--line); border-radius: var(--r); background: var(--bg);
    color: var(--text); font-size: 11px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; pointer-events: none; box-shadow: 0 2px 8px var(--shade);
    display: flex; align-items: center; gap: 4px; }
  .quitwarn { position: fixed; top: 72px; left: 50%; transform: translateX(-50%); z-index: 60; max-width: calc(100vw - 32px); display: flex; align-items: center; gap: 8px;
    padding: 10px 14px; border: 1px solid var(--line); border-left: 2px solid var(--accent); border-radius: var(--r); background: var(--bg); box-shadow: 0 4px 16px var(--shade);
    white-space: nowrap; animation: rise 0.16s ease-out; }
  .quitwarn span:first-child { overflow: hidden; text-overflow: ellipsis; }
  .quitwarn .lastline { display: block; max-width: 70ch; overflow: hidden; text-overflow: ellipsis; margin-top: 2px; }
  .keys { display: inline-flex; align-items: center; gap: 4px; flex-shrink: 0; }
  .keys kbd { min-width: 18px; height: 18px; padding: 0 4px; display: inline-grid; place-items: center; border: 1px solid var(--line);
    border-bottom-width: 2px; border-radius: var(--r); background: var(--soft); color: var(--text); font: 11px/1 var(--ui-font); }
  .keys .plus { color: var(--dim); }
  .title { flex: 1; text-align: center; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ticon { display: inline-block; width: 14px; height: 14px; margin-right: 7px; vertical-align: -2px; border-radius: 3px; object-fit: cover; }
  .ticon :global(svg) { display: block; width: 14px; height: 14px; }
  .searchbar { width: 280px; height: 24px; display: flex; align-items: center; gap: 8px; padding: 0 4px 0 8px; border-radius: var(--r); border: 1px solid var(--line); background: var(--bg); color: var(--dim); }
  .searchbar:hover { color: var(--text); }
  .searchbar > span:first-child { flex: 1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .searchbar { width: clamp(150px, 24vw, 300px); }
  .searchbar .short { display: none; }
  @media (max-width: 1100px) { .title .dim { display: none; } }
  @media (max-width: 950px) { .searchbar .long { display: none; } .searchbar .short { display: inline; } }
  @media (max-width: 700px) { header { gap: 6px; } .searchbar :global(.keys) { display: none; } .searchbar { width: 90px; } }
  .body { flex: 1; display: flex; min-height: 0; }
  .grip { position: absolute; top: 0; bottom: 0; right: -3px; width: 6px; z-index: 5; cursor: col-resize; }
  .grip:hover { background: var(--line); }
  aside .grip { right: auto; left: -3px; }
  :global(body.resizing), :global(body.resizing *) { cursor: col-resize !important; user-select: none; }
  :global(body.resizing.rows), :global(body.resizing.rows *) { cursor: row-resize !important; }
  nav, aside { zoom: var(--panel-zoom, 1); }
  nav { position: relative; width: calc(var(--nav-w) / var(--panel-zoom, 1)); flex-shrink: 1; min-width: 150px; background: var(--side-g); border-right: 1px solid var(--line); padding: 10px 6px; display: flex; flex-direction: column; min-height: 0; }
  .roots { display: flex; flex-direction: column; padding-bottom: 8px; margin-bottom: 8px; border-bottom: 1px solid var(--line); }
  .root { display: flex; align-items: center; gap: 2px; padding: 5px 8px; border-radius: var(--r); }
  .root:hover { background: var(--soft); }
  .root b { flex: 1; font-weight: 600; }
  .root .keys { margin-right: 6px; }
  .head { display: flex; justify-content: space-between; align-items: center; gap: 8px; padding: 0 8px 6px; }
  h2 { margin: 0; font-size: inherit; font-weight: 400; color: var(--dim); white-space: nowrap; }
  h2::before { content: '# '; }
  .add { width: 20px; height: 20px; border-radius: var(--r); text-align: center; color: var(--dim); }
  .add:hover { background: var(--soft); color: var(--text); }
  .folders { overflow-y: auto; flex: 1; min-height: 0; }
  .ctxback { position: fixed; inset: 0; z-index: 90; }
  .ctx { position: fixed; z-index: 91; min-width: 220px; padding: 4px; background: var(--side); border: 1px solid var(--line); border-radius: var(--r, 6px);
    box-shadow: 0 8px 24px var(--shade); font: var(--ui-size, 12px)/1.4 var(--ui-font, var(--mono)); outline: none; }
  .ctx button { width: 100%; display: flex; justify-content: space-between; gap: 24px; padding: 5px 10px; border-radius: 4px; text-align: left; color: var(--text); white-space: nowrap; }
  .ctx button:hover:not(:disabled), .ctx button:focus-visible { background: var(--sel); outline: none; }
  .ctx button:disabled { color: var(--dim); opacity: 0.6; }
  .ctx hr { border: 0; border-top: 1px solid var(--line); margin: 4px 6px; }
  .folder { width: 100%; display: flex; gap: 8px; align-items: flex-start; padding: 5px 8px; border-radius: var(--r); border-left: 2px solid transparent; }
  .folder:hover { background: var(--soft); }
  .folder.sel { background: var(--sel); border-left-color: var(--accent); }
  .folder.target { box-shadow: inset 0 0 0 1px var(--accent); }
  .folder.gone b { color: var(--dim); font-weight: 400; text-decoration: line-through; text-decoration-color: var(--line); }
  .folder.gone .acts { display: flex; gap: 10px; white-space: nowrap; overflow: hidden; }
  .folder.gone .acts button { color: var(--dim); border-bottom: 1px solid var(--line); }
  .folder.gone .acts button:hover { color: var(--text); border-bottom-color: var(--accent); }
  .followed { margin: 0 8px 6px; padding: 6px 8px; border-left: 2px solid var(--ok); background: var(--soft); border-radius: var(--r); display: flex; gap: 8px; align-items: flex-start; }
  .followed p { margin: 0; flex: 1; }
  .followed button { color: var(--dim); }
  .sess { width: 100%; display: grid; grid-template-columns: 2ch 1fr auto; gap: 6px; align-items: baseline; padding: 2px 8px 2px 32px; border-radius: var(--r); text-align: left; }
  .sess:hover { background: var(--soft); }
  .sess.on { background: var(--sel); }
  .tell { margin-right: 1ch; color: var(--dim); font-size: 9px; vertical-align: 2px; }
  .folder img, .noicon { width: 16px; height: 16px; border-radius: 4px; flex-shrink: 0; margin-top: 2px; object-fit: cover; text-align: center; }
  .noicon :global(svg) { display: block; width: 14px; height: 14px; margin: 1px; }
  .folder.live b::after { content: ' ●'; color: var(--ok); font-size: 9px; vertical-align: 2px; }
  .indexing { position: absolute; inset: 0; padding: 18px 20px; font: var(--term-font-size, 13px)/1.7 var(--term-font, var(--mono)); background: var(--term-bg, var(--bg)); color: var(--term-fg, var(--text)); }
  .indexing p { margin: 0; }
  .indexing .ok { color: var(--ok); }
  .indexing .accent { color: var(--accent); }
  .panels button { font-size: 11px; }
  .meta { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .row { display: flex; gap: 6px; align-items: baseline; }
  .row b { flex: 1; font-weight: 600; }
  .clip { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; display: block; min-width: 0; }
  .tiny { font-size: 11px; }
  .waiting { color: var(--accent); }
  .running { color: var(--ok); }
  .hint { margin: 8px 8px 0; line-height: 1.45; }
  main { flex: 1; min-width: min(calc(480px * var(--panel-zoom, 1)), 100%); display: flex; flex-direction: column; background: var(--term-g); }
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
  .tabicon { width: 14px; height: 14px; border-radius: 3px; vertical-align: -2px; margin-right: 5px; object-fit: cover; }  .tabcell .x { width: 22px; height: 100%; text-align: center; opacity: 0.5; }
  .tabcell .x:hover { opacity: 1; }
  .screen { position: relative; flex: 1; min-height: 0; }
  .screen.dropping { box-shadow: inset 0 0 0 1px var(--accent); }
  .empty { position: absolute; inset: 0; display: grid; place-items: center; margin: 0; }
  .picks { position: absolute; left: 14px; width: min(72ch, calc(100% - 28px)); z-index: 2; display: flex; flex-direction: column;
    font: var(--term-font-size)/var(--row, 1.25) var(--term-font); color: var(--term-fg); background: var(--term-g); }
  .picks button { display: flex; gap: 2ch; width: 100%; min-width: 0; overflow: hidden; height: var(--row); align-items: center; white-space: pre; }
  .picks button.on { background: var(--term-sel); }
  .picks .mark { width: 2ch; flex-shrink: 0; color: var(--accent); text-align: center; }
  .picks .cmd { flex: 1 1 auto; min-width: 6ch; max-width: 100%; overflow: hidden; text-overflow: ellipsis; }
  .picks .why { flex: 0 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; padding-right: 1ch; color: var(--dim); }
  .picks .foot { display: flex; flex-wrap: wrap; column-gap: 2ch; line-height: var(--row); padding-left: 2ch; color: var(--dim); min-width: 0; }
  .picks .foot span { white-space: normal; overflow-wrap: anywhere; min-width: 0; max-width: 100%; }
  .findbar { position: absolute; top: 0; right: 14px; display: flex; align-items: center; gap: 10px; padding: 4px 8px; background: var(--side); border: 1px solid var(--line); border-top: none; z-index: 3; }
  .findbar input { width: 200px; border: none; background: transparent; }
  .handoff { position: absolute; left: 0; right: 0; bottom: 0; z-index: 3; display: flex; flex-direction: column; padding: 6px 14px 8px; background: var(--term-bg); border-top: 1px solid var(--line); color: var(--term-fg); font: var(--term-font-size)/1.6 var(--term-font); white-space: pre; }
  .handoff .mark { color: var(--accent); }
  .sessions { display: flex; flex-direction: column; max-height: 10lh; overflow-y: auto; margin: 2px 0; }
  .sessions button { display: grid; grid-template-columns: 2ch 1fr auto; gap: 1ch; width: 100%; padding-right: 1ch; text-align: left; font: inherit; color: inherit; }
  .sessions button:hover { background: color-mix(in srgb, var(--term-sel) 50%, transparent); }
  .sessions button.on { background: var(--term-sel); }
  .donebar { position: fixed; right: 16px; bottom: calc(34px * var(--panel-zoom, 1)); z-index: 70; zoom: var(--panel-zoom, 1); display: flex; align-items: center; gap: 10px; max-width: min(520px, 60vw); padding: 8px 10px 8px 12px; background: var(--side-g, var(--bg)); border: 1px solid var(--line); border-radius: var(--r); box-shadow: 0 6px 24px var(--shade); }
  .donebar .what { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .donebar .ok { color: var(--ok); }
  .donebar .bad { color: #e06c75; }
  .donebar button { cursor: pointer; padding: 2px 6px; border-radius: var(--r); }
  .donebar button:hover { background: var(--soft); color: var(--text); }
  .status { position: relative; height: calc(24px * var(--panel-zoom, 1)); flex-shrink: 0; display: flex; align-items: center; gap: 16px; padding: 0 8px 0 14px; border-top: 1px solid var(--line); font-size: 11px; white-space: pre; }
  .themebtn { color: var(--dim); }
  .themebtn:hover { color: var(--text); }
  .themes { position: absolute; right: 8px; bottom: 26px; min-width: 240px; display: flex; flex-direction: column; padding: 4px 0; background: var(--side); border: 1px solid var(--line); color: var(--text); font-size: var(--ui-size); z-index: 5; }
  .themes button { padding: 3px 10px 3px 0; white-space: pre; }
  .themes button[role='menuitem'] { padding-left: 2ch; }
  .themes button:hover { background: var(--soft); }
  .themes .mark { display: inline-block; width: 2ch; text-align: center; color: var(--accent); }
  .sep { height: 1px; background: var(--line); margin: 4px 0; }
  .grow { flex: 1; min-width: 0; }
  aside { position: relative; width: calc(var(--aside-w) / var(--panel-zoom, 1)); flex-shrink: 1; min-width: 180px; border-left: 1px solid var(--line); background: var(--side-g); display: flex; flex-direction: column; min-height: 0; }
  aside section { padding: 10px 12px; display: flex; flex-direction: column; gap: 8px; min-height: 0; overflow-y: auto; }
  aside .head { padding: 0; container-type: inline-size; }
  aside .head .tiny { white-space: nowrap; }
  @container (max-width: 300px) { aside .head .tiny { display: none; } }
  aside p { margin: 0; line-height: 1.5; }
  .log { flex: 1 1 55%; }
  .said { flex: 0 0 auto; border-bottom: 1px solid var(--line); }
  .assets { flex: 1 1 45%; border-top: 1px solid var(--line); gap: 12px; }
  .rowgrip { position: relative; height: 0; flex: none; z-index: 5; }
  .rowgrip::after { content: ''; position: absolute; left: 0; right: 0; top: -3px; height: 6px; cursor: row-resize; }
  .rowgrip:hover::after { background: var(--line); }
  .said p { user-select: text; -webkit-user-select: text; cursor: text; }
  .compose { position: relative; flex-shrink: 0; min-height: calc(3lh + 12px); max-height: 40vh; overflow-y: auto; background: var(--bg); border: 1px solid var(--line); border-radius: var(--r); padding: 6px 8px; line-height: 1.7; white-space: pre-wrap; word-break: break-word; outline: none; cursor: text; }
  .compose:focus { border-color: var(--accent); }
  .writebox { position: relative; flex-shrink: 0; }
  .writehint { position: absolute; inset: 7px 9px; overflow: hidden; line-height: 1.7; color: var(--dim); pointer-events: none; }
  .log > .entries > p.tiny { font-size: 10.5px; user-select: text; -webkit-user-select: text; cursor: text; }
  .log :global(.chip) { display: inline-flex; align-items: center; gap: 5px; height: 1.5em; padding: 0 6px; margin: 0 1px; vertical-align: middle; border: 1px solid var(--line); border-radius: var(--r); background: var(--soft); color: var(--text); font: inherit; font-size: 0.9em; line-height: 1; white-space: nowrap; user-select: none; cursor: pointer; }
  .log :global(.chip:hover) { background: var(--sel); }
  .log :global(.chip img) { width: 1.15em; height: 1.15em; border-radius: 2px; object-fit: cover; }
  .log :global(.chip .x) { width: 1.1em; height: 1.1em; display: grid; place-items: center; margin-right: -3px; color: var(--dim); border-radius: 2px; }
  .log :global(.chip .x:hover) { color: var(--text); background: var(--line); }
  .preview { position: fixed; inset: 0; z-index: 60; display: grid; place-items: center; padding: 40px; background: rgba(0, 0, 0, 0.72); cursor: zoom-out; }
  .preview img { max-width: 100%; max-height: 100%; border-radius: var(--r); box-shadow: 0 8px 32px var(--shade); }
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
  .cmd { display: flex; gap: 10px; align-items: baseline; justify-content: space-between; padding: 4px 0; min-width: 0; }
</style>
