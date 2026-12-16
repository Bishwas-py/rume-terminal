import { invoke } from '@tauri-apps/api/core';
import { os, tilde } from '$lib/os.svelte';
import { parentOf } from '$lib/paths';
import { wrapIndex } from '$lib/list-index';
import { menuAt } from '$lib/placement';
import { findInFile } from '$lib/app-events';
import type { Item, Later } from '$lib/search-scopes';
import { terms } from './terminals';
import { workspace } from './workspace.svelte';
import { sessionTabs } from './session-tabs.svelte';
import { folderActivity } from './folder-activity.svelte';

export const SPIN = '⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏';

export type CtxItem = { label: string; keys?: string; disabled?: boolean; action: () => void } | 'sep';

class Overlays {
  searching = $state(false);
  scopeAt = $state<string | undefined>();
  seedQuery = $state('');
  planAt = $state<Later | null>(null);
  projects = $state<Item[]>([]);
  finding = $state(false);
  findQ = $state('');
  preview = $state<string | null>(null);
  settingsOpen = $state(false);
  tip = $state<{ text: string; x: number; y: number } | null>(null);
  ctx = $state<{ x: number; y: number; items: CtxItem[] } | null>(null);
  ctxEl = $state<HTMLDivElement>();
  indexing = $state<{ label: string; detail: string }[] | null>(null);
  spin = $state(0);
  searchExtra = $derived<Item[]>([
    ...this.projects,
    ...Object.values(folderActivity.assets).flat().map((a) => ({ kind: 'file', title: a.name, sub: a.by, folder: a.folder, path: a.path })),
  ]);

  openSearch = async (scope?: string, query = '', plan: Later | null = null) => {
    this.scopeAt = scope;
    this.seedQuery = query;
    this.planAt = plan;
    this.searching = true;
    const listed = await invoke<{ path: string; name: string; at: number; icon: string | null }[]>('projects', {
      roots: workspace.roots.map((r) => r.path),
      known: workspace.folders.filter((f) => !f.root && !f.transient).map((f) => f.path),
    }).catch(() => []);
    for (const p of listed) workspace.extraIcons[p.path] ??= p.icon;
    this.projects = listed.map((p) => ({ kind: 'project', title: p.name, sub: tilde(parentOf(p.path, p.name)), folder: p.path }));
    if (os.home) this.projects.push({ kind: 'project', title: '~', sub: 'home', folder: os.home });
  };

  findNext = (back = false) => {
    if (!this.findQ) return void (this.finding = true);
    const sid = sessionTabs.sid;
    if (sessionTabs.readers[sid]) findInFile(this.findQ, back);
    else terms[sid]?.find(this.findQ, back);
  };

  closeAndFocus(close: () => void) {
    close();
    terms[sessionTabs.sid]?.focus();
  }

  openCtx(e: MouseEvent, items: CtxItem[]) {
    this.ctx = { x: e.clientX, y: e.clientY, items };
    requestAnimationFrame(() => {
      if (!this.ctx || !this.ctxEl) return;
      const { x, y } = menuAt(this.ctx.x, this.ctx.y, this.ctxEl.getBoundingClientRect(), { width: innerWidth, height: innerHeight });
      this.ctx.x = x;
      this.ctx.y = y;
      this.ctxEl.querySelector<HTMLButtonElement>('button:not(:disabled)')?.focus();
    });
  }

  ctxKey = (e: KeyboardEvent) => {
    if (e.key === 'Escape') { e.preventDefault(); this.ctx = null; return; }
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const all = [...(this.ctxEl?.querySelectorAll<HTMLButtonElement>('button:not(:disabled)') ?? [])];
    const i = all.indexOf(document.activeElement as HTMLButtonElement);
    all[wrapIndex(i, e.key === 'ArrowDown' ? 1 : -1, all.length)]?.focus();
  };
}

export const overlays = new Overlays();
