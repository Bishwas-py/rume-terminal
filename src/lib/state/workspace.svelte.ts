import { os } from '$lib/os.svelte';

export type Folder = { path: string; name: string; last: string; at: number; icon: string | null; category: string; harness: string; root: boolean; said: string | null; pinned?: boolean; transient?: boolean; missing?: boolean; state?: 'running' | 'waiting' | 'idle'; out?: number };

export const moveMs = matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 220;

class Workspace {
  folders = $state<Folder[]>([]);
  current = $state('');
  harness = $state('');
  extraIcons = $state<Record<string, string | null>>({});
  followed = $state<[string, string][]>([]);
  held = $state<string[]>([]);
  dragFrom = $state('');
  navHover = false;
  holdTimer: ReturnType<typeof setTimeout> | undefined;
  roots = $derived(this.folders.filter((f) => f.root));
  projectRoots = $derived(this.roots.filter((r) => r.name !== '~'));
  sorted = $derived(
    this.folders.filter((f) => f.pinned && !f.root && !f.transient).sort((a, b) => Number(b.state === 'waiting') - Number(a.state === 'waiting') || b.at - a.at),
  );
  list = $derived(
    this.held.length ? [...this.held.flatMap((p) => this.sorted.filter((f) => f.path === p)), ...this.sorted.filter((f) => !this.held.includes(f.path))] : this.sorted,
  );
  cur = $derived(this.folders.find((f) => f.path === this.current));
  icons = $derived({ ...this.extraIcons, ...Object.fromEntries(this.folders.map((f) => [f.path, f.icon])) });

  folderAt = (path: string) => this.folders.find((f) => f.path === path);

  hold = (ms = 0) => {
    clearTimeout(this.holdTimer);
    if (!this.held.length) this.held = this.sorted.map((f) => f.path);
    if (ms) this.holdTimer = setTimeout(() => (this.held = []), ms);
  };

  addFolderEntry(path: string, name: string, icon: string | null, category: string, extra: Partial<Folder>) {
    this.folders.push({ path, name, last: '', at: Date.now(), icon, category, harness: os.shell, root: false, said: null, ...extra });
  }
}

export const workspace = new Workspace();
