export const slash = (p: string) =>
  p.replace(/\\/g, '/').replace(/^\/\/\?\/(UNC\/)?/, (_, unc) => (unc ? '//' : '')).replace(/^([a-z]):/, (_, d: string) => `${d.toUpperCase()}:`);
export const base = (p: string) => p.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || p;
export const isAbs = (p: string) => /^([\\/]|[A-Za-z]:[\\/])/.test(p);
export const within = (p: string, folder: string) => p.startsWith(folder.replace(/\/$/, '') + '/');
export const inside = (path: string, dir: string) => path === dir || path.startsWith(dir + '/');
export const tilde = (home: string, p: string) => (home && (p === home || within(p, home)) ? '~' + p.slice(home.length) : p);
export const untilde = (home: string, p: string) => p.replace(/^~(?=\/)/, home);
export const parentOf = (path: string, name: string) => path.slice(0, -name.length - 1);
export const relativeTo = (path: string, folder: string) => (within(path, folder) ? path.slice(folder.length + 1) : path);
export const joinRelative = (dir: string, rel: string) => `${dir}/${rel.replace(/^\.\//, '')}`;

export const promptLabel = (cwd: string, folder: string, home: string) =>
  cwd === folder ? base(folder) : within(cwd, folder) ? `${base(folder)}/${relativeTo(cwd, folder)}` : tilde(home, cwd);

const deepest = (dirs: string[]) => dirs.sort((a, b) => b.length - a.length)[0];
export const projectAt = (cwd: string, projects: string[]) => deepest(projects.filter((p) => inside(cwd, p)));
export const ownerOf = (path: string, folders: string[]) => deepest(folders.filter((f) => within(path, f)));
