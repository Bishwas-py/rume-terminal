import { openUrl } from '@tauri-apps/plugin-opener';

export const openLink = (url: string) => openUrl(url).catch(() => {});
