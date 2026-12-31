// On desmos.com/calculator, in the page's own world: the two buttons, the frames they open, and the graph that goes between them.
import type { Graph } from '../shared/graph.ts';
import { own } from '../shared/graph.ts';
import type { FromEditor, FromEngine, ToEditor, ToEngine } from '../shared/protocol.ts';
import { Desmos, otherText, press, PRESS } from './desmos.ts';
import { Frame } from './frame.ts';

const SHARE = 'hotplot:width', LEAST = 280, PATIENCE = 5000;

async function found<T>(look: () => T | null | undefined | false): Promise<T> {
  for (;;) {
    const x = look();
    if (x) return x;
    await new Promise(done => setTimeout(done, 100));
  }
}

const element = (tag: string, name: string) => Object.assign(document.createElement(tag), { className: name });

class Page {
  private editor: Frame<ToEditor, FromEditor> | null = null;
  private engine: Frame<ToEngine, FromEngine> | null = null;
  private codeButton = button('Code', 'Write this graph as code', () => void this.code());
  private engineButton = button('Engine', 'Run this graph in the Hotplot engine', () => void this.run());
  private code_ = element('div', 'hotplot-code');
  private over = element('div', 'hotplot-engine');
  private split = element('div', 'hotplot-split');
  private room = element('div', 'hotplot-room');
  private readonly all = document.documentElement;
  private listWasOpen = true;
  private fresh = false;                                      // the page has loaded another graph
  private watched: string[] = [];
  private key = address();
  private editing = 0;
  private valuesDue = 0;
  private asked = new Map<number, { done: (graph: Graph) => void; failed: (why: Error) => void }>();
  private last: Graph | null = null;                          // the newest graph of the engine that is known here
  private turn = 0;
  private readonly base: string;
  private readonly desmos: Desmos;
  private readonly home: HTMLElement;
  private readonly bar = element('div', 'hotplot-buttons');
  private readonly gone = new AbortController();

  constructor(base: string, desmos: Desmos, home: HTMLElement, header: Element) {
    this.base = base; this.desmos = desmos; this.home = home;
    const { signal } = this.gone;
    this.bar.append(this.codeButton, ...(desmos.product ? [] : [this.engineButton]));      // the engine knows only the graphing calculator
    header.append(this.bar);
    document.body.append(this.room);
    this.width(Number(localStorage.getItem(SHARE)) || 0.42);
    this.drag();
    desmos.listen(() => this.edited(), () => { this.fresh = true; this.opened(); });
    desmos.onTurn(home, () => this.edited(), signal);
    desmos.onSelect(id => this.editor?.say({ type: 'selected', id }));
    (window as unknown as { navigation?: EventTarget }).navigation?.addEventListener('currententrychange', () => this.moved(), { signal });
    addEventListener('resize', () => this.width(this.share), { signal });
    // two programs that write one graph would undo each other's work
    document.addEventListener('click', () => setTimeout(() => {
      if (!this.editor || !otherText.on()) return;
      void this.code();
      this.note('DesModder’s text mode is open, so the code was closed. Your program is kept.');
    }, 100), { capture: true, signal });
    // what is saved is what the engine shows
    for (const t of PRESS) document.addEventListener(t, e => {
      const on = this.engine && e.isTrusted && (e.target as Element).closest?.('.dcg-action-save, .dcg-action-share');
      if (!on) return;
      e.preventDefault(); e.stopImmediatePropagation();
      if (t === 'click') void this.bring().then(() => press(on));
    }, { capture: true, signal });
    document.addEventListener('keydown', e => {
      if (!this.engine || !e.isTrusted || e.key !== 's' || !(e.ctrlKey || e.metaKey)) return;
      e.preventDefault(); e.stopImmediatePropagation();
      void this.save();
    }, { capture: true, signal });
  }

  /** can it go on here? */
  works() { return this.bar.isConnected && this.desmos.alive(); }

  /** takes everything away; tells whether the code was open */
  leave() {
    const open = !!this.editor;
    this.gone.abort();
    this.editor?.remove(); this.editor = null;
    if (this.engine) this.shut();
    clearTimeout(this.editing); clearTimeout(this.valuesDue);
    this.bar.remove(); this.room.remove();
    this.all.classList.remove('hotplot-coding', 'hotplot-running');
    return open;
  }

  // ---- the code
  async code() {
    if (!this.editor && otherText.on()) {
      otherText.close();
      for (let n = 0; n < 20 && otherText.on(); n++) await new Promise(done => setTimeout(done, 50));
      if (otherText.on()) return this.note('Close DesModder’s text mode first: both would write the same graph.');
    }
    this.desmos.keeping(() => {
      if (this.editor) {
        this.editor.remove(); this.editor = null;
        this.code_.remove(); this.split.remove();
        this.all.classList.remove('hotplot-coding');
        this.desmos.list(this.listWasOpen);
      } else {
        this.editor = new Frame<ToEditor, FromEditor>(this.base, 'editor.html', 'Hotplot code', m => this.fromEditor(m));
        this.code_.append(this.editor.element);
        this.room.append(this.code_, this.split);
        this.all.classList.add('hotplot-coding');
        this.listWasOpen = this.desmos.list(false);
      }
    });
    this.codeButton.setAttribute('aria-pressed', String(!!this.editor));
    this.engine?.say({ type: 'list', on: !this.editor });
  }

