// The Desmos calculator of the page.
import type { Graph } from '../shared/graph.ts';
import { byId, equal, merged, own, SETTING } from '../shared/graph.ts';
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

export class Desmos {
  private ours = 0;
  private helpers = new Map<string, Helper[]>();
  private readonly calc: Calculator;

  constructor(calc: Calculator) { this.calc = calc; }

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
    const now = byId(own(running)), want = byId(program);
    if (changed.length > 20 || changed.some(c => c === 'ticker' || c.startsWith(SETTING)) || !equal([...now.keys()], [...want.keys()])) return false;
    const few: object[] = [];
    for (const id of changed) {
      const a = now.get(id)!, b = want.get(id)!;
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
    const all = this.calc.expressionAnalysis, items = byId(this.calc.getState()), out: Record<string, Shown> = {};
    for (const [id, own] of this.helpers) if (!ids.includes(id)) { own.forEach(h => h.unobserveAll?.()); this.helpers.delete(id); }
    for (const [id, a] of Object.entries(all)) if (a.isError && items.has(id)) out[id] = { text: a.errorMessage ?? 'Desmos doesn’t accept this', error: true };
    for (const id of ids) {
      const a = all[id], v = a?.evaluation?.value;
      if (a?.isError) continue;
      if (Array.isArray(v)) out[id] = { text: listed(v) };
      else if (v !== undefined && v !== null) out[id] = { text: digits(v) };
      else { const p = this.point(id, items.get(id)?.latex ?? ''); if (p) out[id] = { text: p }; }
    }
    return out;
  }

  /** Desmos tells no value for points: two helpers read their coordinates */
  private point(id: string, latex: string) {
    const name = latex.match(/^([A-Za-z](?:_\{\w+\})?|\\[A-Za-z]+(?:_\{\w+\})?)=/)?.[1];
    if (!name || latex.includes('\\to')) return '';
    let own = this.helpers.get(id);
    if (!own) {
      if (this.helpers.size >= 40) return '';
      this.helpers.set(id, own = ['x', 'y'].map(c => this.calc.HelperExpression({ latex: `${name}.${c}` })));
    }
    const [x, y] = own as [Helper, Helper];
    if (x.listValue && y.listValue) return `${x.listValue.length} points`;
    return Number.isFinite(x.numericValue) && Number.isFinite(y.numericValue) ? `(${digits(x.numericValue)}, ${digits(y.numericValue)})` : '';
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
