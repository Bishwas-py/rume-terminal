import type { TermApi } from '$lib/terminal-text';

export const terms: Record<string, TermApi> = {};
export const startWith: Record<string, string> = {};
export const agentPid: Record<string, number> = {};
export const heard: Record<string, number> = {};

export function register(id: string, api: TermApi | null) {
  if (api) terms[id] = api;
  else delete terms[id];
}