  private fromEditor(m: FromEditor) {
    if (m.type === 'ready') this.opened();
    else if (m.type === 'apply') void this.apply(m);
    else if (m.type === 'watch') { this.watched = m.ids; this.showValues(); }
    else if (m.type === 'select') this.desmos.select(m.id);
    else if (m.type === 'run') this.desmos.run(m.latex);
    else if (m.type === 'engine') void this.run();
    else if (m.type === 'save') void this.save();
    else void this.code();
  }

  private async apply(m: FromEditor & { type: 'apply' }) {
    try {
      if (this.engine) {
        const next = await this.answer(turn => ({ type: 'apply', turn, graph: m.graph, changed: m.changed }));
        this.editor?.say({ type: 'applied', turn: m.turn, graph: own(next) });
      } else {
        this.desmos.apply(m.graph, m.changed);
        this.editor?.say({ type: 'applied', turn: m.turn, graph: own(this.desmos.state()) });
      }
    } catch (e) {
      this.editor?.say({ type: 'applied', turn: m.turn, graph: own(this.last ?? this.desmos.state()), error: String((e as Error)?.message ?? e) });
    }
  }

  /** the graph was changed by hand; waits until it rests */
  private edited() {
    if (!this.editor) return;
    clearTimeout(this.editing);
    this.editing = window.setTimeout(() => { if (!this.engine) this.editor?.say({ type: 'edited', graph: own(this.desmos.state()), selected: this.desmos.selected() }); }, 400);
  }

  private opened() {
    this.key = address();
    const graph = this.engine && this.fresh ? this.desmos.sleep() : this.last ?? this.desmos.state();
    if (this.engine && this.fresh) { this.engine.say({ type: 'load', graph: this.last = graph }); this.engine.say({ type: 'title', title: title() }); }
    this.fresh = false;
    this.editor?.say({ type: 'opened', key: this.key, title: title(), graph: own(graph), engine: !!this.engine });
  }

  private moved() {
    if (address() === this.key) return;
    this.key = address();
    this.editor?.say({ type: 'moved', key: this.key, title: title() });
    this.engine?.say({ type: 'title', title: title() });
  }

  /** the values beside the lines, as often as reading them costs little */
  private showValues() {
    clearTimeout(this.valuesDue);
    if (!this.editor || !this.watched.length) return;
    let cost = 0;
    if (this.engine) this.engine.say({ type: 'values', ids: this.watched });
    else if (!document.hidden) {
      const from = performance.now();
      this.editor.say({ type: 'values', values: this.desmos.values(this.watched) });
      cost = performance.now() - from;
    }
    this.valuesDue = window.setTimeout(() => this.showValues(), Math.max(250, cost * 30));
  }

  // ---- the engine
  private async run() {
    if (this.desmos.product) return this.note('The engine shows graphs of the graphing calculator only.');
    if (this.engine) return this.halt();
    this.engineButton.disabled = true;
    const graph = this.last = this.desmos.sleep();
    this.engine = new Frame<ToEngine, FromEngine>(this.base, 'engine.html', 'Hotplot engine', m => this.fromEngine(m));
    this.over.replaceChildren(this.engine.element);
    this.room.append(this.over);
    this.engine.say({ type: 'start', graph, list: !this.editor, title: title() });
    this.engineButton.setAttribute('aria-pressed', 'true');
    this.editor?.say({ type: 'engine', on: true });
    this.showValues();
  }

  private async halt() {
    this.engineButton.disabled = true;
    let graph = this.last!;
    try { graph = await this.ask('stop'); }
    catch { if (!this.engine) return; this.note('The engine didn’t answer. This is the graph as it was last known.'); }
    this.shut();
    this.desmos.load(graph, true);
  }

  private shut() {
    this.engine?.remove(); this.engine = null;
    this.over.remove(); this.last = null;
    for (const w of this.asked.values()) w.failed(new Error('The engine was stopped'));
    this.asked.clear();
    this.all.classList.remove('hotplot-running');
    this.engineButton.setAttribute('aria-pressed', 'false');
    this.engineButton.disabled = false;
    this.editor?.say({ type: 'engine', on: false });
    this.showValues();
  }

  /** the graph as the engine has it now */
  private ask(type: 'state' | 'stop' = 'state') { return this.answer(turn => ({ type, turn })); }
  private answer(question: (turn: number) => ToEngine) {
    return new Promise<Graph>((done, failed) => {
      const turn = ++this.turn;
      this.asked.set(turn, { done, failed }); this.engine!.say(question(turn));
      setTimeout(() => { if (this.asked.delete(turn)) failed(new Error('The engine doesn’t answer')); }, PATIENCE);
    });
  }

