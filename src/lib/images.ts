import { invoke } from '@tauri-apps/api/core';

export const imageFiles = (files: Iterable<File>) => [...files].filter((f) => f.type.startsWith('image/'));

export const saveImage = async (file: File) =>
  invoke<string>('save_image', { bytes: [...new Uint8Array(await file.arrayBuffer())], ext: file.type.split('/')[1] ?? 'png' });
