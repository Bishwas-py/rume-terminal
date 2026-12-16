const HEADER = /^(diff --git|index |--- |\+\+\+ |new file mode|similarity|rename )/;

export const changedLines = (diff: string | null | undefined) => (diff ?? '').split('\n').filter((l) => !HEADER.test(l)).filter(Boolean);

export const countChanges = (lines: string[]) => ({
  added: lines.filter((l) => l.startsWith('+')).length,
  removed: lines.filter((l) => l.startsWith('-')).length,
});
