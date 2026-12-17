import { invoke } from '@tauri-apps/api/core';
import { os } from '$lib/os.svelte';
import { wrapIndex } from '$lib/list-index';
import { asksForInput } from '$lib/ansi';
import type { Pick } from '$lib/terminal-text';
import { heard, startWith, terms } from './terminals';
import { workspace } from './workspace.svelte';
import { sessionTabs } from './session-tabs.svelte';
import { appearance } from './appearance.svelte';
import { commandPicks } from './picks.svelte';
import { folderActivity } from './folder-activity.svelte';
import { handoffKey } from './handoff.svelte';
import { stepFolder } from './navigation.svelte';

export function onopen(id: string, found: Pick[]) {
  if (startWith[id]) {
    invoke('pty_write', { id, data: startWith[id] });
    delete startWith[id];
    return;
  }
  commandPicks.picks[id] = appearance.settings.suggest_on_open ? found : [];
  commandPicks.pickAt = 0;
  setTimeout(commandPicks.placePicks, 350);
}

export function onprompt(id: string) {
  const t = sessionTabs;
  const s = t.sess[id];
  if (s) { s.done = true; s.state = 'idle'; }
  delete t.chats[id];
  t.readNames();
  const f = workspace.folderAt(t.folderOf(id));
  if (f && !(t.tabs[f.path] ?? []).some((x) => t.sess[x] && !t.sess[x].done)) {
    f.harness = os.shell;
    if (f.state === 'running') f.state = 'idle';
  }
  if (id === t.sid && commandPicks.picks[id]?.length) commandPicks.placePicks();
}

export function onsize(id: string, cols: number, rows: number) {
  sessionTabs.sizes[id] = [cols, rows];
  if (id === sessionTabs.sid && commandPicks.picks[id]?.length) requestAnimationFrame(commandPicks.placePicks);
}

export const stepsFolders = (e: KeyboardEvent) => e.metaKey && !e.altKey && !e.ctrlKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown');
export const folderStep = (e: KeyboardEvent) => (e.key === 'ArrowUp' ? -1 : 1);

const OWN = ['ArrowUp', 'ArrowDown', 'Enter', 'Escape'];
let eatEnter = false;
export function intercept(id: string, e: KeyboardEvent) {
  const cp = commandPicks;
  if (handoffKey(e)) return true;
  if (stepsFolders(e)) {
    e.preventDefault();
    if (e.type === 'keydown') stepFolder(folderStep(e));
    return true;
  }
  if (eatEnter && e.key === 'Enter') {
    if (e.type === 'keyup') eatEnter = false;
    return true;
  }
  const p = cp.picks[id];
  if (!terms[id]?.atShell()) {
    if (p?.length) cp.picks[id] = [];
    return false;
  }
  const open = (e.ctrlKey && e.code === 'Space') || (!p?.length && e.key === 'ArrowDown' && !e.altKey && !e.metaKey && terms[id]?.atPrompt());
  if (open) {
    if (e.type === 'keydown') cp.suggestNow(id);
    return true;
  }
  if (!p?.length || ['Shift', 'Meta', 'Control', 'Alt', 'CapsLock'].includes(e.key) || e.metaKey) return false;
  if (e.type !== 'keydown') return OWN.includes(e.key);
  if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
    cp.pickAt = wrapIndex(cp.pickAt, e.key === 'ArrowUp' ? -1 : 1, p.length);
    return true;
  }
  if (e.key === 'Enter') {
    cp.putPick(id, (p[cp.pickAt] ?? p[0]).cmd);
    eatEnter = true;
    return true;
  }
  if (e.key === 'Escape') { cp.picks[id] = []; return true; }
  cp.picks[id] = [];
  return false;
}

// Acks for parsed output, sent together: one call per ~frame instead of one per batch, except when enough
// has piled up that the reader might be about to wait for room (the Rust side pauses above 384 KB unparsed).
const unacked: Record<string, number> = {};
let ackTimer: ReturnType<typeof setTimeout> | undefined;
function flushAcks() {
  ackTimer = undefined;
  for (const [id, bytes] of Object.entries(unacked)) invoke('pty_parsed', { id, bytes }).catch(() => {});
  for (const id in unacked) delete unacked[id];
}
function ack(id: string, bytes: number) {
  unacked[id] = (unacked[id] ?? 0) + bytes;
  if (unacked[id] >= 64 * 1024) flushAcks();
  else ackTimer ??= setTimeout(flushAcks, 16);
}

export function onPty(id: string, data: string, bytes: number) {
  const t = sessionTabs;
  const cp = commandPicks;
  const now = Date.now();
  heard[id] = now;
  const parsed = () => ack(id, bytes);
  if (!terms[id]) parsed();
  terms[id]?.write(data, () => {
    parsed();
    if (!cp.picks[id]?.length) return;
    if (terms[id]?.atShell() && !terms[id]?.atPrompt()) cp.picks[id] = [];
    else if (id === t.sid) cp.placePicks();
  });
  const f = workspace.folderAt(t.folderOf(id));
  if (!f) return;
  // .out is reactive and only compared against seconds-long quiet times; writing it on every batch
  // re-ran the sidebar and tab bar up to 60 times a second while a program animated
  if (!f.out || now - f.out > 200) f.out = now;
  const cmds = folderActivity.commands[f.path];
  const s = t.sess[id];
  if (asksForInput(data)) {
    f.state = f.path === workspace.current ? 'idle' : 'waiting';
    if (s) s.state = id === t.sid ? 'idle' : 'waiting';
  } else {
    if (f.state !== 'waiting' && cmds?.[0] && now - cmds[0].at < 60000 && s && !s.done) f.state = 'running';
    if (s && !s.done && s.state !== 'waiting' && now - s.at < 60000) s.state = 'running';
  }
  if (s && now - s.out > 200) s.out = now;
}

export function onCommand(id: string, cmd: string) {
  const t = sessionTabs;
  const folder = t.folderOf(id);
  folderActivity.ran(folder, cmd);
  commandPicks.picks[id] = [];
  t.sess[id] = { last: cmd, at: Date.now(), out: Date.now(), state: 'running' };
  const f = workspace.folderAt(folder);
  if (f) { f.last = cmd; f.at = Date.now(); f.state = 'running'; f.harness = cmd.split(' ')[0]; }
  setTimeout(t.readNames, 400);
}
