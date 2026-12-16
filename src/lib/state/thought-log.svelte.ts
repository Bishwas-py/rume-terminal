import { invoke } from '@tauri-apps/api/core';
import { dayLabel } from '$lib/format';
import type { Entry } from '$lib/thoughts';
import { terms } from './terminals';
import { clock } from './clock.svelte';
import { workspace } from './workspace.svelte';
import { sessionTabs } from './session-tabs.svelte';

class ThoughtLog {
  log = $state<Entry[]>([]);
  blank = $state(true);
  composer = $state<HTMLDivElement>();
  days = $derived(Object.entries(Object.groupBy(this.log, (e) => dayLabel(e.at, clock.now))));

  save() {
    invoke('save_log', { log: $state.snapshot(this.log) }).catch(() => {});
  }

  keep(text: string, images: string[] = []) {
    if (!text.trim() && !images.length) return;
    this.log.unshift({ text: text.trim(), folder: workspace.current, at: Date.now(), ...(images.length ? { images } : {}) });
    this.save();
  }

  keepSelection = () => {
    const s = terms[sessionTabs.sid]?.selection();
    if (s) this.keep(s);
    else this.composer?.focus();
  };

  forget(e: Entry) {
    this.log.splice(this.log.indexOf(e), 1);
    this.save();
  }
}

export const thoughtLog = new ThoughtLog();
