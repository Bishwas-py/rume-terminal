import { invoke } from '@tauri-apps/api/core';
import { picksTop } from '$lib/placement';
import type { Pick } from '$lib/terminal-text';
import { terms } from './terminals';
import { sessionTabs } from './session-tabs.svelte';

class CommandPicks {
  picks = $state<Record<string, Pick[]>>({});
  pickAt = $state(0);
  pickTop = $state<number | null>(null);
  rowH = $state(16);
  screenH = $state(0);
  curPicks = $derived(this.picks[sessionTabs.sid] ?? []);

  placePicks = () => {
    setTimeout(() => {
      const sid = sessionTabs.sid;
      const c = terms[sid]?.cursorRow();
      if (!c) return (this.pickTop = null);
      this.rowH = c.height;
      this.pickTop = picksTop({ atPrompt: !!terms[sid]?.atPrompt(), top: c.top, height: c.height, count: this.curPicks.length, screenH: this.screenH });
    });
  };

  putPick = (id: string, cmd: string) => {
    this.picks[id] = [];
    invoke('pty_write', { id, data: cmd });
    terms[id]?.focus();
  };

  suggestNow = async (id = sessionTabs.sid) => {
    if (!id || !terms[id]?.atPrompt()) return;
    this.picks[id] = await invoke<Pick[]>('suggest_now', { id });
    this.pickAt = 0;
    this.placePicks();
  };
}

export const commandPicks = new CommandPicks();