  /** the engine's graph into Desmos, which sleeps on: for saving */
  private async bring() {
    try { this.desmos.load(await this.ask(), true); this.desmos.sleep(); }
    catch (e) { this.note(`Not the engine’s newest state is saved: ${(e as Error).message}`); }
  }
  private async save() { if (this.engine) await this.bring(); this.desmos.save(); }

  private fromEngine(m: FromEngine) {
    if (m.type === 'state') { this.last = m.graph; this.asked.get(m.turn)?.done(m.graph); this.asked.delete(m.turn); }
    else if (m.type === 'edited') { this.last = m.graph; this.editor?.say({ type: 'edited', graph: own(m.graph), selected: null }); }
    else if (m.type === 'save') void this.save();
    else if (m.type === 'picture') void picture(m.url).then(p => this.engine?.say({ type: 'picture', turn: m.turn, picture: p }));
    else if (m.type === 'stats') this.editor?.say({ type: 'engine', on: true, stats: `${m.tick.toFixed(m.tick < 1 ? 2 : 1)} ms per tick` });
    else if (m.type === 'started') { this.engineButton.disabled = false; this.all.classList.add('hotplot-running'); }
    else if (m.type === 'values') this.editor?.say(m);
    else if (m.type === 'failed') {
      this.shut();
      this.desmos.load(m.graph, true);
      this.note(`The engine can’t run here: ${m.why}`);
    }
  }

  private note(text: string) {
    const box = element('div', 'hotplot-note');
    box.setAttribute('role', 'status'); box.textContent = text;
    this.room.append(box);
    setTimeout(() => box.remove(), 8000);
  }

  // ---- the bar between code and graph
  private share = 0.42;
  private width(share: number) {
    this.share = Math.min(Math.max(share, LEAST / innerWidth), 1 - LEAST / innerWidth);
    this.all.style.setProperty('--hotplot-code', `${Math.round(this.share * innerWidth)}px`);
    this.all.style.setProperty('--hotplot-top', `${Math.round(this.home.getBoundingClientRect().top)}px`);
    this.split.setAttribute('aria-valuenow', String(Math.round(this.share * 100)));
  }

  private drag() {
    const s = this.split;
    s.tabIndex = 0;
    s.setAttribute('role', 'separator'); s.setAttribute('aria-label', 'Width of the code'); s.setAttribute('aria-orientation', 'vertical');
    const put = (share: number) => { this.desmos.keeping(() => this.width(share)); localStorage.setItem(SHARE, String(this.share)); };
    const rest = () => { s.classList.remove('hotplot-moving'); this.all.classList.remove('hotplot-moving-now'); };
    s.addEventListener('pointerdown', e => { e.preventDefault(); s.setPointerCapture(e.pointerId); s.classList.add('hotplot-moving'); this.all.classList.add('hotplot-moving-now'); });
    s.addEventListener('pointermove', e => { if (s.hasPointerCapture(e.pointerId)) put(e.clientX / innerWidth); });
    s.addEventListener('lostpointercapture', rest);
    s.addEventListener('dblclick', () => put(0.42));
    s.addEventListener('keydown', e => { const by = { ArrowLeft: -0.02, ArrowRight: 0.02 }[e.key]; if (by) { e.preventDefault(); put(this.share + by); } });
  }
}

/** a picture as Desmos itself gets it */
async function picture(url: string) {
  const e = new Image();
  e.crossOrigin = 'anonymous'; e.src = url;
  try {
    await e.decode();
    return await createImageBitmap(e, { resizeWidth: e.naturalWidth, resizeHeight: e.naturalHeight });
  } catch { return null; }
}

function button(text: string, title: string, press: () => void) {
  const b = Object.assign(document.createElement('button'), { type: 'button', className: 'hotplot-button', textContent: text, title });
  b.setAttribute('aria-pressed', 'false');
  b.addEventListener('click', press);
  return b;
}

const title = () => document.title.split(' | ')[0]!;
/** which graph the page shows: the end of its address, or "new"; with the page in front where it isn't the graphing calculator */
const address = () => { const [, page, graph] = location.pathname.split('/'); return `${page === 'calculator' ? '' : `${page}/`}${graph || 'new'}`; };

async function begin() {
  const base = document.documentElement.dataset.hotplot;
  if (!base) return;
  for (let coding = false;;) {
    const calc = await found(() => window.Calc?.controller && window.Calc.graphpaperBounds && window.Calc);
    const home = await found(() => document.getElementById('graph-container'));
    const header = await found(() => document.querySelector('.dcg-header .align-left-container'));
    const page = new Page(base, new Desmos(calc), home, header);
    if (coding) void page.code();
    await found(() => !page.works());
    coding = page.leave();
  }
}
void begin();
