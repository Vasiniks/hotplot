// The panel "Video": takes frames of the graph, one step of it for each, shows them, and has them written into a file.
// Each is packed as a PNG as soon as it is there; only so many wait for that at once.
import type { Kind, Order, Said } from './files.worker.ts';
import { fileName, values } from './formats.ts';
import type { Taken } from './frames.worker.ts';
import { bytes } from './numbers.ts';

/** engine/src/web.rs */
export interface Filmed { film_things(): string; film_begin(how: string): void; film_step(how: string): string | undefined; film_end(): void }
interface Things {
  ticker: boolean; plays: boolean; own: number;
  sliders: { name: string; shown: string; now: number; from: number; to: number; step: number | null }[];
  actions: { id: string; shown: string }[];
  range: [number, number, number, number]; /** a graph of Desmos 3D: all of its box is seen */ space: boolean; size: [number, number]; most: number; waits: boolean;
}
interface Frame { png: Blob; small: Blob; url?: string }

const WIDE = 60, WAIT = 15000, AT_ONCE = 6;
const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const input = (id: string) => $<HTMLInputElement>(`film-${id}`), select = (id: string) => $<HTMLSelectElement>(`film-${id}`), button = (id: string) => $<HTMLButtonElement>(`film-${id}`);
const words = (e: unknown) => String((e as Error)?.message ?? e);
const even = (n: number) => Math.max(2, Math.round(n / 2) * 2);
const pause = (ms: number) => new Promise(done => setTimeout(done, ms));
const plural = (n: number) => `${n} frame${n === 1 ? '' : 's'}`;

/** pictures go to these in turn */
class Packers {
  private workers: Worker[] = [];
  private waiting = new Map<number, { done: (t: Taken) => void; failed: (why: Error) => void }>();
  private next = 0;
  private free: (() => void)[] = [];
  constructor() {
    this.workers = Array.from({ length: Math.min(4, Math.max(1, (navigator.hardwareConcurrency || 2) - 1)) }, () => {
      const w = new Worker('frames.worker.js', { type: 'module' });
      w.onmessage = (e: MessageEvent<Taken>) => { const { id, why } = e.data, job = this.waiting.get(id); this.waiting.delete(id); if (why) job?.failed(new Error(why)); else job?.done(e.data); this.free.shift()?.(); };
      w.onerror = e => { for (const job of this.waiting.values()) job.failed(new Error(e.message || 'A frame could not be packed.')); this.waiting.clear(); for (const f of this.free.splice(0)) f(); };
      return w;
    });
  }
  /** until there is room for one more */
  async room() { while (this.waiting.size >= AT_ONCE) await new Promise<void>(done => this.free.push(done)); }
  pack(bitmap: ImageBitmap): Promise<Taken> {
    const id = this.next++;
    return new Promise((done, failed) => { this.waiting.set(id, { done, failed }); this.workers[id % this.workers.length]!.postMessage({ id, bitmap }, [bitmap]); });
  }
  end() { for (const w of this.workers) w.terminate(); }
}

export class FilmPanel {
  title = 'graph';
  private readonly engine: Filmed;
  private readonly canvas: HTMLCanvasElement;
  private things!: Things;
  private frames: Frame[] = [];
  private size = [0, 0];                                      // of the frames that are there
  private chosen = 0;
  private stopped = false;
  private taking = false;
  private writer: Worker | null = null;
  private playing = 0;
  private asked = 0;                                          // the last question about formats
  private can = { mp4: true, webm: true };
  private known = false;                                      // the fields were filled once
  private file = '';
  private named = false;                                      // the name was typed

