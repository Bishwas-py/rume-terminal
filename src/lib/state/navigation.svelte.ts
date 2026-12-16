import { invoke } from '@tauri-apps/api/core';
import { open as pick } from '@tauri-apps/plugin-dialog';
import { revealItemInDir } from '@tauri-apps/plugin-opener';
import { os, slash, untilde } from '$lib/os.svelte';
import { copyText } from '$lib/copy.svelte';
import { base as nameOf, ownerOf, projectAt } from '$lib/paths';
import { clampIndex, wrapIndex } from '$lib/list-index';
import { droppedText } from '$lib/format';
import { insertAfter, newTabId } from '$lib/tab-order';
import { busyNote, closeWarnText, working, type Busy } from '$lib/busy';
import { asksForInput } from '$lib/ansi';
import { droppedEntry } from '$lib/thoughts';
import { imageFiles, saveImage } from '$lib/images';
import { scrollIntoViewSoon } from '$lib/app-events';
import { KEPT_TABS } from '$lib/storage';
import { screenKey } from '$lib/terminal-text';
import { agentPid, startWith, terms } from './terminals';
import { workspace, type Folder } from './workspace.svelte';
import { sessionTabs, type Kept } from './session-tabs.svelte';
import { appearance, BUILT_IN } from './appearance.svelte';
import { commandPicks } from './picks.svelte';
import { folderActivity, type Task } from './folder-activity.svelte';
import { overlays } from './overlays.svelte';
import { notices } from './notices.svelte';
import { bringSession } from './handoff.svelte';

export const focusNow = () => setTimeout(() => terms[sessionTabs.sid]?.focus(), 30);

export const typeInto = (folder: string, data: string, ms: number) =>
  setTimeout(() => invoke('pty_write', { id: sessionTabs.active[folder] ?? folder, data }), ms);

export function select(path: string) {
  const t = sessionTabs;
  const f = workspace.folderAt(path);
  if (!f) return;
  if (!t.tabs[path]?.length) {
    const id = Object.values(t.tabs).flat().includes(path) ? newTabId(path) : path;
    t.tabs[path] = [id];
    t.active[path] = id;
  }
  workspace.current = path;
  commandPicks.pickAt = 0;
  scrollIntoViewSoon('.folder.sel');
  if (f.state === 'waiting') f.state = 'idle';
  if (!f.root) invoke('statements', { folders: [path], harness: appearance.agent ?? '' }).catch(() => {});
  commandPicks.placePicks();
  focusNow();
}

export function show(id: string) {
  const t = sessionTabs;
  t.active[t.folderOf(id)] = id;
  if (t.sess[id]?.state === 'waiting') t.sess[id].state = 'idle';
  select(t.folderOf(id));
  scrollIntoViewSoon('.tabcell.on', { block: 'nearest', inline: 'nearest' });
}

export function newTab() {
  const t = sessionTabs;
  const current = workspace.current;
  if (!current) return;
  const id = newTabId(current);
  if (appearance.settings.combined_tabs) t.combinedOrder = insertAfter(t.barTabs, t.sid, id);
  t.addTab(current, id);
  focusNow();
}

function leaveFolder(path: string) {
  if (workspace.current !== path) return;
  workspace.current = '';
  if (workspace.list[0]) select(workspace.list[0].path);
}

export async function hideFolder(path = workspace.current) {
  const f = workspace.folderAt(path);
  if (!f || f.name === '~') return;
  await invoke('hide_folder', { path });
  for (const id of sessionTabs.tabs[path] ?? []) closeTab(id);
  f.pinned = false;
  leaveFolder(path);
}

function moveKey<T>(map: Record<string, T>, from: string, to: string) {
  if (!(from in map)) return;
  map[to] = map[from];
  delete map[from];
}

export async function followFolders() {
  const t = sessionTabs;
  const watched = workspace.folders.filter((f) => !f.root && !f.missing).map((f) => f.path);
  const moves = await invoke<[string, string | null][]>('follow_folders', { paths: watched }).catch(() => []);
  for (const [old, now] of moves) {
    const f = workspace.folderAt(old);
    if (!f) continue;
    if (!now) { f.missing = true; continue; }
    f.path = now;
    f.name = nameOf(now);
    moveKey(t.tabs, old, now);
    moveKey(t.active, old, now);
    moveKey(folderActivity.assets, old, now);
    moveKey(workspace.extraIcons, old, now);
    if (workspace.current === old) workspace.current = now;
  }
  for (const f of workspace.folders.filter((x) => x.missing && !x.root && !t.tabs[x.path]?.length)) {
    await invoke('hide_folder', { path: f.path }).catch(() => {});
    workspace.folders = workspace.folders.filter((x) => x !== f);
    leaveFolder(f.path);
  }
}

