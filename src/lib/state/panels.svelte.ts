import { os } from '$lib/os.svelte';
import { announceResize } from '$lib/app-events';
import { clampSize, dragToResize } from '$lib/pointer-drag';
import { ASSETS_HEIGHT, shownKey, storedFlag, storedNumber, storeFlag, widthKey } from '$lib/storage';

type Side = 'nav' | 'aside';
// Small or tiled windows: panels fold away below these widths; the header buttons still peek one open.
const NAV_MIN = 760, ASIDE_MIN = 1100;
const W = { nav: 256, aside: 320 };
const storedWidths = () => ({ nav: storedNumber(widthKey('nav')) || W.nav, aside: storedNumber(widthKey('aside')) || W.aside });

class Panels {
  showNav = $state(storedFlag(shownKey('nav')));
  showAside = $state(storedFlag(shownKey('aside')));
  vw = $state(window.innerWidth);
  peek = $state<Side | null>(null);
  widths = $state(storedWidths());
  assetsH = $state(storedNumber(ASSETS_HEIGHT));
  maximized = $state(false);
  navOn = $derived(this.folds(NAV_MIN) ? this.peek === 'nav' : this.showNav);
  asideOn = $derived(this.folds(ASIDE_MIN) ? this.peek === 'aside' : this.showAside);

  folds(min: number) {
    return os.pc && this.vw < min;
  }

  toggle = (which: Side, peekable = true) => {
    if (peekable && this.folds(which === 'nav' ? NAV_MIN : ASIDE_MIN)) {
      this.peek = this.peek === which ? null : which;
      announceResize();
      return;
    }
    if (which === 'nav') this.showNav = !this.showNav;
    else this.showAside = !this.showAside;
    storeFlag(shownKey('nav'), this.showNav);
    storeFlag(shownKey('aside'), this.showAside);
    announceResize();
  };

  resize = (e: PointerEvent, which: Side) => {
    const start = e.clientX, from = this.widths[which], dir = which === 'nav' ? 1 : -1;
    dragToResize(false, (m) => { this.widths[which] = clampSize(from + dir * (m.clientX - start), 180, 640); }, () => localStorage.setItem(widthKey(which), String(this.widths[which])));
  };

  resizeAssets = (e: PointerEvent) => {
    const box = (e.currentTarget as HTMLElement).nextElementSibling as HTMLElement;
    const start = e.clientY, from = box.offsetHeight, max = box.parentElement!.clientHeight - 120;
    dragToResize(true, (m) => { this.assetsH = clampSize(from - (m.clientY - start), 100, max); }, () => localStorage.setItem(ASSETS_HEIGHT, String(this.assetsH)));
  };

  resetWidth = (which: Side) => {
    this.widths[which] = W[which];
    localStorage.removeItem(widthKey(which));
  };

  resetAssetsHeight = () => {
    this.assetsH = 0;
    localStorage.removeItem(ASSETS_HEIGHT);
  };

  readLayout() {
    this.showNav = storedFlag(shownKey('nav'));
    this.showAside = storedFlag(shownKey('aside'));
    this.widths = storedWidths();
    this.assetsH = storedNumber(ASSETS_HEIGHT);
  }
}

export const panels = new Panels();

export function startWindowWidth() {
  $effect(() => {
    const onResize = () => { panels.vw = window.innerWidth; if (panels.vw >= ASIDE_MIN) panels.peek = null; };
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  });
}
