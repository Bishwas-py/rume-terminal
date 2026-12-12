// Lucide file icons (ISC licence): one outline, a mark for the kind, tinted by language.
type Kind = 'code' | 'data' | 'config' | 'text' | 'image' | 'script' | 'lock' | 'file';

const LANG: Record<string, [Kind, string]> = {
  rs: ['code', '#dea584'], ts: ['code', '#3178c6'], tsx: ['code', '#3178c6'], js: ['code', '#e8d44d'], jsx: ['code', '#e8d44d'], mjs: ['code', '#e8d44d'], cjs: ['code', '#e8d44d'],
  svelte: ['code', '#ff3e00'], vue: ['code', '#41b883'], html: ['code', '#e34c26'], css: ['code', '#663399'], scss: ['code', '#c6538c'],
  py: ['code', '#3572a5'], go: ['code', '#00add8'], rb: ['code', '#cc342d'], java: ['code', '#b07219'], kt: ['code', '#a97bff'], swift: ['code', '#f05138'],
  c: ['code', '#7b8a9a'], h: ['code', '#7b8a9a'], cpp: ['code', '#f34b7d'], cs: ['code', '#178600'], php: ['code', '#777bb4'], zig: ['code', '#ec915c'], sql: ['code', '#e38c00'],
  json: ['data', '#cbcb41'], jsonc: ['data', '#cbcb41'], csv: ['data', '#89e051'], xml: ['data', '#e37933'], plist: ['data', '#e37933'],
  toml: ['config', '#b98a5e'], yaml: ['config', '#cb171e'], yml: ['config', '#cb171e'], ini: ['config', '#b98a5e'], env: ['config', '#ecd53f'], conf: ['config', '#b98a5e'],
  md: ['text', '#519aba'], mdx: ['text', '#519aba'], txt: ['text', ''], log: ['text', ''],
  png: ['image', '#a074c4'], jpg: ['image', '#a074c4'], jpeg: ['image', '#a074c4'], gif: ['image', '#a074c4'], svg: ['image', '#ffb13b'], webp: ['image', '#a074c4'], ico: ['image', '#a074c4'],
  sh: ['script', '#89e051'], zsh: ['script', '#89e051'], bash: ['script', '#89e051'], fish: ['script', '#89e051'],
  lock: ['lock', ''],
};
const NAMED: Record<string, [Kind, string]> = { dockerfile: ['config', '#384d54'], makefile: ['script', '#427819'], '.gitignore': ['config', '#f14e32'], '.env': ['config', '#ecd53f'] };

export function fileKind(name: string): { kind: Kind; color: string } {
  const lower = name.toLowerCase();
  const ext = lower.includes('.') ? lower.split('.').pop()! : '';
  const [kind, color] = NAMED[lower] ?? (lower.startsWith('.env') ? NAMED['.env'] : LANG[ext]) ?? ['file', ''];
  return { kind, color };
}

const OUTLINE = '<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/>';
const MARK: Record<Kind, string> = {
  code: '<path d="m10 13-2 2 2 2"/><path d="m14 17 2-2-2-2"/>',
  data: '<path d="M10 12a1 1 0 0 0-1 1v1a1 1 0 0 1-1 1 1 1 0 0 1 1 1v1a1 1 0 0 0 1 1"/><path d="M14 18a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1 1 1 0 0 1-1-1v-1a1 1 0 0 0-1-1"/>',
  config: '<circle cx="12" cy="15" r="2"/><path d="M12 11v1M12 18v1M8.5 13l.9.5M14.6 16.5l.9.5M8.5 17l.9-.5M14.6 13.5l.9-.5"/>',
  text: '<path d="M10 9H8"/><path d="M16 13H8"/><path d="M16 17H8"/>',
  image: '<circle cx="10" cy="12" r="2"/><path d="m20 17-1.296-1.296a2.41 2.41 0 0 0-3.408 0L9 22"/>',
  script: '<path d="m8 16 2-2-2-2"/><path d="M12 18h4"/>',
  lock: '<rect width="8" height="5" x="8" y="14" rx="1"/><path d="M10 14v-2a2 2 0 1 1 4 0v2"/>',
  file: '',
};

export function fileIcon(name: string) {
  const { kind, color } = fileKind(name);
  return `<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="${color || 'currentColor'}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${OUTLINE}${MARK[kind]}</svg>`;
}