export async function busyIn(id: string) {
  const t = sessionTabs;
  if (t.logs[id] || t.readers[id]) return null;
  const b = await invoke<Busy | null>('tab_busy', { id }).catch(() => null);
  const screen = terms[id]?.text(12) ?? '';
  if (!b || !working({ agent: b.agent, quiet: Date.now() - (t.sess[id]?.out ?? 0), waiting: asksForInput(screen) })) return null;
  return busyNote(b, screen, t.barTabs.indexOf(id));
}

export async function closeTab(id = sessionTabs.sid) {
  if (!id) return;
  if (notices.closeWarn?.id !== id) {
    const b = await busyIn(id);
    if (b) {
      notices.warnClose({ id, text: closeWarnText(b, Date.now()), last: b.last });
      return;
    }
  }
  notices.closeWarn = null;
  closeTabNow(id);
}

export function closeTabNow(id: string) {
  invoke('pty_close', { id });
  drop(id);
}

function drop(id: string) {
  const t = sessionTabs;
  const f = t.folderOf(id);
  delete commandPicks.picks[id];
  delete t.sess[id];
  delete t.logs[id];
  delete t.readers[id];
  delete t.names[id];
  delete agentPid[id];
  localStorage.removeItem(screenKey(id));
  if (!t.tabs[f]) return;
  const rest = t.detachTab(f, id);
  if (!rest.length) {
    const fo = workspace.folderAt(f);
    if (fo) fo.state = 'idle';
    if (workspace.current === f) {
      const next = t.order.find((x) => t.folderOf(x) !== f);
      if (next) return show(next);
    }
  }
  focusNow();
}

export function oncwd(id: string, cwd: string) {
  const t = sessionTabs;
  const from = t.folderOf(id);
  const to = projectAt(cwd, workspace.folders.filter((f) => !f.root && !f.missing && !f.transient).map((f) => f.path));
  if (!to || to === from) return;
  const looking = id === t.sid;
  t.detachTab(from, id);
  t.tabs[to] = [...(t.tabs[to] ?? []), id];
  invoke('move_tab', { id, folder: to }).catch(() => {});
  if (!looking) return void (t.active[to] ??= id);
  t.active[to] = id;
  select(to);
}

export function cycle(d: number) {
  const order = sessionTabs.order;
  if (!order.length) return;
  show(order[wrapIndex(order.indexOf(sessionTabs.sid), d, order.length)]);
}

export async function openFolder(path: string) {
  const f = workspace.folderAt(path);
  if (!f?.pinned && !f?.root) {
    const [icon, category] = await invoke<[string | null, string]>('add_folder', { path });
    if (f) f.pinned = true;
    else workspace.addFolderEntry(path, nameOf(path), icon, category, { pinned: true });
  }
  select(path);
}

export async function addFolder() {
  const path = await pick({ directory: true, defaultPath: workspace.projectRoots[0]?.path });
  if (typeof path === 'string') openFolder(slash(path));
}

export function pasteInto(folder: string, text: string | string[]) {
  const fresh = !sessionTabs.tabs[folder];
  select(folder);
  const id = sessionTabs.active[folder];
  commandPicks.picks[id] = [];
  setTimeout(() => { [text].flat().forEach((t) => terms[id]?.paste(t)); terms[id]?.focus(); }, fresh ? 800 : 30);
}

export async function dropFromOutside(dt: DataTransfer, folder: string) {
  const files = [...dt.files];
  // WebView2 keeps a dropped file's real path from the page; handing it the files lets Rume read them
  const webview = (window as { chrome?: { webview?: { postMessageWithAdditionalObjects?: (m: string, o: File[]) => void } } }).chrome?.webview;
  if (files.length) webview?.postMessageWithAdditionalObjects?.('rume-drop', files);
  const uris = dt.getData('text/uri-list');
  const text = dt.getData('text/plain');
  let paths = files.length || dt.types.includes('Files') ? await invoke<string[]>('dropped_paths').catch(() => []) : [];
  if (!paths.length) paths = await Promise.all(imageFiles(files).map(saveImage));
  const typed = droppedText(paths, uris, text);
  if (typed) pasteInto(folder, typed);
}

