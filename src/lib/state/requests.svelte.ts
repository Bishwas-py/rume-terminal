import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { copyText } from '$lib/copy.svelte';
import { base as nameOf } from '$lib/paths';
import { newTabId } from '$lib/tab-order';
import { agentCommand, requestKey } from '$lib/agent-reply';
import { seenLinks } from '$lib/view/shape';
import type { Did, Item, Thinking } from '$lib/search-scopes';
import { agentPid, startWith, terms } from './terminals';
import { workspace } from './workspace.svelte';
import { sessionTabs } from './session-tabs.svelte';
import { appearance } from './appearance.svelte';
import { folderActivity } from './folder-activity.svelte';
import { overlays } from './overlays.svelte';
import { tell } from './notices.svelte';
import { openFile, openFolder, pasteInto, show } from './navigation.svelte';

type Act = { kind: 'run'; value: { cmd: string; risky: boolean } } | { kind: 'open'; value: string } | { kind: 'move'; value: string } | { kind: 'ask'; value: string } | { kind: 'copy' } | { kind: 'clip'; value: string };
type Understood = { id: string; act: Act | null; unsure: { id: string; say: string }[] };

class Requests {
  thinking = $state<Thinking[]>([]);
}

export const requests = new Requests();

const onScreen = () => seenLinks(terms[sessionTabs.sid]?.text(400) ?? '');
const requestContext = (request: string) => ({ request, folder: workspace.current, projects: overlays.projects.map((p) => p.folder), seen: onScreen() });

async function openedFolder(path: string) {
  overlays.searching = false;
  await openFolder(path);
  return { done: `opened ${nameOf(path)}` };
}

export async function runCommand(request: string): Promise<Did> {
  const folder = workspace.current;
  const key = requestKey(folder, request);
  const same = requests.thinking.find((t) => t.key === key);
  if (same) return { say: `already working on "${same.request}" here, not started twice` };
  requests.thinking.push({ key, request, folder, at: Date.now() });
  try { return await workOut(request); } finally { requests.thinking = requests.thinking.filter((t) => t.key !== key); }
}

async function workOut(request: string): Promise<Did> {
  const roots = workspace.roots;
  const root = roots.find((r) => r.name !== '~')?.path ?? roots[0]?.path ?? '';
  const path = await invoke<string | null>('clone_repo', { text: request, root }).catch((e) => { throw new Error(`git clone failed: ${e}`); });
  if (path) return openedFolder(path);
  const u = await invoke<Understood>('understand', requestContext(request));
  const wordsNeeded = u.act?.kind === 'run' && u.act.value.cmd.includes('git commit');
  const answered = u.act?.kind === 'ask' && u.id.startsWith('git.');
  if (appearance.agent && !answered && (!u.act || u.act.kind === 'ask' || wordsNeeded)) return byAgent(request);
  return u.act ? doAct(u.act) : { unsure: u.unsure };
}

async function doAct(act: Act) {
  if (act.kind === 'open') return openedFolder(act.value);
  if (act.kind === 'move') {
    const from = sessionTabs.sid;
    const chat = await invoke<[string, string]>('carry_chat', { id: from, to: act.value }).catch((e) => ({ error: String(e) }));
    if (!Array.isArray(chat)) return { say: chat.error };
    overlays.searching = false;
    invoke('pty_write', { id: from, data: '/exit\r' });
    await runInNewTab(act.value, chat[1]);
    return { done: `moved this chat to ${nameOf(act.value)}` };
  }
  if (act.kind === 'clip') {
    const failed = await copyText(act.value).then(() => '', (e) => String(e));
    return failed ? { say: failed } : { done: `copied ${act.value}` };
  }
  if (act.kind === 'copy') {
    const lines = await invoke<number>('copy_last_block', { id: sessionTabs.sid }).catch((e) => ({ error: String(e) }));
    if (typeof lines !== 'number') return { say: lines.error };
    return { done: `copied ${lines} line${lines === 1 ? '' : 's'}` };
  }
  return act.kind === 'ask' ? { say: act.value } : act.value;
}

export function resumeSession(folder: string, _session: string, cmd: string, live: number | null, anyway: boolean) {
  const open = live ? Object.keys(agentPid).find((t) => agentPid[t] === live) : undefined;
  if (live && !open && !anyway) return false;
  overlays.searching = false;
  if (open) show(open);
  else runInNewTab(folder, cmd);
  return true;
}

export function runHere(cmd: string) {
  overlays.searching = false;
  runInNewTab(workspace.current, cmd);
}

async function runInNewTab(folder: string, cmd: string) {
  await openFolder(folder);
  const to = newTabId(folder);
  startWith[to] = `${cmd}\r`;
  sessionTabs.addTab(folder, to);
  return to;
}

export async function teachCommand(request: string, id: string) {
  const { folder, projects, seen } = requestContext(request);
  return doAct(await invoke<Act>('teach', { request, id, folder, projects, seen }));
}

async function byAgent(request: string) {
  const { folder, projects, seen } = requestContext(request);
  const [cmd, risky] = await invoke<[string, boolean]>('command_for', { request, folder, projects, seen, harness: workspace.harness });
  const { find, open } = agentCommand(cmd);
  if (find) return { find };
  if (open && !(overlays.searching && (await getCurrentWindow().isFocused()))) {
    tell({ kind: 'open', request, path: open });
    return { done: `ready to open ${nameOf(open)}, Rume asks first` };
  }
  if (open) return openedFolder(open);
  return { cmd, risky };
}

export async function pickResult(it: Item) {
  overlays.searching = false;
  if (it.kind === 'task' && it.folder) return pasteInto(it.folder, it.title);
  if (it.kind === 'file' && it.path && (await invoke<boolean>('is_folder', { path: it.path }).catch(() => false))) return openFolder(it.path);
  if (it.kind === 'project' || workspace.folders.some((f) => f.path === it.folder)) openFolder(it.folder);
  if (it.kind === 'file') {
    const a = (folderActivity.assets[it.folder] ?? []).find((x) => x.path === it.path);
    if (a) { folderActivity.selPath = a.path; folderActivity.tab = 'files'; }
    else if (it.path) openFile(it.path, it.folder);
  }
}
