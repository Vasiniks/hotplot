// The Desmos calculator of the page.
import type { Graph } from '../shared/graph.ts';
import { byId, CONSTRUCTION, equal, merged, own, SETTING } from '../shared/graph.ts';
import { productOf, SPACE } from '../shared/settings.ts';
import type { Shown } from '../shared/protocol.ts';
import { digits, listed } from '../shared/show.ts';

interface Analysis { isError?: boolean; errorMessage?: string; evaluation?: { type: string; value: unknown } }
interface Helper { numericValue: number; listValue?: number[]; unobserveAll?: () => void; unobserve(name: string): void }
interface Bounds { left: number; right: number; bottom: number; top: number }
interface Calculator {
  getState(): Graph;
  setState(state: Graph, options?: { allowUndo?: boolean; forceUnsavedChanges?: boolean }): void;
  setBlank(options?: unknown): void;
  setExpressions(items: object[]): void;
  updateSettings(settings: object): void;
  observeEvent(name: string, f: (name: string, event: { isUserInitiated?: boolean }) => void): void;
  observe(name: string, f: () => void): void;
  resize(): void;
  setMathBounds(bounds: Bounds): void;
  graphpaperBounds: { mathCoordinates: Bounds };
  HelperExpression(item: { latex: string }): Helper;
  expressionAnalysis: Record<string, Analysis>;
  selectedExpressionId?: string;
  settings: { expressionsCollapsed?: boolean };
  controller: { dispatch(event: object): void; getTickerPlaying?(): boolean; hasUnsavedChanges?(): boolean };
}
declare global { interface Window { Calc?: Calculator } }

/** fields that Desmos's API sets as they stand in the graph's JSON */
const DIRECT = new Set(['latex', 'color', 'hidden']);

/** what Geometry says an angle is worth: its corner, where it begins, how far it goes */
type Angle = [[number, number], number, number];
const isAngle = (v: unknown): v is Angle => Array.isArray(v) && v.length === 3 && Array.isArray(v[0]);
function measured([, , sweep]: Angle, latex: string, degrees: boolean) {
  const way = latex.includes('directed') ? sweep : Math.abs(sweep);
  return degrees ? `${digits(way * 180 / Math.PI)}°` : digits(way);
}

export class Desmos {
  private ours = 0;
  private helpers = new Map<string, Helper[]>();
  private readonly calc: Calculator;

  /** null: the graphing calculator */
  readonly product: string | null;

  constructor(calc: Calculator) { this.calc = calc; this.product = productOf(calc.getState()); }

  /** Desmos can throw its calculator away and make another: the old one knows no graph any more */
  alive() { return window.Calc === this.calc && !!this.calc.graphpaperBounds; }

  state(): Graph { return this.calc.getState(); }
  selected() { return this.calc.selectedExpressionId ?? null; }

  /** `edited`: by hand; `replaced`: another graph was loaded */
  listen(edited: () => void, replaced: () => void) {
    this.calc.observeEvent('change', (_, e) => { if (!this.ours && e?.isUserInitiated) edited(); });
    for (const name of ['setState', 'setBlank'] as const) {
      const real = this.calc[name].bind(this.calc) as (...given: unknown[]) => void;
      this.calc[name] = (...given: unknown[]) => { real(...given); if (!this.ours) replaced(); };
    }
  }

  /** Desmos 3D doesn't say when it is turned, and its state knows of it only a second after the mouse was let go: after everything that could have turned it, that is looked at for three */
  onTurn(home: HTMLElement, f: () => void, signal: AbortSignal) {
    if (this.product !== SPACE) return;
    let last = this.turn(), due = 0;
    const look = (left: number) => {
      clearTimeout(due);
      due = window.setTimeout(() => {
        if (signal.aborted || !this.alive()) return;
        const now = this.turn();
        if (now !== last) { last = now; f(); }
        if (left) look(left - 1);
      }, 250);
    };
    for (const t of ['pointerup', 'wheel', 'keyup', 'click']) home.addEventListener(t, () => look(12), { capture: true, passive: true, signal });
    signal.addEventListener('abort', () => clearTimeout(due));
  }
  private turn() { return JSON.stringify(this.state().graph.worldRotation3D ?? null); }

  onSelect(f: (id: string) => void) { this.calc.observe('selectedExpressionId', () => { const id = this.selected(); if (id) f(id); }); }

  /** puts the changed items of the program into the running graph */
  apply(program: Graph, changed: string[] | 'all') {
    this.ours++;
    try {
      const running = this.calc.getState();
      if (changed !== 'all' && this.applyFew(running, program, changed)) return;
      this.calc.setState(merged(running, program, changed === 'all' ? 'all' : new Set(changed)), { allowUndo: true, forceUnsavedChanges: true });
    } finally { this.ours--; }
  }

  /** a few formulas or colours: without loading the whole graph again */
  private applyFew(running: Graph, program: Graph, changed: string[]) {
    const now = byId(own(running)), want = byId(program), ids = (all: Map<string, unknown>) => [...all.keys()].filter(id => id !== CONSTRUCTION);
    if (changed.length > 20 || changed.some(c => c === 'ticker' || c.startsWith(SETTING)) || !equal(ids(now), ids(want))) return false;
    const few: object[] = [];
    for (const id of changed) {
      const a = now.get(id), b = want.get(id);
      if (!a || !b) return false;
      if (a.type !== 'expression' || b.type !== 'expression') return false;
      const differ = Object.keys({ ...a, ...b }).filter(k => !equal(a[k], b[k]) && !(k === 'color' && !(k in b)));
      if (!differ.every(k => DIRECT.has(k) && k in b)) return false;
      if (differ.length) few.push({ id, ...Object.fromEntries(differ.map(k => [k, b[k]])) });
    }
    this.calc.setExpressions(few);
    return true;
  }

