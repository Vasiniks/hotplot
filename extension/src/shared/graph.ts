// The JSON of a Desmos graph, as far as the extension looks into it.

import { productOf, settingsOf, withSettings } from './settings.ts';

/** among the ids of what changed: `setting showGrid` */
export const SETTING = 'setting ';

export interface Item {
  id: string;
  type: string;
  latex?: string;
  folderId?: string;
  slider?: Record<string, unknown>;
  [field: string]: unknown;
}

export interface Graph {
  version: number;
  graph: Record<string, unknown>;
  expressions: { list: Item[]; ticker?: Record<string, unknown> };
  [field: string]: unknown;
}

/** the same JSON, whatever the order of its fields */
export function equal(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== 'object' || typeof b !== 'object' || !a || !b || Array.isArray(a) !== Array.isArray(b)) return false;
  const x = a as Record<string, unknown>, y = b as Record<string, unknown>;
  const keys = Object.keys(x);
  return keys.length === Object.keys(y).length && keys.every(k => k in y && equal(x[k], y[k]));
}

export const byId = (graph: Graph) => new Map(graph.expressions.list.map(e => [e.id, e]));

/** the items that differ between two graphs, and whether the ticker does */
export function changes(before: Graph, after: Graph) {
  const was = byId(before), now = byId(after);
  return {
    changed: [...now.values()].filter(e => was.has(e.id) && !equal(was.get(e.id), e)).map(e => e.id),
    added: [...now.keys()].filter(id => !was.has(id)),
    removed: [...was.keys()].filter(id => !now.has(id)),
    ticker: !equal(before.expressions.ticker ?? {}, after.expressions.ticker ?? {}),
  };
}

const NAME = /((?:\\[A-Za-z]+|[A-Za-z])(?:_(?:\{[A-Za-z0-9]+\}|[A-Za-z0-9]))?)\s*\\to/g;

/** the variables that actions of the graph write: their values change while it runs, which is no change of the program */
export function written(graph: Graph): Set<string> {
  const out = new Set<string>();
  const look = (x: unknown): void => {
    if (typeof x === 'string') { if (x.includes('\\to')) for (const m of x.matchAll(NAME)) out.add(m[1]!); }
    else if (x && typeof x === 'object') Object.values(x).forEach(look);
  };
  look(graph.expressions);
  return out;
}

/** the name an item defines */
export const defines = (item: Item) => item.latex?.match(/^\s*((?:\\[A-Za-z]+|[A-Za-z])(?:_(?:\{[A-Za-z0-9]+\}|[A-Za-z0-9]))?)\s*(?:\\left\([^=]*)?=/)?.[1] ?? null;

/** `now` without what is no change of the program: values the running graph wrote itself, sliders that play, folders opened or closed */
export function settled(before: Graph, now: Graph, selected: string | null): Graph {
  const was = byId(before), runs = written(before);
  const still = (e: Item): Item => {
    const old = was.get(e.id);
    if (!old) return e;
    const name = defines(e), playing = !!e.slider?.isPlaying;
    if (e.id !== selected && (playing || name && runs.has(name)) && defines(old) === name) return { ...e, latex: old.latex, slider: old.slider };
    if (e.type === 'folder') return 'collapsed' in old ? { ...e, collapsed: old.collapsed } : without(e, 'collapsed');
    if (e.slider && 'isPlaying' in e.slider !== 'isPlaying' in (old.slider ?? {})) return { ...e, slider: without(e.slider, 'isPlaying') };
    return e;
  };
  const list = now.expressions.list.map(e => dense(still(e)));
  const open = before.expressions.ticker?.open, playing = before.expressions.ticker?.playing;
  const ticker = now.expressions.ticker && dense({ ...now.expressions.ticker, open, playing });
  return { ...now, expressions: { ...now.expressions, list, ...(ticker ? { ticker } : {}) } };
}

/** an item that says nothing: Desmos keeps one in an empty graph */
export const blank = (e: Item) => e.type === 'expression' && !e.latex?.replace(/\\ /g, '').trim();

/** the folder in which Desmos Geometry keeps what its tools make: it is always there, so alone it says nothing either */
export const CONSTRUCTION = '**dcg_geo_folder**';
export const empty = (graph: Graph) => graph.expressions.list.every(e => blank(e) || e.id === CONSTRUCTION);

/** What another extension keeps in the graph for itself: DesModder's pins and settings, in a hidden note. No line of the program. */
const foreign = (e: Item) => e.id.startsWith('dsm-');
/** the graph without that, for the code */
export const own = (graph: Graph): Graph => graph.expressions.list.some(foreign) ? { ...graph, expressions: { ...graph.expressions, list: graph.expressions.list.filter(e => !foreign(e)) } } : graph;

const without = <T extends object>(o: T, key: string) => Object.fromEntries(Object.entries(o).filter(([k]) => k !== key)) as T;
const dense = <T extends object>(o: T) => Object.fromEntries(Object.entries(o).filter(([, v]) => v !== undefined)) as T;

/** the running graph with the changed items of the program in it; everything else keeps the values it has now */
export function merged(running: Graph, program: Graph, changed: Set<string> | 'all'): Graph {
  if (productOf(running) !== productOf(program)) throw new Error(`this page is for ${productOf(running) ? `product: "${productOf(running)}"` : 'a graph without `product`'} in graph.settings`);
  const others = running.expressions.list.filter(foreign);
  if (changed === 'all') {
    const all = withSettings({ ...running, ...program, graph: running.graph }, settingsOf(program)), ends = program.graph.__v12ViewportLatexStash;
    if (ends) all.graph.__v12ViewportLatexStash = ends;       // an end of the view can be a formula: only this says so
    return { ...all, expressions: { ...program.expressions, list: [...program.expressions.list, ...others] } };
  }
  const now = byId(running);
  const list = program.expressions.list.map(e => {
    const live = now.get(e.id);
    if (!live || changed.has(e.id)) return e;
    const { folderId: _, ...rest } = live;
    return (e.folderId ? { ...rest, folderId: e.folderId } : rest) as Item;
  });
  const ticker = changed.has('ticker') ? program.expressions.ticker : running.expressions.ticker;
  const set = [...changed].filter(c => c.startsWith(SETTING)).map(c => c.slice(SETTING.length));
  return { ...(set.length ? withSettings(running, settingsOf(program), set) : running), expressions: { ...running.expressions, list: [...list, ...others], ...(ticker ? { ticker } : { ticker: undefined }) } };
}
