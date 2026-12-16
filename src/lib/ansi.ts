const ESCAPES = /\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b\][^\x07]*\x07/g;
const WAITING = /\(y\/n\)|\[y\/N\]|Do you want to|Allow .{1,80}\?|❯ 1\. Yes/i;

export const stripEscapes = (s: string) => s.replace(ESCAPES, '');
export const dropOverwrittenLines = (s: string) => s.replace(/^.*\r(?!\n)/gm, '');
export const asksForInput = (screen: string) => WAITING.test(stripEscapes(screen));
