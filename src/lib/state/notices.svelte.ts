import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { isPermissionGranted, requestPermission, sendNotification } from '@tauri-apps/plugin-notification';
import { base as nameOf } from '$lib/paths';
import { quitWarnText } from '$lib/busy';
import { notificationFor, type Notice } from '$lib/notice-text';
import { snapshot } from '$lib/restore';
import type { Later } from '$lib/search-scopes';
import { terms } from './terminals';
import { workspace } from './workspace.svelte';
import { overlays } from './overlays.svelte';
import { requests } from './requests.svelte';
import { expiring } from '$lib/timers';
import { busyIn, openFolder, openRunLog, select } from './navigation.svelte';

type CloseWarn = { id: string; text: string; last: string };

class Notices {
  notice = $state<Notice | null>(null);
  closeWarn = $state<CloseWarn | null>(null);
  quitWarn = $state<string | null>(null);
  waiting: Notice | null = null;
  show = expiring<Notice>((v) => (this.notice = v), 10000);
  warnClose = expiring<CloseWarn>((v) => (this.closeWarn = v), 8000);
  warnQuit = expiring<string>((v) => (this.quitWarn = v), 3000);
}

export const notices = new Notices();

export function openNotice(n: Notice) {
  notices.notice = null;
  if (n.kind === 'open') return void openFolder(n.path);
  if (n.kind === 'ready') {
    if (n.later.folder !== workspace.current) select(n.later.folder);
    return void overlays.openSearch('command', n.later.request, n.later);
  }
  openRunLog(n.run, n.run.folder);
}

export async function tell(n: Notice) {
  if (await getCurrentWindow().isFocused()) {
    if (n.kind === 'ready') return openNotice(n);
    notices.show(n);
    return;
  }
  notices.waiting = n;
  let ok = await isPermissionGranted();
  if (!ok) ok = (await requestPermission()) === 'granted';
  if (!ok) return;
  sendNotification(notificationFor(n));
}

export const readyLater = (later: Later) => tell({ kind: 'ready', later });

export function openWaiting() {
  if (!notices.waiting) return;
  openNotice(notices.waiting);
  notices.waiting = null;
}

const bye = () => {
  dispatchEvent(new Event('pagehide'));
  return invoke('quit_now', { page: snapshot(localStorage) });
};

export async function quit() {
  if (notices.quitWarn) return bye();
  const runs = await invoke<{ cmd: string; folder: string }[]>('running_commands').catch(() => []);
  const busy = [
    ...(await Promise.all(Object.keys(terms).map(busyIn))).filter((b) => b !== null).map((b) => `${b.name}${b.tab}`),
    ...runs.map((r) => `${r.cmd} in ${nameOf(r.folder)}`),
    ...requests.thinking.map((t) => `"${t.request}" in ${nameOf(t.folder)}`),
  ];
  if (!busy.length) return bye();
  notices.warnQuit(quitWarnText(busy));
}
