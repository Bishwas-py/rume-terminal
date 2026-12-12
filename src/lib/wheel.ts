// Ghostty's rule (src/Surface.zig scrollCallback): trackpad points x2 against the cell height in device pixels, wheel notches as 3 lines each.
export function wheelLines(deltaY: number, deltaMode: number, cellCss: number, dpr: number, rows: number, carry: number) {
  if (deltaMode === 2) return { lines: deltaY * rows, carry: 0 };
  if (deltaMode === 1) return { lines: Math.sign(deltaY) * Math.max(1, Math.round(Math.abs(deltaY))) * 3, carry: 0 };
  const cell = cellCss * dpr;
  const total = carry + deltaY * 2;
  const lines = Math.trunc(total / cell);
  return { lines, carry: total - lines * cell };
}

export const wheelReport = (lines: number, col: number, row: number) =>
  `\x1b[<${lines < 0 ? 64 : 65};${col};${row}M`.repeat(Math.abs(lines));
