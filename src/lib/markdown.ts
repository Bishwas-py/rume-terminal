import { Marked } from 'marked';

const resolve = (dir: string, rel: string) => {
  const out: string[] = [];
  for (const p of (rel.startsWith('/') ? rel : `${dir}/${rel}`).split('/')) {
    if (p === '..') out.pop();
    else if (p && p !== '.') out.push(p);
  }
  return '/' + out.join('/');
};

export function markdownHtml(text: string, dir: string, fileUrl: (path: string) => string): string {
  const md = new Marked({ gfm: true });
  const tokens = md.lexer(text);
  const kept = Object.assign(tokens.filter((t) => !(t.type === 'paragraph' && /^(import|export)\s/.test(t.raw))), { links: tokens.links });
  md.walkTokens(kept, (t) => {
    if (t.type === 'image' && !/^([a-z][\w+.-]*:|#)/i.test(t.href)) t.href = fileUrl(resolve(dir, decodeURI(t.href)));
  });
  return md.parser(kept);
}
