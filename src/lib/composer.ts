import { assetSrc } from './assets';

export function chipNode(path: string) {
  const chip = document.createElement('span');
  chip.className = 'chip';
  chip.contentEditable = 'false';
  chip.dataset.path = path;
  const img = document.createElement('img');
  img.src = assetSrc(path);
  img.alt = '';
  const x = document.createElement('button');
  x.className = 'x';
  x.textContent = '×';
  x.setAttribute('aria-label', 'Remove image');
  chip.append(document.createElement('span'), img, x);
  return chip;
}

export function numberChips(box: HTMLElement | undefined) {
  box?.querySelectorAll<HTMLElement>('.chip').forEach((c, i) => (c.firstElementChild!.textContent = `image ${i + 1}`));
  return !box?.querySelector('.chip') && !box?.textContent?.trim();
}

export function insertAtCaret(box: HTMLElement | undefined, nodes: Node[]) {
  if (!box) return;
  const sel = getSelection();
  let r = sel?.rangeCount ? sel.getRangeAt(0) : null;
  if (!r || !box.contains(r.startContainer)) {
    r = document.createRange();
    r.selectNodeContents(box);
    r.collapse(false);
  }
  r.deleteContents();
  for (const n of nodes) {
    r.insertNode(n);
    r.setStartAfter(n);
    r.collapse(true);
  }
  sel?.removeAllRanges();
  sel?.addRange(r);
}

export function readComposer(box: HTMLElement | undefined) {
  const images: string[] = [];
  let text = '';
  const walk = (n: Node) => {
    for (const c of n.childNodes) {
      if (c.nodeType === Node.TEXT_NODE) text += c.textContent;
      else if (c instanceof HTMLElement && c.classList.contains('chip')) { images.push(c.dataset.path!); text += `[image ${images.length}]`; }
      else if (c instanceof HTMLElement && c.tagName === 'BR') text += '\n';
      else if (c instanceof HTMLElement) { if (c.tagName === 'DIV' && text && !text.endsWith('\n')) text += '\n'; walk(c); }
    }
  };
  if (box) walk(box);
  return { text: text.replaceAll(' ', ' '), images };
}
