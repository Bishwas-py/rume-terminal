import { Marked } from 'marked';

const drive = /^[a-z]:\//i;

const resolve = (dir: string, rel: string) => {
  const out: string[] = [];
  const path = rel.startsWith('/') || drive.test(rel) ? rel : `${dir}/${rel}`;
  for (const p of path.split('/')) {
    if (p === '..') { if (out.length > 1 || !drive.test(path)) out.pop(); }
    else if (p && p !== '.') out.push(p);
  }
  return (drive.test(path) ? '' : '/') + out.join('/');
};

export function markdownHtml(text: string, dir: string, fileUrl: (path: string) => string): string {
  const md = new Marked({ gfm: true });
  const tokens = md.lexer(text);
  const kept = Object.assign(tokens.filter((t) => !(t.type === 'paragraph' && /^(import|export)\s/.test(t.raw))), { links: tokens.links });
  md.walkTokens(kept, (t) => {
    if (t.type === 'image' && !/^([a-z][\w+.-]+:|#)/i.test(t.href)) t.href = fileUrl(resolve(dir, decodeURI(t.href)));
  });
  return md.parser(kept);
}
