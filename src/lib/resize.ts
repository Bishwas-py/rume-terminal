type Grid = { cols: number; rows: number };

export function resizer(measure: () => Grid | undefined, apply: (cols: number, rows: number) => void, frame: (f: () => void) => void = requestAnimationFrame) {
  let queued = false;
  let last = '';
  return () => {
    if (queued) return;
    queued = true;
    frame(() => {
      queued = false;
      const g = measure();
      if (!g || `${g.cols}x${g.rows}` === last) return;
      last = `${g.cols}x${g.rows}`;
      apply(g.cols, g.rows);
    });
  };
}
