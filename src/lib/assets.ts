import { convertFileSrc } from '@tauri-apps/api/core';

export type Asset = { folder: string; path: string; name: string; kind: string; size: number; at: number; by: string; poster?: string };
export const ASSET = 'text/x-rume-asset';

export const assetSrc = (path: string | null | undefined, version?: number) => (path ? convertFileSrc(path) + (version === undefined ? '' : `?v=${version}`) : '');
