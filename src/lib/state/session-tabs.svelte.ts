import { invoke } from '@tauri-apps/api/core';
import { folderOfTab, keepOrder, moved, newTabId, shortTitle } from '$lib/tab-order';
import { tabState } from '$lib/busy';
import { KEPT_TABS } from '$lib/storage';
import { agentPid, heard } from './terminals';
import { clock } from './clock.svelte';
import { workspace } from './workspace.svelte';
import { appearance } from './appearance.svelte';

export type Sess = { last: string; at: number; out: number; state: 'running' | 'waiting' | 'idle'; done?: boolean };
export type Kept = { current: string; tabs: Record<string, string[]>; active: Record<string, string>; titles: Record<string, string>; last: Record<string, string>; chats?: Record<string, string>; combined?: string[] };

class SessionTabs {
  tabs = $state<Record<string, string[]>>({});
  active = $state<Record<string, string>>({});
  titles = $state<Record<string, string>>({});
  sess = $state<Record<string, Sess>>({});
  sizes = $state<Record<string, [number, number]>>({});
  logs = $state<Record<string, { path: string; title: string }>>({});
  readers = $state<Record<string, string>>({});
  names = $state<Record<string, string>>({});
  busy = $state<Record<string, boolean>>({});
  chats = $state<Record<string, string>>({});
  combinedOrder = $state<string[]>([]);
  restored = $state(false);
  sid = $derived(this.active[workspace.current] ?? workspace.current);
  curTabs = $derived(this.tabs[workspace.current] ?? []);
  order = $derived([...workspace.roots, ...workspace.list].flatMap((f) => this.tabs[f.path] ?? []));
  barTabs = $derived(appearance.settings.combined_tabs ? keepOrder(this.combinedOrder, this.order) : this.curTabs);

  folderOf = (id: string) => Object.keys(this.tabs).find((f) => this.tabs[f].includes(id)) ?? folderOfTab(id);
  iconOf = (id: string) => workspace.folderAt(this.folderOf(id))?.icon;
  live = (id: string) => !this.logs[id] && !this.readers[id];

  reorderBar(from: number, to: number) {
    const next = moved(this.barTabs, from, to);
    if (appearance.settings.combined_tabs) this.combinedOrder = next;
    else this.tabs[workspace.current] = next;
  }

  sideTab(folder: string, key: string, title: string) {
    const id = newTabId(folder, key);
    if (!this.tabs[folder]?.includes(id)) this.tabs[folder] = [...(this.tabs[folder] ?? []), id];
    this.titles[id] = shortTitle(title);
    return id;
  }

  addTab(folder: string, id: string) {
    this.tabs[folder] = [...(this.tabs[folder] ?? []), id];
    this.active[folder] = id;
  }

  detachTab(folder: string, id: string) {
    const rest = (this.tabs[folder] ?? []).filter((x) => x !== id);
    if (rest.length) {
      this.tabs[folder] = rest;
      if (this.active[folder] === id) this.active[folder] = rest[rest.length - 1];
    } else {
      delete this.tabs[folder];
      delete this.active[folder];
    }
    return rest;
  }

  tellOf = (id: string) => tabState({ busy: !!this.busy[id], agent: !!agentPid[id], quiet: clock.now - (heard[id] ?? 0), waiting: this.sess[id]?.state === 'waiting' });

  readNames = async () => {
    const ids = Object.values(this.tabs).flat().filter(this.live);
    if (!ids.length) return;
    const got = await invoke<Record<string, { pid: number | null; name: string; session: string | null; busy: boolean }>>('tab_names', { ids, ai: appearance.agent ?? '' }).catch(() => ({}));
    for (const [id, r] of Object.entries(got)) {
      if (this.names[id] !== r.name) this.names[id] = r.name;
      if (this.busy[id] !== r.busy) this.busy[id] = r.busy;
      if (r.pid) agentPid[id] = r.pid;
      else delete agentPid[id];
      if (r.session) this.chats[id] = r.session;
      else if (!r.pid) delete this.chats[id];
    }
  };
}

export const sessionTabs = new SessionTabs();

export function startCombinedOrderSync() {
  $effect(() => {
    if (appearance.settings.combined_tabs && sessionTabs.barTabs.join() !== sessionTabs.combinedOrder.join()) sessionTabs.combinedOrder = sessionTabs.barTabs;
  });
}

export function startTabKeeping() {
  $effect(() => {
    const t = sessionTabs;
    if (!t.restored) return;
    const kept: Kept = {
      current: workspace.current,
      tabs: Object.fromEntries(Object.entries(t.tabs).map(([f, ids]) => [f, ids.filter(t.live)]).filter(([, ids]) => ids.length)),
      active: { ...t.active },
      titles: { ...t.titles },
      last: Object.fromEntries(Object.entries(t.sess).filter(([id]) => t.live(id)).map(([id, s]) => [id, s.last])),
      chats: { ...t.chats },
      combined: t.combinedOrder.filter(t.live),
    };
    localStorage.setItem(KEPT_TABS, JSON.stringify(kept));
  });
}
