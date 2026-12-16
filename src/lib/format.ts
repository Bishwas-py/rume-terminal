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

export const duration = (s: number, largest: 'h' | 'd' = 'd') =>
  s < 60 ? `${s}s` : s < 3600 ? `${Math.floor(s / 60)}m` : largest === 'h' || s < 86400 ? `${Math.floor(s / 3600)}h` : `${Math.floor(s / 86400)}d`;

export const timeOfDay = (t: number) => new Date(t).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit', hour12: false });

export function dayLabel(t: number, now: number) {
  const d = Math.floor(now / 86400000) - Math.floor(t / 86400000);
  return d <= 0 ? 'today' : d === 1 ? 'yesterday' : new Date(t).toLocaleDateString(undefined, { weekday: 'short', day: 'numeric', month: 'short' }).toLowerCase();
}

export const activityText = (f: { state?: string; at: number }, now: number) =>
  f.state === 'waiting' ? 'waiting on you' : f.state === 'running' ? 'running' : f.at ? ago(f.at, now) : '';

export const singleQuoted = (p: string) => (/^[\w@%+=:,./~-]+$/.test(p) ? p : `'${p.replaceAll("'", `'\\''`)}'`);

export const bytes = (b: number) => (b < 1024 ? `${b} B` : b < 1048576 ? `${Math.round(b / 1024)} KB` : `${(b / 1048576).toFixed(1)} MB`);