  /** `unsaved`: it isn't what Desmos has saved */
  load(graph: Graph, unsaved: boolean) {
    this.ours++;
    try { this.calc.setState(graph, { allowUndo: true, forceUnsavedChanges: unsaved }); } finally { this.ours--; }
  }

  private unsaved() { return this.calc.controller.hasUnsavedChanges?.() ?? true; }

  select(id: string) { this.calc.controller.dispatch({ type: 'set-selected-id', id }); }

  values(ids: string[]): Record<string, Shown> {
    const all = this.calc.expressionAnalysis, state = this.calc.getState(), items = byId(state), out: Record<string, Shown> = {};
    for (const [id, own] of this.helpers) if (!ids.includes(id)) { own.forEach(h => h.unobserveAll?.()); this.helpers.delete(id); }
    for (const [id, a] of Object.entries(all)) if (a.isError && items.has(id)) out[id] = { text: a.errorMessage ?? 'Desmos doesn’t accept this', error: true };
    for (const id of ids) {
      const a = all[id], v = a?.evaluation?.value;
      if (a?.isError) continue;
      if (isAngle(v)) out[id] = { text: measured(v, items.get(id)?.latex ?? '', state.graph.degreeMode === true) };
      else if (Array.isArray(v)) out[id] = { text: listed(v) };
      else if (v !== undefined && v !== null) out[id] = { text: digits(v) };
      else { const p = this.point(id, items.get(id)?.latex ?? ''); if (p) out[id] = { text: p }; }
    }
    return out;
  }

  /** Desmos tells no value for points: two helpers read their coordinates */
  private point(id: string, latex: string) {
    const name = latex.match(/^([A-Za-z](?:_\{\w+\})?|\\[A-Za-z]+(?:_\{\w+\})?|\\token\{\d+\})=/)?.[1];
    if (!name || latex.includes('\\to')) return '';
    let own = this.helpers.get(id);
    if (!own) {
      if (this.helpers.size >= 40) return '';
      this.helpers.set(id, own = (this.product === SPACE ? ['x', 'y', 'z'] : ['x', 'y']).map(c => this.calc.HelperExpression({ latex: `${name}.${c}` })));
    }
    const [x, y, z] = own as [Helper, Helper, Helper?];
    if (x.listValue && y.listValue) return `${x.listValue.length} points`;
    const all = [x, y, ...(z && Number.isFinite(z.numericValue) ? [z] : [])].map(h => h.numericValue);      // a point of the plane has no z
    return all.every(Number.isFinite) ? `(${all.map(digits).join(', ')})` : '';
  }

  run(latex: string) { this.calc.controller.dispatch({ type: 'action-single-step', latex }); }

  /** the list of formulas, open or closed; returns how it was */
  list(open: boolean) {
    const was = !this.calc.settings.expressionsCollapsed;
    this.calc.updateSettings({ expressionsCollapsed: !open });
    return was;
  }

  /** its Save button; a mere click() is nothing to it */
  save() { press(document.querySelector('.dcg-action-save')); }

  resize() { this.calc.resize(); }

  /** the paper gets another size, and shows the same part of the plane */
  keeping(change: () => void) {
    if (this.product === SPACE) { change(); return this.calc.resize(); }      // a box is seen whole in every window
    const { left, right, bottom, top } = this.calc.graphpaperBounds.mathCoordinates;
    change();
    this.calc.resize();
    const now = this.calc.graphpaperBounds.mathCoordinates, tall = (now.top - now.bottom) / (now.right - now.left) * (right - left) / 2, middle = (top + bottom) / 2;
    if (Number.isFinite(tall)) this.calc.setMathBounds({ left, right, bottom: middle - tall, top: middle + tall });
  }

  /** nothing in it runs any more, so it costs nothing behind the engine; gives the graph as it was */
  sleep(): Graph {
    const state = this.calc.getState(), still = structuredClone(state);
    if (still.expressions.ticker) still.expressions.ticker.playing = false;
    for (const e of still.expressions.list) if (e.slider) delete e.slider.isPlaying;
    if (!equal(state, still)) this.load(still, this.unsaved());
    return state;
  }
}

export const PRESS = ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click'] as const;
export function press(e: Element | null) {
  if (!e) return;
  const r = e.getBoundingClientRect(), at = { bubbles: true, cancelable: true, view: window, clientX: r.x + r.width / 2, clientY: r.y + r.height / 2, button: 0, detail: 1 };
  for (const t of PRESS) e.dispatchEvent(t.startsWith('p') ? new PointerEvent(t, { ...at, pointerId: 1, isPrimary: true, pointerType: 'mouse' }) : new MouseEvent(t, at));
}

/** DesModder's text mode, known by what is on the page */
export const otherText = {
  on: () => !!document.querySelector('.dsm-in-text-mode'),
  close: () => press(document.querySelector('.dsm-text-mode-toggle')),
};
