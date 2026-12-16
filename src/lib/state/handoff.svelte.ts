import { invoke } from '@tauri-apps/api/core';
import { clampIndex } from '$lib/list-index';
import { handoffText, pathText } from '$lib/agent-reply';
import { scrollIntoViewSoon } from '$lib/app-events';
import { sessionTabs } from './session-tabs.svelte';
import { select, typeInto } from './navigation.svelte';

type Choice = { key: string; name: string; at: number; file: string };
const HANDOFF_KEYS = ['ArrowUp', 'ArrowDown', 'Enter', 'Escape'];

class Handoff {
  link = $state<{ from: string; to: string; on: string } | null>(null);
  choices = $state<Choice[] | null>(null);
  chosen = $state('');
}

export const handoff = new Handoff();

export function startHandoffReset() {
  $effect(() => {
    if (handoff.link && sessionTabs.sid !== handoff.link.on) handoff.link = null;
  });
}

export function handoffKey(e: KeyboardEvent) {
  const h = handoff;
  if (!h.link || e.metaKey || e.ctrlKey || !HANDOFF_KEYS.includes(e.key)) return false;
  e.preventDefault();
  if (e.type !== 'keydown') return true;
  if (e.key === 'Escape') h.link = null;
  else if (e.key === 'Enter') handOver();
  else if (h.choices?.length) {
    const i = h.choices.findIndex((c) => c.key === h.chosen);
    h.chosen = h.choices[clampIndex(i + (e.key === 'ArrowUp' ? -1 : 1), h.choices.length)].key;
    scrollIntoViewSoon('.sessions .on');
  }
  return true;
}

export async function bringSession(from: string, to: string) {
  const h = handoff;
  if (!(await invoke<string | null>('agent_in_tab', { id: sessionTabs.active[to] ?? to }).catch(() => null))) {
    select(to);
    return void typeInto(to, pathText(from), 200);
  }
  h.link = { from, to, on: sessionTabs.sid };
  h.choices = null;
  const saved = await invoke<{ file: string; name: string; at: number }[]>('folder_sessions', { folder: from }).catch(() => []);
  if (h.link?.from !== from) return;
  h.choices = [...saved.map((s) => ({ key: s.file, ...s })), { key: 'path', name: from, at: 0, file: from }];
  h.chosen = h.choices[0]?.key ?? '';
}

export function handOver() {
  const h = handoff;
  const pick = h.choices?.find((c) => c.key === h.chosen);
  if (!h.link || !pick) return;
  const { from, to } = h.link;
  h.link = null;
  select(to);
  typeInto(to, handoffText(pick, from), 200);
}
