export const wrapIndex = (i: number, step: number, n: number) => (i + step + n) % n;
export const clampIndex = (i: number, n: number) => Math.min(n - 1, Math.max(0, i));
