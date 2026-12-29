// The panel "Performance": what the last five seconds of the running graph cost. engine/src/numbers.rs measures, only while the panel is open.

interface Row { often: number; median: number; mean: number; worst: number; line: number[] }
export interface Numbers {
  tick: Row; work: Row; draw: Row;
  items: number; anew: number; vertices: number; images: number; pictures: number; memory: number; loaded: number;
  dearest: { name: string; ms: number; runs: number }[];
  cost: number; grain: number;
}
export interface Measured { measure(on: boolean): void; numbers(): string }

const EVERY = 500;
const short = (ms: number) => ms >= 100 ? ms.toFixed(0) : ms >= 10 ? ms.toFixed(1) : ms.toFixed(ms >= 0.0995 || !ms ? 2 : 3);
/** below what the browser's clock can tell only the average says something */
export const middle = (r: Row, grain: number) => r.median > grain * 1.5 || !r.mean ? short(r.median) : `~${short(r.mean)}`;
export const bytes = (n: number) => n < 1e6 ? `${(n / 1e3).toFixed(0)} KB` : `${(n / 1e6).toFixed(n < 1e7 ? 1 : 0)} MB`;
const count = (n: number) => n.toLocaleString('en');

const make = <K extends keyof HTMLElementTagNameMap>(tag: K, text = '', name = '') => Object.assign(document.createElement(tag), { textContent: text, className: name });

export class NumbersPanel {
  private timer = 0;
  private places = new Map<string, Element>();
  private readonly all = document.getElementById('numbers-all')!;
  private readonly engine: Measured;
  private readonly failed: () => void;
  constructor(engine: Measured, failed: () => void) { this.engine = engine; this.failed = failed; }

  show(on: boolean) {
    clearInterval(this.timer);
    try { this.engine.measure(on); } catch { if (on) this.failed(); return; }
    if (!on) return;
    if (!this.places.size) this.lay();
    this.timer = window.setInterval(() => this.write(), EVERY);
    this.write();
  }

  private lay() {
    const table = (...rows: HTMLTableRowElement[]) => { const t = make('table'), b = make('tbody'); b.append(...rows); t.append(b); return t; };
    const place = (name: string, tag: 'td' = 'td') => { const e = make(tag); this.places.set(name, e); return e; };
    const row = (title: string, ...cells: Element[]) => { const r = make('tr'), h = make('th', title); h.scope = 'row'; r.append(h, ...cells); return r; };
    const head = make('thead'), names = make('tr');
    names.append(...['Milliseconds', 'median', 'worst', '5 s'].map(t => { const h = make('th', t); h.scope = 'col'; return h; })); head.append(names);
    const times = table(...([['tick', 'Tick'], ['work', 'Working out'], ['draw', 'Drawing']] as const).map(([k, title]) => {
      const cell = make('td');
      cell.innerHTML = '<svg viewBox="0 0 76 18" preserveAspectRatio="none" aria-hidden="true"><polyline/></svg>';
      this.places.set(`${k} line`, cell.querySelector('polyline')!);
      return row(title, place(`${k} middle`), place(`${k} worst`), cell);
    }));
    times.prepend(head);
    const dear = make('table'); this.places.set('dearest', dear);
    this.all.replaceChildren(
      table(row('Ticks a second', place('ticks')), row('Frames a second', place('frames'))), make('h3'), times, make('h3'),
      table(row('Items', place('items')), row('Worked out anew in the last tick', place('anew')), row('Vertices drawn', place('vertices')), row('Pictures drawn', place('images')), row('Memory of the pictures', place('memory')), row('Loading the graph', place('loaded'))),
      make('h3', 'Costs most, ms a frame'), dear, Object.assign(make('p', '', 'note'), { id: 'numbers-cost' }));
  }

  private write() {
    let n: Numbers | null;
    try { n = JSON.parse(this.engine.numbers()) as Numbers | null; } catch { return this.failed(); }
    if (!n) return;
    const put = (name: string, text: string) => { const e = this.places.get(name)!; if (e.textContent !== text) e.textContent = text; };
    put('ticks', n.tick.often.toFixed(0)); put('frames', n.draw.often.toFixed(0));
    for (const k of ['tick', 'work', 'draw'] as const) {
      const r = n[k], most = Math.max(...r.line, 1e-9);
      put(`${k} middle`, middle(r, n.grain)); put(`${k} worst`, short(r.worst));
      this.places.get(`${k} line`)!.setAttribute('points', r.line.map((v, i) => `${(i / (r.line.length - 1) * 74 + 1).toFixed(1)},${(17 - v / most * 16).toFixed(1)}`).join(' '));
    }
    put('items', count(n.items)); put('anew', count(n.anew)); put('vertices', count(n.vertices)); put('images', count(n.images));
    put('memory', `${bytes(n.memory)}${n.pictures ? ` (${count(n.pictures)})` : ''}`); put('loaded', `${short(n.loaded)} ms`);
    const frames = Math.max(n.draw.often, 1e-9), body = make('tbody');
    body.append(...n.dearest.map(d => { const r = make('tr'), h = make('th', d.name, 'name'); h.scope = 'row'; h.title = d.name; r.append(h, make('td', short(d.ms / frames))); return r; }));
    if (!n.dearest.length) { const r = make('tr'); r.append(make('td', 'Nothing is worked out just now.')); (r.firstChild as HTMLElement).style.textAlign = 'left'; body.append(r); }
    this.places.get('dearest')!.replaceChildren(body);
    document.getElementById('numbers-cost')!.textContent = `Measuring takes ${n.cost < 0.01 ? 'less than 0.01' : `about ${short(n.cost)}`} ms a frame; closed, nothing.${n.grain > 0.01 ? ` The browser’s clock has steps of ${+n.grain.toPrecision(1)} ms: ~ is an average.` : ''}`;
  }
}
