import { invoke } from '@tauri-apps/api/core';
import * as p from './platform';
import * as paths from './paths';

// win: Windows paths and shells. pc: Windows or Linux, which share Ctrl shortcuts, Rume's own window controls and menus.
type Platform = { win: boolean; pc: boolean; home: string; machine: string; files: string; shell: string; keys: Record<string, string>; controls: boolean; git_help: [string, string] };

const ua = navigator.userAgent;
const win = ua.includes('Windows');
const pc = win || /Linux|X11/.test(ua);
export const os = $state<Platform>({ win, pc, home: '', machine: pc ? 'PC' : 'Mac', files: 'Finder', shell: 'zsh', keys: {}, controls: pc, git_help: ['', ''] });

invoke<Platform>('platform').then((v) => Object.assign(os, v)).catch(() => {});

export const keyOf = (id: string) => p.keyLabel(os.pc, os.keys[id] ?? '');
export const digitKey = (i: number) => (i < 9 ? keyOf(`tab_${i + 1}`) : '');
export const keyLabel = (accel: string) => p.keyLabel(os.pc, accel);
export const caps = (label: string) => p.caps(os.pc, label);
export const isKeyLabel = (text: string) => p.isKeyLabel(os.pc, text);
export const keyFor = (e: KeyboardEvent) => (os.pc ? p.keyFor(os.keys, e) : undefined);
export const mod = (e: KeyboardEvent | MouseEvent) => (os.pc ? e.ctrlKey : e.metaKey);
export const slash = (path: string) => (os.win ? paths.slash(path) : path);
export const tilde = (path: string) => paths.tilde(os.home, path);
export const untilde = (path: string) => paths.untilde(os.home, path);
export const promptLabel = (cwd: string, folder: string) => paths.promptLabel(cwd, folder, os.home);