  constructor(engine: Filmed, canvas: HTMLCanvasElement) {
    this.engine = engine; this.canvas = canvas;
    for (const id of ['from', 'range']) select(id).onchange = () => this.fields();
    select('slider').onchange = () => this.slider();
    input('width').onchange = () => { const [w, h] = this.things.size; input('width').value = String(even(+input('width').value || w)); if (!this.shaped) input('height').value = String(even(+input('width').value * h / w)); void this.ask(); };
    input('height').onchange = () => { this.shaped = true; input('height').value = String(even(+input('height').value || this.things.size[1])); void this.ask(); };
    input('fps').onchange = () => { this.told(); this.sum(); void this.ask(); };
    select('kind').onchange = () => this.told();
    input('name').oninput = () => { this.named = true; };
    button('take').onclick = () => { if (this.taking) this.stopped = true; else void this.take(); };
    button('play').onclick = () => this.play(!this.playing);
    button('delete').onclick = () => this.drop(this.chosen);
    button('clear').onclick = () => { this.clear(); input('width').focus(); };
    button('save').onclick = () => void this.save();
    button('stop').onclick = () => this.cancel();
    const strip = $('film-strip');
    strip.onscroll = () => this.strip();
    strip.onclick = e => { const k = (e.target as HTMLElement).dataset.k; if (k) { this.play(false); this.choose(Number(k)); } };
    strip.onkeydown = e => {
      const to = { ArrowLeft: this.chosen - 1, ArrowRight: this.chosen + 1, Home: 0, End: this.frames.length - 1, PageUp: this.chosen - 10, PageDown: this.chosen + 10 }[e.key];
      if (to !== undefined) { e.preventDefault(); this.play(false); this.choose(to); }
      else if (e.key === 'Delete' || e.key === 'Backspace') { e.preventDefault(); this.drop(this.chosen); }
      else if (e.key === ' ' || e.key === 'Enter') { e.preventDefault(); this.play(!this.playing); }
    };
  }
  private shaped = false;                                     // the height was typed: it no longer follows the width

  /** the panel was opened or shut */
  show(on: boolean) {
    if (!on) { this.play(false); this.stopped = true; return; }
    this.look();
    if (!this.named) input('name').value = fileName(this.title);
    void this.ask();
  }
  busy() { return this.taking; }
  /** the engine is gone, or there is another one */
  end() { this.stopped = true; this.cancel(); this.play(false); this.clear(); }

  // ---- what is asked

  private look() {
    const t = this.things = JSON.parse(this.engine.film_things()) as Things;
    const fill = (s: HTMLSelectElement, all: [string, string][]) => { const was = s.value; s.replaceChildren(...all.map(([v, text]) => new Option(text, v))); if (all.some(a => a[0] === was)) s.value = was; };
    const slider = select('slider').value;
    fill(select('slider'), t.sliders.map(s => [s.name, s.shown]));
    fill(select('action'), t.actions.map(a => [a.id, a.shown]));
    const there = { ticks: t.ticker || t.plays, slider: t.sliders.length > 0, action: t.actions.length > 0, hand: true };
    const why = { ticks: 'nothing runs', slider: 'there is none', action: 'there is none', hand: '' };
    const names = { ticks: 'the running graph', slider: 'a slider', action: 'an action', hand: 'one by one, by hand' };
    for (const o of select('from').options) { const k = o.value as keyof typeof there; o.disabled = !there[k]; o.text = there[k] ? names[k] : `${names[k]} (${why[k]})`; }
    if (!this.known || select('from').selectedOptions[0]?.disabled) select('from').value = (['ticks', 'slider', 'action', 'hand'] as const).find(k => there[k])!;
    if (!this.known) {
      const k = devicePixelRatio;
      input('width').value = String(even(t.size[0] * k)); input('height').value = String(even(t.size[1] * k));
      input('fps').value = String(+(t.ticker ? t.own : 30).toFixed(2));
      ['left', 'right', 'bottom', 'top'].forEach((id, i) => { input(id).value = String(+t.range[i]!.toPrecision(6)); });
    }
    if (!this.known || select('slider').value !== slider) this.slider();
    this.known = true;
    this.fields();
  }
  private slider() {
    const s = this.things.sliders.find(s => s.name === select('slider').value);
    if (!s) return;
    input('a').value = String(s.from); input('b').value = String(s.to); input('step').value = String(+(s.step ?? (s.to - s.from) / 100).toPrecision(6));
  }
  private fields() {
    const from = select('from').value, own = select('range').value;
    for (const e of document.querySelectorAll<HTMLElement>('#film [data-for]')) e.hidden = !e.dataset.for!.split(' ').some(w => w === from || w === own);
    input('count').placeholder = from === 'ticks' ? 'until stopped' : '';
    if (from === 'action' && !input('count').value) input('count').value = '10';
    // all frames of a film are of one size
    for (const id of ['width', 'height']) input(id).disabled = this.frames.length > 0;
    if (this.frames.length) { input('width').value = String(this.size[0]); input('height').value = String(this.size[1]); }
    if (this.things?.space) select('range').closest<HTMLElement>('.row')!.hidden = true;
    this.label(); this.told();
  }
  private label() { button('take').textContent = this.taking ? 'Stop' : select('from').value === 'hand' ? 'Take this frame' : 'Take frames'; }
  private note(text: string, wrong = false) { const n = $('film-note'); n.textContent = text; n.classList.toggle('wrong', wrong); }
  private get fps() { const f = +input('fps').value; return f >= 0.1 && f <= 240 ? f : 30; }

