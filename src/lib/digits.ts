export function digits(node: HTMLElement, pick: (n: number) => void) {
  node.focus();
  const on = (e: Event) => pick((e as CustomEvent<number>).detail - 1);
  const keep = (e: Event) => (e.target as HTMLElement).closest('button') && e.preventDefault();
  const root = node.closest('.palette');
  window.addEventListener('rume-digit', on);
  root?.addEventListener('mousedown', keep);
  return {
    update: (next: (n: number) => void) => (pick = next),
    destroy: () => {
      window.removeEventListener('rume-digit', on);
      root?.removeEventListener('mousedown', keep);
    },
  };
}
