// @ts-nocheck
import { expect, test } from 'bun:test';

globalThis.window = { __TAURI_INTERNALS__: { convertFileSrc: (p, protocol = 'asset') => `${protocol}://localhost/${encodeURIComponent(p)}` } };
const { assetSrc } = await import('./assets');

test('a file path becomes an asset url, with a version to skip stale caches', () => {
  expect(assetSrc('/p/a.png')).toBe('asset://localhost/%2Fp%2Fa.png');
  expect(assetSrc('/p/a.png', 7)).toBe('asset://localhost/%2Fp%2Fa.png?v=7');
  expect(assetSrc(null)).toBe('');
  expect(assetSrc('')).toBe('');
});
