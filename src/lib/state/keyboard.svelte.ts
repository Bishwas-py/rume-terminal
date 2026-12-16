import { invoke } from '@tauri-apps/api/core';
import { revealItemInDir } from '@tauri-apps/plugin-opener';
import { copyText, pasteText } from '$lib/copy.svelte';
import { inField } from '$lib/platform';
import { selectAllIn } from '$lib/editor';
import { pickDigit } from '$lib/app-events';
import { terms } from './terminals';
import { workspace } from './workspace.svelte';
import { sessionTabs } from './session-tabs.svelte';
import { panels } from './panels.svelte';
import { appearance } from './appearance.svelte';
import { commandPicks } from './picks.svelte';
import { thoughtLog } from './thought-log.svelte';
import { overlays } from './overlays.svelte';
import { handoff, handoffKey } from './handoff.svelte';
import { quit } from './notices.svelte';
import { addFolder, closeTab, cycle, hideFolder, newTab, show, stepFolder } from './navigation.svelte';
import { folderStep, stepsFolders } from './terminal-events.svelte';

const term = () => terms[sessionTabs.sid];

const MENU: Record<string, () => unknown> = {
  quit,
  prev_folder: () => stepFolder(-1),
  next_folder: () => stepFolder(1),
  new_tab: newTab,
  close_tab: () => closeTab(),
  browse: () => overlays.openSearch('project'),
  open_folder: addFolder,
  interrupt: () => invoke('pty_write', { id: sessionTabs.sid, data: '\x03' }),
  select_all: () => (document.activeElement?.closest('.term') ? term()?.selectAll() : selectAllIn(document.activeElement) || document.execCommand('selectAll')),
  find: () => (overlays.finding = true),
  find_sel: () => { const s = term()?.selection(); if (s) { overlays.findQ = s; overlays.finding = true; } },
  keep: thoughtLog.keepSelection,
  clear: () => term()?.clear(),
  search: () => (overlays.searching ? (overlays.searching = false) : overlays.openSearch()),
  suggest: () => commandPicks.suggestNow(),
  toggle_nav: () => panels.toggle('nav'),
  toggle_aside: () => panels.toggle('aside'),
  bigger: () => appearance.zoom(1),
  smaller: () => appearance.zoom(-1),
  actual: () => appearance.zoom(0),
  top: () => term()?.scroll('top'),
  bottom: () => term()?.scroll('bottom'),
  page_up: () => term()?.scroll('up'),
  page_down: () => term()?.scroll('down'),
  next_tab: () => cycle(1),
  prev_tab: () => cycle(-1),
  themes: () => (appearance.themeOpen = !appearance.themeOpen),
  settings: () => (overlays.settingsOpen = !overlays.settingsOpen),
  reveal: () => workspace.current && revealItemInDir(workspace.current),
  hide_folder: () => hideFolder(),
  copy: () => copyText(term()?.selection() ?? ''),
  paste: async () => term()?.paste(await pasteText()),
};

export function menuAction(id: string) {
  const t = id.match(/^tab_(\d)$/);
  if (t && (overlays.settingsOpen || overlays.searching)) pickDigit(+t[1]);
  else if (t) { const tab = sessionTabs.barTabs[+t[1] - 1]; if (tab) show(tab); }
  else MENU[id]?.();
}

export function keys(e: KeyboardEvent) {
  if (handoff.link && !e.defaultPrevented && handoffKey(e)) return;
  const field = inField(e.target);
  if (stepsFolders(e) && !field) {
    e.preventDefault();
    stepFolder(folderStep(e));
  }
  else if (e.ctrlKey && e.key === 'Tab') { e.preventDefault(); cycle(e.shiftKey ? -1 : 1); }
  else if (e.key === 'Escape') { overlays.preview = null; overlays.searching = false; overlays.finding = false; handoff.link = null; appearance.themeOpen = false; overlays.settingsOpen = false; }
}