  /** the steps that were asked for, the first for the picture at the beginning; or what is wrong */
  private *steps(): Generator<object> {
    const from = select('from').value, count = +input('count').value || (from === 'ticks' ? Infinity : 1);
    if (from === 'slider') for (const v of values(+input('a').value, +input('b').value, +input('step').value)) yield { set: { [select('slider').value]: String(v) } };
    else if (from === 'hand') yield {};
    else for (let k = 0; k < count; k++) yield !k ? {} : from === 'ticks' ? { tick: 1000 / this.fps } : { act: select('action').value };
  }
  private wrong(): [string, string] | null {
    const n = (id: string) => input(id).value.trim() === '' ? NaN : +input(id).value, from = select('from').value;
    for (const id of ['width', 'height']) if (!(n(id) >= 16 && n(id) <= this.things.most)) return [id, `Width and height go from 16 to ${this.things.most}.`];
    if (!(n('fps') >= 0.1 && n('fps') <= 240)) return ['fps', 'Frames a second go from 0.1 to 240.'];
    if (from === 'slider' && !values(n('a'), n('b'), n('step')).length) return ['step', 'The slider wants a beginning, an end and a step.'];
    if ((from === 'action' || from === 'ticks' && input('count').value) && !(n('count') >= 1)) return ['count', 'One frame or more.'];
    if (select('range').value === 'own') { if (!(n('right') > n('left'))) return ['right', 'The right end is greater than the left one.']; if (!(n('top') > n('bottom'))) return ['top', 'The upper end is greater than the lower one.']; }
    return null;
  }

  // ---- taking

  private async take() {
    // the graph may have been changed since the panel was opened
    this.look();
    for (const e of document.querySelectorAll('#film [aria-invalid]')) e.removeAttribute('aria-invalid');
    const wrong = this.wrong();
    if (wrong) { input(wrong[0]).setAttribute('aria-invalid', 'true'); input(wrong[0]).focus(); return this.note(wrong[1], true); }
    this.play(false);
    this.taking = true; this.stopped = false;
    this.label(); $<HTMLFieldSetElement>('film-how').disabled = true; this.writing();
    const width = +input('width').value, height = +input('height').value, own = select('range').value === 'own';
    const before = this.frames.length, packers = new Packers(), all: Promise<void>[] = [], fresh: Frame[] = [];
    let count = 0, said = '', failed = '';
    try {
      for (const end = Date.now() + WAIT; this.things.waits && Date.now() < end && !this.stopped; await pause(100)) { this.note('Waiting for the pictures of the graph.'); this.things = JSON.parse(this.engine.film_things()) as Things; }
      if (this.things.waits) said = 'Some pictures of the graph have not come yet.';
      const steps = [...(+input('count').value || select('from').value !== 'ticks' ? this.steps() : [])], endless = steps.length ? null : this.steps();
      this.engine.film_begin(JSON.stringify({ width, height, scale: width / this.things.size[0], range: own ? ['left', 'right', 'bottom', 'top'].map(id => +input(id).value) : null }));
      if (select('from').value !== 'hand') document.body.classList.add('taking');
      this.size = [width, height];
      let shown = 0;
      for (const step of endless ?? steps) {
        await packers.room();
        if (this.stopped || failed) break;
        // the picture is only there until the browser gets its turn: it is copied at once
        const error = this.engine.film_step(JSON.stringify(step)), bitmap = createImageBitmap(this.canvas), k = count++;
        if (error) said = `The action is in error: ${error}`;
        const packed = bitmap.then(b => packers.pack(b)).then(t => { fresh[k] = { png: t.png!, small: t.small! }; }, e => { failed ||= words(e); });
        all.push(packed);
        await bitmap;
        if (performance.now() - shown > 100) { shown = performance.now(); this.note(endless ? plural(count) : `${count} of ${steps.length}`); await pause(0); }
      }
    } catch (e) { failed = words(e); }
    try { this.engine.film_end(); } catch { /* it has stopped, and said so */ }
    document.body.classList.remove('taking');
    await Promise.all(all);
    packers.end();
    // one that failed ends the film there
    const gap = fresh.findIndex(f => !f), good = gap < 0 ? fresh : fresh.slice(0, gap);
    this.frames.push(...good);
    this.taking = false; $<HTMLFieldSetElement>('film-how').disabled = false; this.writing();
    this.note(failed ? `${failed}${good.length ? ` ${plural(good.length)} were taken.` : ''}` : said, !!failed || !!said);
    this.changed(good.length ? (select('from').value === 'hand' ? this.frames.length - 1 : before) : this.chosen);
  }

