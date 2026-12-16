export const ago = (t: number, now: number) => {
  const s = Math.max(0, (now - t) / 1000);
  if (s < 60) return 'just now';
  if (s < 3600) return `${Math.floor(s / 60)}m ago`;
  if (s < 86400) return `${Math.floor(s / 3600)}h ago`;
  return s < 172800 ? 'yesterday' : new Date(t).toLocaleDateString(undefined, { day: 'numeric', month: 'short' });
};

export const shellPath = (p: string) => p.replace(/[^\w./~@%+=:,-]/g, '\\$&');

export const droppedText = (paths: string[], uris: string, text: string) =>
  paths.length
    ? paths.map(shellPath).join(' ') + ' '
    : uris.split(/\r?\n/).find((l) => l.trim() && !l.startsWith('#'))?.trim() ?? (text.trim() ? text : '');

export const bytes = (b: number) => (b < 1024 ? `${b} B` : b < 1048576 ? `${Math.round(b / 1024)} KB` : `${(b / 1048576).toFixed(1)} MB`);
