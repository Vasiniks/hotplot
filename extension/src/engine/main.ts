// The engine's frame: starts it with the page's graph and hands the graph back. The two panels are film.ts and numbers.ts.
import type { Graph } from '../shared/graph.ts';
import { byId, merged } from '../shared/graph.ts';
import { line } from '../shared/line.ts';
import type { FromEngine, Shown, ToEngine } from '../shared/protocol.ts';
import { digits, listed } from '../shared/show.ts';
import { FilmPanel, type Filmed } from './film.ts';
import { NumbersPanel, type Measured } from './numbers.ts';

interface Running extends Filmed, Measured {
  state(): string;
  load(state: string): void;
  on_change(f: () => void): void;
  on_error(f: (why: string) => void): void;
  show_list(on: boolean): void;
  stats(): { frame: number; tick: number };
  value(latex: string): string;
  focus(): void;
  stop(): void;
}
interface Engine { default(): Promise<unknown>; pictures_from(f: (url: string) => Promise<ImageBitmap | null>): void; start(canvas: HTMLCanvasElement, state: string, options: string): Promise<Running> }

const NUMBER = 1, POINT = 3, NUMBERS = 7, POINTS = 9, SPACE_POINT = 100, SPACE_POINTS = 101;         // engine/src/print.rs
const NAME = /^\s*((?:\\[A-Za-z]+|[A-Za-z])(?:_(?:\{[A-Za-z0-9]+\}|[A-Za-z0-9]))?)\s*=/;
const pictures = new Map<number, (picture: ImageBitmap | null) => void>();
let asked = 0;
let running: Running | null = null, given: Graph | null = null, stats = 0, names = new Map<string, string>();

const graph = () => { if (running) given = JSON.parse(running.state()) as Graph; return given!; };
/** what the items are called, to ask for their values */
const read = (g: Graph) => { names = new Map([...byId(g)].flatMap(([id, e]) => { const n = e.latex?.includes('\\to') ? null : e.latex?.match(NAME)?.[1]; return n ? [[id, n]] : []; })); };

addEventListener('keydown', e => { if (e.key === 's' && (e.ctrlKey || e.metaKey) && !e.altKey) { e.preventDefault(); e.stopImmediatePropagation(); say({ type: 'save' }); } }, true);

const say = await line<FromEngine, ToEngine>(m => void hear(m));

// ---- the panels
let title = 'graph', film: FilmPanel | null = null, numbers: NumbersPanel | null = null;
const panels = { film: (on: boolean) => film?.show(on), numbers: (on: boolean) => numbers?.show(on) }, tools = document.getElementById('tools')!;
function open(name: keyof typeof panels, on: boolean) {
  const panel = document.getElementById(name)!, button = document.getElementById(`${name}-button`)!;
  if (panel.hidden !== on) return;
  panel.hidden = !on; button.setAttribute('aria-expanded', String(on));
  panels[name](on);
  if (on) panel.querySelector<HTMLElement>('select, input, button')!.focus(); else button.focus();
}
for (const name of Object.keys(panels) as (keyof typeof panels)[]) {
  const panel = document.getElementById(name)!;
  document.getElementById(`${name}-button`)!.addEventListener('click', () => open(name, !!panel.hidden));
  panel.querySelector('.shut')!.addEventListener('click', () => open(name, false));
  panel.addEventListener('keydown', e => { if (e.key === 'Escape') { e.stopPropagation(); open(name, false); } });
}
/** they belong to an engine that runs */
function equip(engine: Running | null) {
  film?.end();
  film = engine && new FilmPanel(engine, document.getElementById('view') as HTMLCanvasElement); numbers = engine && new NumbersPanel(engine, () => {});
  if (film) film.title = title;
  tools.hidden = !engine;
}
const wear = (settings: unknown) => { document.documentElement.dataset.look = (settings as { theme?: string } | undefined)?.theme ?? 'light'; };
void chrome.storage.local.get('settings').then(all => wear(all.settings));
chrome.storage.onChanged.addListener((changes, area) => { if (area === 'local' && changes.settings) wear(changes.settings.newValue); });

async function hear(m: ToEngine) {
  if (m.type === 'start') {
    given = m.graph; read(given); title = m.title;
    const failed = (why: unknown) => { running = null; clearInterval(stats); equip(null); say({ type: 'failed', why: String((why as Error)?.message ?? why), graph: given! }); };
    try {
      const address = './engine/engine.js', engine = await import(address) as Engine;
      await engine.default();
      engine.pictures_from(url => new Promise(done => { pictures.set(++asked, done); say({ type: 'picture', turn: asked, url }); }));
      running = await engine.start(document.getElementById('view') as HTMLCanvasElement, JSON.stringify(m.graph), JSON.stringify({ list: m.list }));
      running.on_change(() => { const g = graph(); read(g); say({ type: 'edited', graph: g }); });
      running.on_error(failed);
      stats = window.setInterval(() => { if (running) say({ type: 'stats', ...running.stats() }); }, 1000);
      equip(running);
      running.focus();
      say({ type: 'started' });
    } catch (e) { failed(e); }
  } else if (m.type === 'load') { given = m.graph; read(given); running?.load(JSON.stringify(m.graph)); }
  else if (m.type === 'apply') {
    // in one go: what is moved or changed by hand can't come between reading and loading
    given = merged(graph(), m.graph, m.changed === 'all' ? 'all' : new Set(m.changed)); read(given); running?.load(JSON.stringify(given));
    say({ type: 'state', turn: m.turn, graph: given });
  }
  else if (m.type === 'title') { title = m.title; if (film) film.title = title; }
  else if (m.type === 'list') running?.show_list(m.on);
  else if (m.type === 'picture') { pictures.get(m.turn)?.(m.picture); pictures.delete(m.turn); }
  else if (m.type === 'values') say({ type: 'values', values: running ? values(running, m.ids) : {} });
  else {
    say({ type: 'state', turn: m.turn, graph: graph() });
    if (m.type === 'stop') { clearInterval(stats); equip(null); running?.stop(); running = null; }
  }
}

function values(engine: Running, ids: string[]) {
  const out: Record<string, Shown> = {};
  for (const id of ids) {
    const name = names.get(id);
    if (!name) continue;
    try {
      const { type, value: v } = JSON.parse(engine.value(name)) as { type: number; value: unknown };
      if (type === NUMBER) out[id] = { text: digits(v) };
      else if (Array.isArray(v) && (type === POINT || type === SPACE_POINT)) out[id] = { text: `(${v.map(digits).join(', ')})` };
      else if (Array.isArray(v) && type === NUMBERS) out[id] = { text: listed(v) };
      else if (Array.isArray(v) && (type === POINTS || type === SPACE_POINTS)) out[id] = { text: `${v.length} points` };
    } catch { /* a function or an action has no value */ }
  }
  return out;
}