  // ---- the frames

  private changed(chosen: number) {
    $('film-taken').hidden = !this.frames.length;
    this.fields(); this.sum();
    $('film-strip').firstElementChild!.replaceChildren();
    this.choose(chosen);
    void this.ask();
  }
  private sum() { $('film-sum').textContent = `${plural(this.frames.length)}, ${(this.frames.length / this.fps).toFixed(2)} s, ${this.size.join(' × ')}, ${bytes(this.frames.reduce((n, f) => n + f.png.size, 0))}`; }
  private choose(k: number, seen = true) {
    if (!this.frames.length) return;
    this.chosen = Math.min(Math.max(k, 0), this.frames.length - 1);
    const strip = $('film-strip'), x = this.chosen * WIDE;
    if (seen && (x < strip.scrollLeft || x + WIDE > strip.scrollLeft + strip.clientWidth)) strip.scrollLeft = x - strip.clientWidth / 2 + WIDE / 2;
    this.strip();
    void this.picture(this.frames[this.chosen]!);
  }
  private async picture(f: Frame) {
    const b = await createImageBitmap(f.small), c = $<HTMLCanvasElement>('film-seen');
    if (f === this.frames[this.chosen]) {
      if (c.width !== b.width || c.height !== b.height) { c.width = b.width; c.height = b.height; }
      c.getContext('2d')!.drawImage(b, 0, 0);
      c.setAttribute('aria-label', `Frame ${this.chosen + 1}`);
    }
    b.close();
  }
  /** only those in sight are there */
  private strip() {
    const strip = $('film-strip'), row = strip.firstElementChild as HTMLElement;
    row.style.width = `${this.frames.length * WIDE + 2}px`;
    const from = Math.max(0, Math.floor(strip.scrollLeft / WIDE) - 3), to = Math.min(this.frames.length, Math.ceil((strip.scrollLeft + strip.clientWidth) / WIDE) + 3);
    const there = new Map([...row.children].map(e => [Number((e as HTMLElement).dataset.k), e as HTMLImageElement]));
    for (const [k, e] of there) if (k < from || k >= to) { e.remove(); const f = this.frames[k]; if (f?.url) { URL.revokeObjectURL(f.url); delete f.url; } }
    for (let k = from; k < to; k++) {
      let e = there.get(k);
      if (!e) {
        const f = this.frames[k]!;
        e = Object.assign(new Image(), { src: f.url ??= URL.createObjectURL(f.small), alt: `Frame ${k + 1}`, id: `film-frame-${k}` });
        e.dataset.k = String(k); e.style.left = `${k * WIDE + 3}px`;
        e.setAttribute('role', 'option'); e.setAttribute('aria-setsize', String(this.frames.length)); e.setAttribute('aria-posinset', String(k + 1));
        row.append(e);
      }
      e.setAttribute('aria-selected', String(k === this.chosen));
    }
    strip.setAttribute('aria-activedescendant', `film-frame-${this.chosen}`);
  }
  private drop(k: number) {
    if (this.taking || this.writer || !this.frames[k]) return;
    this.play(false);
    const [gone] = this.frames.splice(k, 1);
    if (gone!.url) URL.revokeObjectURL(gone!.url);
    this.changed(k);
    if (!this.frames.length) button('take').focus();
  }
  private clear() {
    if (this.writer) return;
    this.play(false);
    for (const f of this.frames.splice(0)) if (f.url) URL.revokeObjectURL(f.url);
    this.forget(); this.note(''); this.changed(0);
  }
  private play(on: boolean) {
    cancelAnimationFrame(this.playing); this.playing = 0;
    button('play').textContent = on ? 'Pause' : 'Play';
    if (!on || !this.frames.length) return;
    const first = this.chosen >= this.frames.length - 1 ? 0 : this.chosen, since = performance.now();
    const next = () => {
      const k = first + Math.floor((performance.now() - since) / 1000 * this.fps);
      if (k >= this.frames.length) { this.choose(this.frames.length - 1); return this.play(false); }
      if (k !== this.chosen) this.choose(k);
      this.playing = requestAnimationFrame(next);
    };
    this.playing = requestAnimationFrame(next);
  }

