import { invoke } from '@tauri-apps/api/core';
import * as p from './platform';

type Platform = { win: boolean; home: string; machine: string; files: string; shell: string; keys: Record<string, string>; controls: boolean; git_help: [string, string] };

const win = navigator.userAgent.includes('Windows');
export const os = $state<Platform>({ win, home: '', machine: 'Mac', files: 'Finder', shell: 'zsh', keys: {}, controls: win, git_help: ['', ''] });

invoke<Platform>('platform').then((v) => Object.assign(os, v)).catch(() => {});

export const keyOf = (id: string) => p.keyLabel(os.win, os.keys[id] ?? '');
export const keyLabel = (accel: string) => p.keyLabel(os.win, accel);
export const caps = (label: string) => p.caps(os.win, label);
export const isKeyLabel = (text: string) => p.isKeyLabel(os.win, text);
export const keyFor = (e: KeyboardEvent) => (os.win ? p.keyFor(os.keys, e) : undefined);
export const mod = (e: KeyboardEvent | MouseEvent) => (os.win ? e.ctrlKey : e.metaKey);
export const slash = (path: string) => (os.win ? p.slash(path) : path);
export const tilde = (path: string) => p.tilde(os.home, path);
export const { base, isAbs, within } = p;
