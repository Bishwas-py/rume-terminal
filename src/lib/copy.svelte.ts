import { invoke } from '@tauri-apps/api/core';

export const copyText = (text: string) => invoke<void>('copy_text', { text });
export const pasteText = () => invoke<string>('paste_text');

export function copier() {
  let last = $state('');
  return {
    is: (t: string) => last === t,
    copy(t: string) {
      copyText(t);
      last = t;
      setTimeout(() => last === t && (last = ''), 1200);
    },
  };
}
