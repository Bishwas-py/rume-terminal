import { getContext, setContext } from 'svelte';
import { openLink } from '$lib/links';
import { kindOf } from './kinds';
import type { Kind, Value } from './view';

export type Actions = { open: (path: string) => void; run: (cmd: string) => void };
type Act = (v: Value, a: Actions & { copy: (text: string) => void }) => void;

const KEY = Symbol('view actions');
export const giveActions = (a: Actions) => setContext(KEY, a);
export const takeActions = () => getContext<Actions | undefined>(KEY);

const where = (v: Value) => v.target ?? v.text;
const open: Act = (v, a) => a.open(where(v));
const copyOrRemote: Act = (v, a) => (v.target && kindOf(v.target) === 'url' ? openLink(v.target) : a.copy(v.text));

export const CLICK: Partial<Record<Kind, Act>> = {
  folder: open,
  file: open,
  url: (v) => openLink(where(v)),
  ref: copyOrRemote,
  commit: copyOrRemote,
  branch: copyOrRemote,
  command: (v, a) => a.run(where(v)),
};

export const copies = (v: Value) => CLICK[v.kind] === copyOrRemote && !(v.target && kindOf(v.target) === 'url');