export function dropOnFolder(e: DragEvent, f: Folder) {
  e.preventDefault();
  const entry = droppedEntry(e.dataTransfer);
  if (entry) return pasteInto(f.path, entry);
  const from = workspace.dragFrom;
  if (from && from !== f.path) bringSession(from, f.path);
}

export function logTab(key: string, path: string, cmd: string, folder = workspace.current) {
  if (folder !== workspace.current) select(folder);
  const id = sessionTabs.sideTab(folder, key, cmd);
  sessionTabs.logs[id] = { path, title: cmd };
  sessionTabs.active[folder] = id;
}

export function openRunLog(run: { id: string; log: string; title: string }, folder?: string) {
  overlays.searching = false;
  invoke('history_opened', { id: run.id });
  logTab(run.id, run.log, run.title, folder);
}

export function openFile(path: string, folder?: string) {
  const f = folder ?? ownerOf(path, workspace.folders.map((x) => x.path)) ?? workspace.current;
  if (!f) return;
  const id = sessionTabs.sideTab(f, `file:${path}`, nameOf(path));
  sessionTabs.readers[id] = path;
  show(id);
}

export async function openPrinted(path: string) {
  const full = untilde(path);
  if ((await invoke<string | null>('read_file', { path: full }).catch(() => null)) != null) openFile(full);
}

export function expand(t: Task) {
  if (!t.log) return show(t.tab);
  logTab(`log${t.pid}`, t.log, t.name);
}

let stepped = 0;
export function stepFolder(d: number) {
  const list = workspace.list;
  if (overlays.settingsOpen || overlays.searching || !list.length || Date.now() - stepped < 150) return;
  stepped = Date.now();
  if (!workspace.navHover) workspace.hold(1500);
  const i = list.findIndex((f) => f.path === workspace.current);
  const next = i < 0 ? (d > 0 ? 0 : list.length - 1) : clampIndex(i + d, list.length);
  select(list[next].path);
}

export async function editTheme() {
  const themes = appearance.themes;
  appearance.themeOpen = false;
  if (BUILT_IN.includes(themes.current)) await appearance.copyTheme(themes.current);
  if (!workspace.folders.some((f) => f.path === themes.dir)) workspace.addFolderEntry(themes.dir, 'themes', null, 'notes', { transient: true });
  select(themes.dir);
  typeInto(themes.dir, `${workspace.harness}\r`, 800);
}

function openHere(f: Folder) {
  select(f.path);
  if (sessionTabs.tabs[f.path]?.length) newTab();
}

// Windows draws native menus in its own light style, so Rume draws its menus itself there
export async function folderMenu(e: MouseEvent, f: Folder) {
  e.preventDefault();
  if (os.pc) {
    return overlays.openCtx(e, [
      { label: 'open', action: () => select(f.path) },
      { label: 'new tab here', action: () => openHere(f) },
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
      { id: 'tab', text: 'New Tab Here', action: () => openHere(f) },
      await PredefinedMenuItem.new({ item: 'Separator' }),
      { id: 'reveal', text: `Show in ${os.files}`, accelerator: os.keys.reveal, action: () => revealItemInDir(f.path) },
      { id: 'copy', text: 'Copy Path', action: () => copyText(f.path) },
      await PredefinedMenuItem.new({ item: 'Separator' }),
      { id: 'hide', text: 'Remove from Sidebar', accelerator: os.keys.hide_folder, enabled: f.name !== '~', action: () => hideFolder(f.path) },
    ],
  });
  menu.popup();
}

export async function restoreTabs() {
  const t = sessionTabs;
  let k: Kept | null = null;
  try { k = JSON.parse(localStorage.getItem(KEPT_TABS) ?? 'null'); } catch { return false; }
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
    if (!workspace.folders.some((x) => x.path === f && !x.missing)) continue;
    t.tabs[f] = ids;
    t.active[f] = ids.includes(k.active?.[f]) ? k.active[f] : ids[0];
    for (const id of ids) {
      if (k.titles?.[id]) t.titles[id] = k.titles[id];
      if (k.last?.[id]) t.sess[id] = { last: k.last[id], at: 0, out: 0, state: 'idle', done: true };
    }
  }
  t.combinedOrder = k.combined ?? [];
  if (!k.current || !t.tabs[k.current]) return false;
  select(k.current);
  return true;
}
