import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { keyFor, os } from '$lib/os.svelte';
import { inField, rightClick } from '$lib/platform';
import { unpack } from '$lib/restore';
import { OLD_FONT } from '$lib/storage';
import { everyInterval } from '$lib/timers';
import type { Finished } from '$lib/notice-text';
import type { Settings } from '$lib/settings-values';
import type { Entry } from '$lib/thoughts';
import { terms } from './terminals';
import { clock } from './clock.svelte';
import { workspace, type Folder } from './workspace.svelte';
import { sessionTabs } from './session-tabs.svelte';
import { panels } from './panels.svelte';
import { appearance } from './appearance.svelte';
import { thoughtLog } from './thought-log.svelte';
import { folderActivity } from './folder-activity.svelte';
import { overlays, SPIN } from './overlays.svelte';
import { openWaiting, tell } from './notices.svelte';
import { closeTabNow, followFolders, restoreTabs, select } from './navigation.svelte';
import { onCommand, onPty } from './terminal-events.svelte';
import { menuAction } from './keyboard.svelte';

export function startFollowing() {
  const stopFollowing = everyInterval(followFolders, 3000);
  window.addEventListener('focus', followFolders);
  return () => {
    stopFollowing();
    window.removeEventListener('focus', followFolders);
  };
}

function tick() {
  const now = (clock.now = Date.now());
  for (const f of workspace.folders) if (f.state === 'running' && f.out && now - f.out > 2500) f.state = 'idle';
  for (const s of Object.values(sessionTabs.sess)) if (s.state === 'running' && now - s.out > 2500) s.state = 'idle';
  // Linux: each every 4 s, not every 2 s; on WebKitGTK each poll's re-render costs more than on WKWebView or WebView2
  const slot = Math.floor(now / 1000) % (os.pc && !os.win ? 8 : 2);
  if (slot % 4 === 0) folderActivity.pollTasks();
  else if (slot % 4 === 1) sessionTabs.readNames();
}

async function load(offs: (() => void)[]) {
  const ov = overlays;
  ov.indexing = [];
  const stopSpinning = everyInterval(() => (ov.spin = (ov.spin + 1) % SPIN.length), 80);
  await appearance.refreshThemes();
  await appearance.applyTheme(appearance.themes.current);
  const data = await invoke<{ folders: Folder[]; log: Entry[]; harness: string; indexed: boolean; settings: Settings; moved: [string, string][] }>('load');
  appearance.settings = data.settings;
  appearance.paint();
  appearance.followScreen();
  offs.push(await getCurrentWindow().onMoved(appearance.followScreen), await getCurrentWindow().onScaleChanged(appearance.followScreen));
  if (os.controls) {
    const w = getCurrentWindow();
    const sync = async () => { panels.maximized = await w.isMaximized().catch(() => false); };
    await sync();
    offs.push(await w.onResized(sync));
  }
  workspace.folders = data.folders;
  workspace.followed = data.moved;
  thoughtLog.log = data.log;
  workspace.harness = data.harness;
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
  offs.push(await listen<[string, string, number]>('pty', ({ payload: [id, data, bytes] }) => onPty(id, data, bytes)));
  invoke<string | null>('ready_harness').then((h) => (appearance.found = h)).catch(() => (appearance.found = null));
  offs.push(await listen<[string, string]>('said', ({ payload: [path, text] }) => {
    const f = workspace.folderAt(path);
    if (f) f.said = text;
  }));
  if (!data.indexed) {
    const off = await listen<{ label: string; detail: string }>('index-step', ({ payload }) => ov.indexing?.push(payload));
    await invoke('index').catch((e) => ov.indexing?.push({ label: 'could not read history', detail: String(e) }));
    await new Promise((r) => setTimeout(r, 700));
    off();
    workspace.folders = (await invoke<{ folders: Folder[] }>('load')).folders;
  }
  stopSpinning();
  ov.indexing = null;
  const page = await invoke<string | null>('kept_page').catch(() => null);
  if (page) { unpack(page, localStorage); panels.readLayout(); }
  if (!(await restoreTabs()) && workspace.list[0]) select(workspace.list[0].path);
  setTimeout(sessionTabs.readNames, 1500);
  sessionTabs.restored = true;

  offs.push(await listen<[Omit<Finished, 'ok'>, boolean]>('run-done', ({ payload: [r, ok] }) => tell({ kind: 'done', run: { ...r, ok } })));
  offs.push(await getCurrentWindow().onFocusChanged(({ payload: on }) => {
    if (on) openWaiting();
  }));
  offs.push(await listen<string>('menu', ({ payload }) => menuAction(payload)));
  offs.push(await listen<[string, string]>('command', ({ payload: [id, cmd] }) => onCommand(id, cmd)));
  offs.push(await listen<[string, string]>('icon', ({ payload: [id, icon] }) => {
    const f = workspace.folderAt(id);
    if (f) f.icon = icon;
  }));
  offs.push(await listen<string | null>('theme-file', async ({ payload: name }) => {
    await appearance.refreshThemes();
    if (name === appearance.themes.current) appearance.applyTheme(name);
  }));
  offs.push(await listen<string>('pty-exit', ({ payload: id }) => closeTabNow(id)));
}

