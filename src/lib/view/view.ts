export type Kind = 'folder' | 'file' | 'url' | 'ref' | 'commit' | 'branch' | 'time' | 'duration' | 'number' | 'status' | 'quote' | 'command' | 'plain';
export type Tone = 'good' | 'warn' | 'bad' | 'dim';
export type Value = { text: string; kind: Kind; target?: string };
export type Seg = { text: string; tag?: 'code' | 'bold' };

export type Block =
  | { type: 'section'; title: string; blocks: Block[]; folded?: boolean }
  | { type: 'table'; columns: { name: string; kind: Kind }[]; rows: Value[][] }
  | { type: 'record'; fields: { name: string; value: Value }[] }
  | { type: 'list'; items: Value[] }
  | { type: 'prose'; paras: Seg[][] }
  | { type: 'code'; text: string }
  | { type: 'note'; tone: Tone; text: string };

export type View = Block[];
