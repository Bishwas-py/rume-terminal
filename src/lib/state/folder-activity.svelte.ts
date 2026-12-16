import { invoke } from '@tauri-apps/api/core';
import type { Asset } from '$lib/assets';
import { workspace } from './workspace.svelte';
import { sessionTabs } from './session-tabs.svelte';
import { panels } from './panels.svelte';
import { appearance } from './appearance.svelte';

export type Task = { pid: number; cmd: string; name: string; secs: number; ports: number[]; log: string | null; tab: string; by: string };

class FolderActivity {
  assets = $state<Record<string, Asset[]>>({});
  commands = $state<Record<string, { cmd: string; at: number }[]>>({});
  tasks = $state<{ folder: string; list: Task[] }>({ folder: '', list: [] });
  selPath = $state('');
  tab = $state<'files' | 'task'>('files');
  curAssets = $derived(this.assets[workspace.current] ?? []);
  curTasks = $derived(this.tasks.folder === workspace.current ? this.tasks.list : []);

  pollTasks = () => {
    const folder = workspace.current;
    if (!folder || !panels.asideOn) return;
    invoke<Task[]>('folder_tasks', { folder, ai: appearance.agent ?? '' }).then((list) => { if (folder === workspace.current) this.tasks = { folder, list }; }).catch(() => {});
  };

  ran(folder: string, cmd: string) {
    this.commands[folder] ??= [];
    this.commands[folder].unshift({ cmd, at: Date.now() });
  }
}

export const folderActivity = new FolderActivity();

export function startAssetLoading() {
  $effect(() => {
    const t = sessionTabs;
    const [id, folder, turn] = [t.sid, workspace.current, t.sess[t.sid]?.state];
    if (!id || !folder || turn === 'running') return;
    invoke<Asset[]>('session_assets', { id }).then((list) => { if (t.sid === id) folderActivity.assets[folder] = list; }, () => {});
  });
}