export function startApp() {
  appearance.mountThemeStyle();
  localStorage.removeItem(OLD_FONT);
  const stopTips = startTooltips();
  const noWebMenu = (e: MouseEvent) => {
    const t = e.target as HTMLElement;
    if (!inField(t)) e.preventDefault();
    const act = t.closest?.('.xterm') && rightClick(os.pc, !!terms[sessionTabs.sid]?.selection());
    if (!act) return;
    menuAction(act);
    if (act === 'copy') terms[sessionTabs.sid]?.unselect();
  };
  addEventListener('contextmenu', noWebMenu);
  const shortcut = (e: KeyboardEvent) => {
    const id = keyFor(e);
    const field = inField(e.target);
    if (!id || ((id === 'copy' || id === 'paste') && field) || (id === 'copy' && !terms[sessionTabs.sid]?.selection())) return;
    e.preventDefault();
    e.stopPropagation();
    if (!e.repeat) menuAction(id);
  };
  addEventListener('keydown', shortcut, true);
  const offs: (() => void)[] = [];
  load(offs);
  const stopTicking = everyInterval(tick, 1000);
  return () => { stopTicking(); offs.forEach((o) => o()); appearance.themeStyle.remove(); stopTips(); removeEventListener('contextmenu', noWebMenu); removeEventListener('keydown', shortcut, true); };
}

function startTooltips() {
  const ov = overlays;
  let tipTimer: ReturnType<typeof setTimeout>;
  let mouse = { x: 0, y: 0 };
  const track = (e: MouseEvent) => {
    mouse = { x: e.clientX, y: e.clientY };
    if (ov.tip) ov.tip = { ...ov.tip, ...mouse };
  };
  const over = (e: MouseEvent) => {
    const el = (e.target as HTMLElement).closest<HTMLElement>('[title], [data-tip]');
    clearTimeout(tipTimer);
    ov.tip = null;
    if (!el) return;
    if (el.title) { el.dataset.tip = el.title; el.removeAttribute('title'); }
    tipTimer = setTimeout(() => {
      ov.tip = { text: el.dataset.tip ?? '', ...mouse };
    }, 450);
  };
  const hide = () => { clearTimeout(tipTimer); ov.tip = null; };
  addEventListener('mousemove', track);
  addEventListener('mouseover', over);
  addEventListener('mousedown', hide);
  addEventListener('blur', hide);
  document.documentElement.addEventListener('mouseleave', hide);
  return () => {
    removeEventListener('mousemove', track);
    removeEventListener('mouseover', over);
    removeEventListener('mousedown', hide);
    removeEventListener('blur', hide);
    document.documentElement.removeEventListener('mouseleave', hide);
  };
}
