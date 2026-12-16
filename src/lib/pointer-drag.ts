export const clampSize = (n: number, min: number, max: number) => Math.min(max, Math.max(min, n));

export function dragToResize(rows: boolean, move: (m: PointerEvent) => void, done: () => void) {
  const classes = rows ? ['resizing', 'rows'] : ['resizing'];
  const up = () => {
    removeEventListener('pointermove', move);
    removeEventListener('pointerup', up);
    document.body.classList.remove(...classes);
    done();
  };
  document.body.classList.add(...classes);
  addEventListener('pointermove', move);
  addEventListener('pointerup', up);
}
