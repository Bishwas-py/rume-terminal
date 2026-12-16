export const KEPT_TABS = 'rume-tabs';
export const OLD_FONT = 'rume-font';
export const shownKey = (panel: 'nav' | 'aside') => `rume-${panel}`;
export const widthKey = (panel: 'nav' | 'aside') => `rume-${panel}-w`;
export const ASSETS_HEIGHT = 'rume-assets-h';

export const storedNumber = (key: string) => +localStorage.getItem(key)! || 0;
export const storedFlag = (key: string) => localStorage.getItem(key) !== '0';
export const storeFlag = (key: string, on: boolean) => localStorage.setItem(key, on ? '1' : '0');