  // ---- the file

  /** which videos this browser can write in this size */
  private async ask() {
    const turn = ++this.asked, order: Order = { type: 'can', width: this.frames.length ? this.size[0]! : +input('width').value, height: this.frames.length ? this.size[1]! : +input('height').value, fps: this.fps };
    if (!this.frames.length) return;
    const w = new Worker('files.worker.js', { type: 'module' });
    const said = await new Promise<Said | null>(done => { w.onmessage = (e: MessageEvent<Said>) => done(e.data); w.onerror = () => done(null); w.postMessage(order); });
    w.terminate();
    if (turn !== this.asked) return;
    this.can = said?.type === 'can' ? said : { mp4: false, webm: false };
    const kind = select('kind');
    for (const o of kind.options) if (o.value === 'mp4' || o.value === 'webm') { const name = o.value === 'mp4' ? 'MP4' : 'WebM'; o.disabled = !this.can[o.value]; o.text = this.can[o.value] ? name : `${name} (not in this browser)`; }
    if (kind.selectedOptions[0]!.disabled) kind.value = this.can.webm ? 'webm' : 'gif';
    this.told();
  }
  /** what is to be known about the format, before it is written */
  private told() {
    const kind = select('kind').value, why = $('film-why'), t = this.things;
    const gif = kind === 'gif' && this.fps > 50;
    why.textContent = gif ? 'A GIF has at most 50 frames a second.' : !this.can.mp4 && kind !== 'gif' ? `This browser can’t write MP4 (H.264) in this size.${this.can.webm ? ' WebM is the nearest to it.' : ''}` : '';
    why.classList.toggle('wrong', gif);
    button('save').disabled = gif || this.taking || !!this.writer;
    const own = $('film-own');
    own.hidden = !(t?.ticker && select('from').value === 'ticks' && Math.abs(t.own - this.fps) > 0.01);
    if (!own.hidden) own.textContent = `By itself this graph runs at ${+t.own.toFixed(2)} a second.`;
  }
  private writing() {
    const on = !!this.writer;
    button('stop').hidden = $('film-progress').hidden = !on;
    for (const id of ['delete', 'clear']) button(id).disabled = on || this.taking;
    button('take').disabled = on; select('kind').disabled = on;
    this.told();
  }
  private forget() { const a = $<HTMLAnchorElement>('film-file'); a.hidden = true; if (this.file) URL.revokeObjectURL(this.file); this.file = ''; }
  private cancel() {
    this.writer?.terminate(); this.writer = null;
    this.writing();
  }
  private async save() {
    if (this.writer || this.taking || !this.frames.length) return;
    this.play(false); this.forget();
    const kind = select('kind').value as Kind | 'png', name = fileName(input('name').value), [width, height] = this.size as [number, number];
    if (kind === 'png') return this.give(this.frames[this.chosen]!.png, `${name}.png`);
    const w = this.writer = new Worker('files.worker.js', { type: 'module' }), bar = $<HTMLProgressElement>('film-progress'), pngs = this.frames.map(f => f.png);
    bar.max = pngs.length; bar.value = 0;
    this.writing(); button('stop').focus();
    const over = () => { if (this.writer === w) { this.cancel(); button('save').focus(); } };
    const failed = (why: string) => { over(); $('film-why').textContent = why; $('film-why').classList.add('wrong'); };
    w.onerror = e => failed(e.message || 'The file could not be written.');
    w.onmessage = (e: MessageEvent<Said>) => {
      const m = e.data;
      if (m.type === 'progress') bar.value = m.done;
      else if (m.type === 'failed') failed(m.why);
      else if (m.type === 'done') { over(); this.give(m.file, `${name}.${kind === 'apng' ? 'png' : kind}`); }
    };
    w.postMessage({ type: 'write', kind, pngs, fps: this.fps, width, height, name } satisfies Order);
  }
  /** into the downloads; the link stays, should the browser have asked first */
  private give(file: Blob, name: string) {
    const a = $<HTMLAnchorElement>('film-file');
    this.forget();
    a.href = this.file = URL.createObjectURL(file);
    a.download = name; a.textContent = `${name}, ${bytes(file.size)}`; a.hidden = false;
    a.click();
  }
}
