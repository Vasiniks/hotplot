// The engine in a page against the desktop program: the same graphs, steps and sizes; and what only a page has.
//   node web/test.mjs [--only name] [--game graph.json]
// Wants web/build.mjs and `cargo build --release` first. Pictures stay in <temp>/hotplot-web-test: a.page.png, a.desk.png, a.off.png (what differs, white is the same).
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { mayRun, playwright, turn } from '../tools/desmos.mjs';
import { readPng, writePng } from '../tools/png.mjs';

const args = process.argv.slice(2);
const option = name => { const i = args.indexOf(name); return i < 0 ? null : args.splice(i, 2)[1]; };
const only = option('--only'), game = option('--game');
const here = path.dirname(fileURLToPath(import.meta.url)), out = path.join(os.tmpdir(), 'hotplot-web-test');
// (HOTPLOT_PROGRAMS: the folder of programs that were built elsewhere)
const exe = path.join(process.env.HOTPLOT_PROGRAMS ?? path.join(here, '../target/release'), 'hotplot-engine' + (process.platform === 'win32' ? '.exe' : ''));
for (const f of [exe, path.join(here, 'dist/engine_bg.wasm')]) if (!fs.existsSync(f)) throw new Error(`${f} is missing: build it first`);
fs.mkdirSync(out, { recursive: true });

// ---------------------------------------------------------------- graphs

writePng(path.join(out, 'dot.png'), { width: 2, height: 2, data: Buffer.from([200, 30, 30, 255, 30, 200, 30, 255, 30, 30, 200, 255, 200, 200, 30, 128]) });
const DOT = fs.readFileSync(path.join(out, 'dot.png'));
const view = { viewport: { xmin: -10, xmax: 10, ymin: -9, ymax: 9 } };
const colors = ['#c74440', '#2d70b3', '#388c46', '#6042a6', '#fa7e19', '#000000'];
const graph = (list, ticker) => ({ version: 11, graph: view, expressions: { list: list.map((e, i) => ({ type: 'expression', id: String(i + 1), color: colors[i % 6], ...(typeof e === 'string' ? { latex: e } : e) })), ...(ticker && { ticker }) } });
const CASES = {
  curves: { graph: graph(['y=\\sin\\left(ax\\right)', { latex: 'a=2', slider: { hardMin: true, hardMax: true, min: '0', max: '5' } }, 'r=3+\\cos\\left(5\\theta\\right)', 'y<-\\frac{x^{2}}{8}-3', { latex: '\\left(t,t^{2}\\right)', parametricDomain: { min: '-2', max: '2' }, lineStyle: 'DASHED' }, 'x^{2}+y^{2}=64']) },
  shapes: { graph: graph([{ latex: '\\operatorname{polygon}\\left(\\left(-6,-4\\right),\\left(-1,-4\\right),\\left(-3,2\\right)\\right)', fillOpacity: '0.4' }, { latex: 'P=\\left(3,2\\right)', showLabel: true, label: 'a point: ${b}', labelSize: '2' }, 'b=\\left[1,2,3\\right]', { latex: '\\left(b,-b\\right)', points: true, lines: true, pointStyle: 'OPEN' }, { type: 'text', text: 'A note\nof two lines äöü' }, { type: 'table', columns: [{ latex: 'x_{1}', values: ['1', '2'], id: 'x' }, { latex: 'y_{1}', values: ['5', '7'], id: 'y', color: '#2d70b3' }] }, { type: 'image', image_url: 'data:image/png;base64,' + DOT.toString('base64'), name: 'dot', width: '3', height: '2', center: '\\left(-5,6\\right)', angle: '0.3', opacity: '0.7' }]) },
  ticker: {
    graph: graph(['a=0', 'b=0', 'L=\\left[\\right]', { latex: '\\operatorname{polygon}\\left(\\left(-3,-3\\right),\\left(3,-3\\right),\\left(3,3\\right),\\left(-3,3\\right)\\right)', fill: true, clickableInfo: { enabled: true, latex: 'b\\to b+1' } }, { latex: '\\left(5\\cos\\left(\\frac{a}{500}\\right),5\\sin\\left(\\frac{a}{500}\\right)\\right)', pointSize: '20' }, 'R=\\operatorname{random}\\left(3,a\\right)'], { handlerLatex: 'a\\to a+\\operatorname{dt},L\\to\\operatorname{join}\\left(L\\left[-5...\\right],a\\right)', open: true, playing: true }),
    steps: [{ tick: 16, times: 40 }, { click: [1, 1] }, { tick: 33, times: 3 }],
  },
  wide: { graph: graph(['y=\\frac{1}{x}', 'c=\\left\\{x>0:1,2\\right\\}']), scale: 1.5, steps: [{ press: 'Graph Settings' }, { move: [600, 500] }] },
};
// graphs of the other calculators, recorded on their pages
for (const name of ['space', 'geometry-tools']) CASES[name] = { graph: JSON.parse(fs.readFileSync(path.join(here, `../../tests/graphs/${name}.json`), 'utf8')) };
CASES.space.steps = [{ mouse: [[620, 420], [700, 380]] }, { wheel: [700, 300, 2] }];
if (game) CASES.game = { file: game, size: [1300, 800], steps: [{ tick: 16, times: 60 }] };

// ---------------------------------------------------------------- the page

const kinds = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.json': 'application/json' };
let asked = 0, healed = false;
const server = http.createServer((q, a) => {
  const p = decodeURIComponent(new URL(q.url, 'http://x').pathname);
  if (p === '/favicon.ico') return a.writeHead(204).end();
  // a server that lets nobody else read its pictures, until it is healed
  if (p === '/closed.png') { asked++; return a.writeHead(200, { 'content-type': 'image/png', ...(healed && { 'access-control-allow-origin': '*' }) }).end(DOT); }
  const f = p.startsWith('/graphs/') ? path.join(out, p.slice(8)) : path.join(here, p === '/' ? 'index.html' : p);
  if (!fs.existsSync(f)) return a.writeHead(404).end();
  a.writeHead(200, { 'content-type': kinds[path.extname(f)] || 'application/octet-stream' });
  fs.createReadStream(f).pipe(a);
}).listen(0);
await new Promise(r => server.once('listening', r));
const url = `http://localhost:${server.address().port}/`, other = `http://127.0.0.1:${server.address().port}/`;

mayRun();
const free = await turn();
// the whole browser, not its small headless one, which has no WebGPU
const browser = await playwright().chromium.launch({ headless: true, channel: 'chromium' });
let bad = 0, checks = 0;
const check = (yes, what) => { checks++; if (!yes) bad++; console.log(`${yes ? 'ok  ' : 'BAD '} ${what}`); };
const same = (a, b, what) => check(JSON.stringify(a) === JSON.stringify(b), `${what}${JSON.stringify(a) === JSON.stringify(b) ? '' : `: ${JSON.stringify(a)?.slice(0, 300)}, not ${JSON.stringify(b)?.slice(0, 300)}`}`);

/** a page with the engine in it. What is said on its console that isn't expected is an error */
async function open(state, { card = 'webgpu', size = [1000, 600], scale = 1, options = {}, expected = /powerPreference|GL Driver Message/, touch = false } = {}) {
  const context = await browser.newContext({ viewport: { width: size[0], height: size[1] }, deviceScaleFactor: scale, hasTouch: touch });
  const page = await context.newPage();
  page.on('pageerror', e => check(false, `an error in the page: ${e.message}`));
  page.on('console', m => { if (['error', 'warning'].includes(m.type()) && !expected.test(m.text())) check(false, `said on the console: ${m.text().slice(0, 300)}`); });
  await page.addInitScript(card => {
    if (card !== 'webgpu') Object.defineProperty(Navigator.prototype, 'gpu', { get: () => undefined });
    if (card === 'none') { const get = HTMLCanvasElement.prototype.getContext; HTMLCanvasElement.prototype.getContext = function (kind, ...more) { return kind === '2d' ? get.call(this, kind, ...more) : null; }; }
    // what is listened to and waited for
    window.open_ = { listeners: 0, frames: 0 };
    const { addEventListener: add, removeEventListener: remove } = EventTarget.prototype;
    // (one on a graphics device goes with it)
    const ours = t => t !== undefined && t.constructor?.name === 'GPUDevice' ? 0 : 1;
    EventTarget.prototype.addEventListener = function (...a) { open_.listeners += ours(this); return add.apply(this, a); };
    EventTarget.prototype.removeEventListener = function (...a) { open_.listeners -= ours(this); return remove.apply(this, a); };
    const frame = window.requestAnimationFrame;
    window.requestAnimationFrame = f => { open_.frames++; return frame(f); };
  }, card);
  const file = `${Math.random().toString(36).slice(2)}.json`;
  fs.writeFileSync(path.join(out, file), typeof state === 'string' ? state : JSON.stringify(state));
  await page.goto(`${url}?graph=graphs/${file}&options=${encodeURIComponent(JSON.stringify({ playing: false, ...options }))}`);
  await page.waitForFunction(() => window.engine || !document.getElementById('problem').hidden, null, { timeout: 60000 });
  fs.unlinkSync(path.join(out, file));
  if (card !== 'none') await page.evaluate(() => { window.told = 0; engine.on_change(() => told++); });
  const e = {
    page,
    state: async () => JSON.parse(await page.evaluate(() => engine.state())),
    latex: async id => (await e.state()).expressions.list.find(x => x.id === id)?.latex,
    value: async f => JSON.parse(await page.evaluate(f => engine.value(f), f)).value,
    told: () => page.evaluate(() => told),
    rest: (ms = 500) => page.waitForTimeout(ms),
    stats: () => page.evaluate(() => engine.stats()),
    close: () => context.close(),
  };
  return e;
}

/** how far two pictures are apart: the mean of 255, and how many of the pixels by more than 32; the difference as a picture */
function apart(a, b, file) {
  const [p, q] = [readPng(a), readPng(b)];
  if (p.width !== q.width || p.height !== q.height) return { mean: 255, far: 1, sizes: [p.width, p.height, q.width, q.height] };
  const off = Buffer.alloc(p.data.length, 255);
  let sum = 0, far = 0;
  for (let i = 0; i < p.data.length; i += 4) {
    const d = Math.max(...[0, 1, 2].map(k => Math.abs(p.data[i + k] - q.data[i + k])));
    sum += d;
    if (d > 32) far++;
    for (let k = 0; k < 3; k++) off[i + k] = 255 - Math.min(255, d * 4);
  }
  writePng(file, { ...p, data: off });
  return { mean: sum / (p.data.length / 4), far: far / (p.data.length / 4) };
}

// ---------------------------------------------------------------- tests

const TESTS = {
  /** the same picture and the same graph as on the desktop, after the same steps */
  async pictures(card) {
    for (const [name, { graph, file, steps = [], size = [1000, 600], scale = 1 }] of Object.entries(CASES)) {
      const at = path.join(out, `${name}.json`), script = path.join(out, `${name}.steps.json`), [desk, web, off] = ['desk', `${card}`, `${card}.off`].map(k => path.join(out, `${name}.${k}.png`));
      fs.writeFileSync(at, graph ? JSON.stringify(graph) : fs.readFileSync(file));
      fs.writeFileSync(script, JSON.stringify([...steps, { state: `${name}.after` }]));
      execFileSync(exe, ['shot', at, desk, '--panel', 'yes', '--window', size.join('x'), '--scale', String(scale), '--script', script], { stdio: ['ignore', 'ignore', 'pipe'] });
      const e = await open(fs.readFileSync(at, 'utf8'), { card, size, scale });
      if (graph === undefined || JSON.stringify(graph).includes('image_url')) await e.page.waitForFunction(() => engine.stats().pictures > 0, null, { timeout: 60000 });
      if (file) await e.rest(5000);
      await e.page.evaluate(s => engine.step(s), JSON.stringify(steps));
      await e.rest();
      await e.page.screenshot({ path: web });
      const far = apart(web, desk, off);
      check(far.mean < 0.6 && far.far < 0.004, `${name}: as on the desktop (${far.mean.toFixed(3)} of 255 off, ${(far.far * 100).toFixed(3)}% by more than 32${far.sizes ? `, sizes ${far.sizes}` : ''})`);
      const theirs = JSON.parse(fs.readFileSync(path.join(out, `${name}.after.json`), 'utf8')), mine = await e.state();
      delete theirs.expressions.ticker?.playing; delete mine.expressions.ticker?.playing;
      check(JSON.stringify(mine) === JSON.stringify(theirs), `${name}: the graph is the same as on the desktop after ${steps.length} steps`);
      const again = await e.page.evaluate(() => { const s = engine.state(); engine.load(s); return engine.state() === s; });
      check(again, `${name}: state, load, state`);
      const s = await e.stats();
      check(card === 'webgl' ? /\(gl\)/.test(s.drawnWith) : /webgpu/.test(s.drawnWith), `${name}: drawn with ${s.drawnWith.trim()}`);
      // (how a graph in space is turned belongs to it)
      same(await e.told(), name === 'space' ? 1 : 0, `${name}: nobody else changed it by hand`);
      await e.close();
    }
  },

  /** tones: silent until their button is pressed, then with the strengths Desmos uses (tools/tones.mjs) */
  async sound(card) {
    const e = await open(graph([{ latex: 'g=440' }, { latex: 'v=0.5' }, { latex: '\\operatorname{tone}\\left(g,v\\right)' }, { latex: 'T=\\operatorname{tone}\\left(\\left[200,300\\right],1\\right)', hidden: true }]), { card }), { page } = e;
    await page.evaluate(() => {
      window.plays = new Set(); window.contexts = 0;
      const start = OscillatorNode.prototype.start, stop = OscillatorNode.prototype.stop, connect = AudioNode.prototype.connect;
      OscillatorNode.prototype.start = function (...a) { plays.add(this); return start.apply(this, a); };
      OscillatorNode.prototype.stop = function (...a) { plays.delete(this); return stop.apply(this, a); };
      AudioNode.prototype.connect = function (to, ...a) { this.goes = to; return connect.call(this, to, ...a); };
      window.AudioContext = class extends AudioContext { constructor(...a) { super(...a); contexts++; } };
      window.sounds = () => [...plays].map(o => [Math.round(o.frequency.value), +o.goes.gain.value.toFixed(3), +o.goes.goes.gain.value.toFixed(3), +o.goes.goes.goes.gain.value.toFixed(3)]);
    });
    const press = what => page.evaluate(s => engine.step(s), JSON.stringify([{ press: what }]));
    const set = l => page.evaluate(l => { const s = JSON.parse(engine.state()); s.expressions.list.forEach(x => { if (l[x.id]) Object.assign(x, l[x.id]); }); engine.load(JSON.stringify(s)); }, l);
    const sounds = async (theirs, what) => { await e.rest(300); same(await page.evaluate(() => sounds()), theirs, `tones: ${what}`); };
    const ids = (await e.state()).expressions.list.map(x => x.id);
    await sounds([], 'silent at first');
    same(await page.evaluate(() => contexts), 0, 'tones: and no way to the loudspeaker yet');
    await press('Unmute all');
    await sounds([[440, 0.125, 0.5, 1]], 'after its button, what is hidden stays silent');
    await set({ [ids[0]]: { latex: 'g=550' }, [ids[1]]: { latex: 'v=3' } });
    await sounds([[550, 0.3, 0.5, 1]], 'other values in the same tone');
    await press('Unmute');
    await sounds([[550, 0.3, 0.5, 1], [200, 0.25, 0.5, 1], [300, 0.25, 0.5, 1]], 'a definition with two');
    await page.screenshot({ path: path.join(out, `sound-${card}.png`) });
    await press('Mute all');
    await sounds([], 'silent again');
    await e.close();
  },

  /** what the page around it calls */
  async calls() {
    const e = await open(CASES.ticker.graph, { expected: /powerPreference|broke it off/ }), { page } = e;
    await page.mouse.click(680, 300);
    await page.evaluate(() => engine.step('[{"tick":50}]'));
    await page.evaluate(() => engine.update(JSON.stringify([{ type: 'expression', id: '2', latex: 'b=7' }, { type: 'expression', id: 'new', latex: 'n=a+b' }])));
    same([await e.value('a'), await e.value('b'), await e.value('n')], [50, 7, 57], 'update: the items given are replaced or added, the others keep their values');
    same((await e.state()).expressions.list.map(i => i.id), ['1', '2', '3', '4', '5', '6', 'new'], 'and their places');
    await page.evaluate(() => engine.set_playing(true)); await e.rest(400);
    const a = await e.value('a');
    check(a > 200, 'set_playing(true)');
    await page.evaluate(() => engine.set_playing(false)); await e.rest(100);
    const b = await e.value('a'); await e.rest(300);
    same(await e.value('a'), b, 'set_playing(false)');
    const wrong = await page.evaluate(() => ['load', 'update'].map(f => { try { engine[f]('{"no'); return 'nothing said'; } catch (x) { return x instanceof Error && x.message; } }));
    check(wrong.every(w => /^the (graph|items): /.test(w)), `what is no JSON is refused: ${wrong.join(' | ')}`);
    same(await e.value('b'), 7, 'and changes nothing');
    same(await page.evaluate(() => engine.missing()), [], 'nothing is missing');
    // deeper than the browser's stack: it can't go on, but it says so
    await page.evaluate(() => { window.why = null; engine.on_error(w => { why = w; }); });
    const said = await page.evaluate(g => { try { engine.load(g); return 'fine'; } catch (x) { return x.name; } }, JSON.stringify(graph(['q=' + '\\left('.repeat(20000) + '1' + '\\right)'.repeat(20000)])));
    await e.rest(300);
    const why = await page.evaluate(() => { try { engine.state(); } catch {} return new Promise(r => setTimeout(() => r(why), 100)); });
    check(said === 'fine' || why, `20,000 brackets: ${said}, on_error: ${why}`);
    await e.close();
  },

  /** mouse, wheel, keys and clipboard, as they come from a browser */
  async hands() {
    const e = await open(CASES.ticker.graph), { page } = e;
    await page.mouse.click(680, 300);
    same(await e.value('b'), 1, 'a click on something that can be clicked');
    await e.rest();
    same(await e.told(), 1, 'the page is told of it once');
    const x = async () => (await e.state()).graph.viewport.xmin;
    const before = await x();
    await page.mouse.move(900, 80); await page.mouse.down(); await page.mouse.move(800, 90, { steps: 4 }); await page.mouse.up();
    check(await x() > before + 2, 'the paper follows the mouse');
    const wide = async () => { const v = (await e.state()).graph.viewport; return v.xmax - v.xmin; };
    let w = await wide();
    await page.mouse.wheel(0, 100); await e.rest();
    check(await wide() > w, 'the wheel makes it smaller');
    w = await wide();
    await page.keyboard.down('Control'); await page.mouse.wheel(0, -100); await page.keyboard.up('Control'); await e.rest();
    check(await wide() < w && await page.evaluate(() => visualViewport.scale) === 1, 'a pinch on a touchpad is no zoom of the page');
    await page.evaluate(g => engine.load(g), JSON.stringify(graph([''])));
    await e.rest(200);
    await page.mouse.click(200, 75);
    await page.keyboard.type('y=x^2'); await e.rest(100);
    same(await e.latex('1'), 'y=x^{2}', 'a formula typed');
    await page.keyboard.press('Control+a'); await page.keyboard.press('Control+c'); await page.keyboard.press('End'); await page.keyboard.type('+1'); await page.keyboard.press('Enter');
    await page.keyboard.press('Control+v'); await e.rest(100);
    same((await e.state()).expressions.list.map(i => i.latex), ['y=x^{2}+1', 'y=x^{2}'], 'copied and pasted');
    await page.keyboard.press('Control+z'); await e.rest(100);
    check((await e.latex('2') ?? '') === '', 'Ctrl+Z takes it back');
    // an input method, and the keyboard of a phone, write without keys
    await page.keyboard.insertText('b'); await e.rest(100);
    check(JSON.stringify(await e.state()).includes('"latex":"b"'), 'text that comes without keys');
    const mine = await page.evaluate(() => { const keys = document.activeElement, out = {}; for (const [key, code, ctrlKey] of [['z', 'KeyZ', true], ['a', 'KeyA', true], ['t', 'KeyT', true], ['r', 'KeyR', true], ['F5', 'F5', false], ['F12', 'F12', false], ['c', 'KeyC', true]]) { const k = new KeyboardEvent('keydown', { key, code, ctrlKey, bubbles: true, cancelable: true }); keys.dispatchEvent(k); out[(ctrlKey ? 'ctrl+' : '') + key] = k.defaultPrevented; } return out; });
    same(mine, { 'ctrl+z': true, 'ctrl+a': true, 'ctrl+t': false, 'ctrl+r': false, F5: false, F12: false, 'ctrl+c': false }, 'the browser keeps its own keys');
    const file = page.waitForEvent('download', { timeout: 5000 });
    await page.keyboard.press('Control+s');
    same((await file).suggestedFilename(), 'graph.json', 'Ctrl+S saves a file');
    same(await page.evaluate(() => document.getElementById('graph').style.cursor), 'text', 'the cursor over text');
    await e.close();
  },

  async touch() {
    const e = await open(CASES.ticker.graph, { touch: true }), cdp = await e.page.context().newCDPSession(e.page);
    const send = (type, ...at) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: at.map(([x, y], id) => ({ x, y, id })) });
    const v = async () => (await e.state()).graph.viewport;
    await send('touchStart', [680, 300]); await send('touchEnd'); await e.rest(100);
    same(await e.value('b'), 1, 'a tap on something that can be clicked');
    let was = await v();
    await send('touchStart', [900, 80]); for (const x of [890, 860, 820]) await send('touchMove', [x, 80]); await send('touchEnd'); await e.rest(400);
    let now = await v();
    check(now.xmin > was.xmin + 1 && Math.abs((now.xmax - now.xmin) - (was.xmax - was.xmin)) < 1e-6, 'one finger moves the paper');
    was = now;
    await send('touchStart', [650, 300]); await send('touchStart', [650, 300], [710, 300]); for (const d of [40, 60, 90]) await send('touchMove', [680 - d, 300], [680 + d, 300]);
    await send('touchEnd'); await e.rest(400);
    now = await v();
    check(Math.abs((was.xmax - was.xmin) / (now.xmax - now.xmin) - 3) < 0.1, 'two fingers stretch it threefold');
    same(await e.value('b'), 1, 'and click nothing');
    await e.page.evaluate(g => engine.load(g), JSON.stringify(graph(Array.from({ length: 40 }, (_, i) => `y=${i}`))));
    await e.rest(300);
    const shot = async () => (await e.page.screenshot({ clip: { x: 0, y: 100, width: 350, height: 400 } })).toString('base64');
    const top = await shot();
    await send('touchStart', [200, 400]); for (const y of [380, 330, 250]) await send('touchMove', [200, y]); await send('touchEnd'); await e.rest(300);
    check(await shot() !== top, 'a finger moves the list');
    same(await e.page.evaluate(() => document.querySelector('textarea').getAttribute('inputmode')), 'none', 'no keyboard of the phone for formulas');
    await e.close();
  },

  /** the list hidden: the buttons at the right edge stay, unless they aren't wanted either */
  async list() {
    const e = await open(CASES.ticker.graph, { options: { list: false } }), { page } = e;
    const shot = (name, clip) => page.screenshot({ path: path.join(out, name), ...(clip && { clip }) });
    const plain = b => { const f = path.join(out, 'x.png'); fs.writeFileSync(f, b); const p = readPng(f); let n = 0; for (let i = 0; i < p.data.length; i += 4) if (p.data[i] !== 255) n++; return n / (p.data.length / 4); };
    await e.rest();
    await shot('list-hidden.png');
    const corner = { x: 6, y: 6, width: 30, height: 30 }, wrench = { x: 960, y: 6, width: 34, height: 34 };
    check(plain(await shot('w.png', wrench)) > 0.9, 'the list hidden: the wrench is there');
    check(plain(await shot('c.png', corner)) < 0.5, 'and no button to bring the list back');
    let v = (await e.state()).graph.viewport;
    await page.mouse.click(977, 103); await e.rest(700);
    check((await e.state()).graph.viewport.xmax > v.xmax, 'its - makes the graph smaller');
    await page.mouse.click(500, 300); await page.keyboard.type('abc'); await e.rest(200);
    same((await e.state()).expressions.list.map(i => i.latex ?? ''), CASES.ticker.graph.expressions.list.map(i => i.latex.replace('b=0', 'b=1')), 'keys change nothing in a list nobody sees');
    await page.evaluate(() => engine.show_list(true)); await e.rest(200); await shot('list-shown.png');
    await page.evaluate(() => engine.show_list(false)); await e.rest(200);
    check(plain(await shot('w.png', wrench)) > 0.9, 'shown and hidden again: the same');
    await e.close();
    const f = await open(CASES.ticker.graph, { options: { list: false, buttons: false } });
    await f.rest();
    check(plain(await f.page.screenshot({ clip: wrench })) < 0.5, 'without buttons: only the paper');
    await f.close();
  },

  /** what isn't seen costs nothing, and the ticker rests; then one tick is told how long that was, as in Desmos */
  async hidden() {
    const e = await open(graph(['a=0', 'c=0'], { handlerLatex: 'a\\to a+1,c\\to\\max\\left(c,\\operatorname{dt}\\right)', open: true, playing: true }), { options: { playing: true } }), { page } = e;
    await e.rest(700);
    check(await e.value('a') > 10, 'the ticker runs');
    const still = async what => {
      await e.rest(200);
      const [a, n] = [await e.value('a'), await page.evaluate(() => open_.frames)];
      await e.rest(1500);
      const [b, m] = [await e.value('a'), await page.evaluate(() => open_.frames)];
      check(b === a && m - n <= 1, `${what}: ${b - a} ticks, ${m - n} pictures asked for in 1.5 s`);
    };
    await page.evaluate(() => { document.getElementById('graph').style.display = 'none'; });
    await still('a frame without a size');
    await page.evaluate(() => { document.getElementById('graph').style.display = ''; });
    await e.rest(400);
    check(await e.value('c') > 1500, `seen again it goes on, after one long tick (${await e.value('c')} ms)`);
    // a tab that isn't seen gets no pictures
    await page.evaluate(() => { window.kept = []; window.real = requestAnimationFrame; window.requestAnimationFrame = f => { open_.frames++; kept.push(f); return 1e6 + kept.length; }; });
    await still('a hidden tab');
    await page.evaluate(() => { window.requestAnimationFrame = real; kept.forEach(f => real(f)); });
    const a = await e.value('a');
    await e.rest(400);
    check(await e.value('a') > a + 5, 'and goes on too');
    same(await e.told(), 0, 'the ticker is no change by hand');
    await e.close();
  },

  /** a server that doesn't let the page have its picture */
  async missing() {
    [asked, healed] = [0, false];
    const e = await open(graph(['a=1', { type: 'image', image_url: `${other}closed.png`, name: 'closed', width: '6', height: '6', center: '\\left(0,0\\right)' }, { type: 'image', image_url: 'data:image/png;base64,AAAA', name: 'broken', width: '3', height: '3', center: '\\left(6,0\\right)' }]), { expected: /powerPreference|CORS|ERR_FAILED|a picture is missing/ }), { page } = e;
    await e.rest(1500);
    same(asked, 2, 'a picture that fails is asked for twice');
    await page.screenshot({ path: path.join(out, 'missing.png') });
    const middle = async () => { const f = path.join(out, 'x.png'); await page.screenshot({ path: f, clip: { x: 700, y: 320, width: 4, height: 4 } }); return [...readPng(f).data.subarray(0, 3)]; };
    same(await middle(), [255, 255, 255], 'a picture that can\'t be had: nothing on the paper, as in Desmos');
    same(await e.told(), 0, 'and the graph isn\'t changed');
    same(await e.value('a+1'), 2, 'the engine goes on');
    healed = true;
    const n = asked;
    await page.evaluate(() => engine.step('[{"press":"Retry."}]')); await e.rest(800);
    check(asked === n + 1, 'Retry asks once more');
    check(JSON.stringify(await middle()) !== '[255,255,255]', 'and then it is there');
    await e.close();
  },

  async size() {
    const e = await open(CASES.curves.graph, { scale: 1.25 }), { page } = e;
    for (const [width, height] of [[1000, 600], [777, 533], [400, 700]]) {
      await page.setViewportSize({ width, height }); await e.rest(300);
      same(await page.evaluate(() => { const c = document.getElementById('graph'); return [c.width, c.height]; }), [Math.round(width * 1.25), Math.round(height * 1.25)], `${width} x ${height}: a pixel of the graph for every one of the screen`);
    }
    await e.close();
  },

  async deep() {
    const e = await open(graph(['f\\left(n\\right)=\\left\\{n<1:0,n+f\\left(n-1\\right)\\right\\}', 'q=' + '\\left('.repeat(300) + '1+a' + '\\right)'.repeat(300), 'a=1']));
    same(await e.value('q'), 2, '300 brackets, one in the other');
    for (const n of [1000, 9000]) same(await e.value(`f\\left(${n}\\right)`), n * (n + 1) / 2, `a function ${n} calls deep`);
    same(await e.value('f\\left(20000\\right)'), 'nan', 'and one too deep is undefined');
    await e.close();
  },

  /** ten times on the same canvas; nothing is left of any of them */
  async again(card) {
    const e = await open(CASES.ticker.graph, { card }), { page } = e;
    const sizes = await page.evaluate(async g => {
      const { default: init } = await import('./dist/engine.js'), { memory } = await init(), canvas = document.getElementById('graph'), out = [];
      engine.stop();
      const listeners = open_.listeners;
      for (let i = 0; i < 10; i++) {
        const e = await start(canvas, g, '{"playing":true}');
        await new Promise(r => setTimeout(r, 250));
        if (!(JSON.parse(e.value('a')).value > 0)) throw new Error('the ticker didn\'t run');
        e.stop();
        const frames = open_.frames;
        await new Promise(r => setTimeout(r, 120));
        out.push([memory.buffer.byteLength, open_.listeners - listeners, open_.frames - frames, document.querySelectorAll('textarea').length]);
        try { e.state(); throw 0; } catch (x) { if (!/stopped/.test(x.message)) throw new Error('a stopped engine must say so'); }
      }
      return out;
    }, JSON.stringify(CASES.ticker.graph));
    same(sizes.map(s => s.slice(1)), sizes.map(() => [0, 0, 0]), 'started and stopped ten times: no listener, no picture asked for, no element left');
    check(sizes[9][0] - sizes[0][0] <= 1 << 18, `and hardly more memory: ${sizes.map(s => (s[0] / 1048576).toFixed(2)).join(', ')} MB`);
    await e.close();
  },

  /** the graphics card is lost, as when its driver begins anew */
  async lost(card) {
    const e = await open(CASES.shapes.graph, { card, expected: /powerPreference|GL Driver|lost|Lost|GPU|context|a valid external Instance/i }), file = k => path.join(out, `lost-${card}.${k}.png`);
    await e.rest(800); await e.page.screenshot({ path: file('before') });
    const cdp = await browser.newBrowserCDPSession();
    await cdp.send('Browser.crashGpuProcess').catch(() => {});
    await e.rest(4000); await e.page.screenshot({ path: file('after') });
    const far = apart(file('before'), file('after'), file('off'));
    check(far.mean < 0.05, `the graphics card lost and back: the same picture (${far.mean.toFixed(3)} off, ${(await e.stats()).drawnWith?.trim()})`);
    await e.close();
  },

  /** the functions of this very browser, which Desmos asks too: the same to the last bit */
  async numbers() {
    const e = await open(CASES.curves.graph);
    const wrong = await e.page.evaluate(() => {
      const M = Math, some = k => Array.from({ length: 60 }, (_, i) => ((i * 7919 % 997) / 997 * 2 - 1) * k), up = l => l.map(M.abs), P = x => `\\left(${x}\\right)`, wrong = [];
      const text = l => `\\left[${l.map(x => x.toFixed(12)).join(',')}\\right]`;
      const ask = (name, l, latex, f) => {
        l = l.map(x => +x.toFixed(12));
        const got = JSON.parse(engine.value(latex(text(l)))).value;
        l.forEach((x, i) => { const y = f(x); const g = { inf: Infinity, "-inf": -Infinity }[got[i]] ?? got[i]; if (y === y && g !== y) wrong.push(`${name}(${x}): ${got[i]}, not ${y}`); });
      };
      for (const f of ['sin', 'cos', 'tan', 'sinh', 'cosh', 'tanh', 'exp']) ask(f, some(12), l => `\\operatorname{${f}}${P(l)}`, M[f]);
      for (const [f, g, k] of [['arcsin', 'asin', 1], ['arccos', 'acos', 1], ['arctan', 'atan', 30], ['arcsinh', 'asinh', 30], ['arctanh', 'atanh', 1]]) ask(f, some(k), l => `\\operatorname{${f}}${P(l)}`, M[g]);
      for (const [f, g] of [['ln', 'log'], ['log', 'log10'], ['arccosh', 'acosh']]) ask(f, up(some(60)).map(x => x + 1), l => `\\operatorname{${f}}${P(l)}`, M[g]);
      ask('log_2', up(some(60)), l => `\\log_{2}${P(l)}`, M.log2);
      ask('e^', some(20), l => `e^{${l}}`, M.exp);
      ask('1.1^', some(20), l => `1.1^{${l}}`, x => M.pow(1.1, x));
      ask('^2.5', up(some(60)), l => `${l}^{2.5}`, x => M.pow(x, 2.5));
      ask('sech', some(12), l => `\\operatorname{sech}${P(l)}`, x => 1 / M.cosh(x));
      ask('arccot', some(30), l => `\\operatorname{arccot}${P(l)}`, x => x > 0 ? M.atan(1 / x) : M.PI / 2 - M.atan(x));
      ask('distance', some(12), l => `\\operatorname{distance}${P(`${P('0.1,0.2')},${P(`${l},3`)}`)}`, x => M.hypot(.1 - x, .2 - 3));
      return wrong;
    });
    check(!wrong.length, `functions to the last bit${wrong.length ? `: ${wrong.length} are not, ${wrong.slice(0, 4).join('; ')}` : ''}`);
    await e.close();
  },

  /** A small formula becomes one of a great many lines: what the small one took says nothing about it. (It stood still for seconds, and then the memory was full.) */
  async heavier(card) {
    const e = await open(graph(['y=1']), { card, size: [1920, 1080], options: { list: false } });
    await e.page.waitForTimeout(500);
    const longest = await e.page.evaluate(async g => {
      let last = performance.now(), longest = 0;
      const until = last + 2500, next = () => new Promise(requestAnimationFrame);
      engine.load(g);
      while (last < until) { await next(); const now = performance.now(); longest = Math.max(longest, now - last); last = now; }
      return longest;
    }, JSON.stringify({ ...graph(['\\sin\\left(x^{2}+y^{2}\\right)=\\cos\\left(xy\\right)']), graph: { viewport: { xmin: -48, ymin: -27, xmax: 48, ymax: 27 } } }));
    const goes = await e.page.evaluate(() => { try { return engine.state().length > 0; } catch (x) { return x.message; } });
    check(goes === true, `a small formula becomes a heavy one, and the engine goes on: ${goes}`);
    check(longest < 1500, `... and the page never stands still for long: ${Math.round(longest)} ms at the most`);
    await e.close();
  },

  /** One graph after another in the same window, their items have the same ids: each looks as in a window of its own. (What was still being worked out
   *  for the last one, its form for the mouse, was waited for, and came back as the new one's; the picture before it stayed until something moved.) */
  async after(card) {
    const all = ['\\sum_{n=1}^{500}\\frac{\\sin\\left(nx+y\\right)}{n}>0', '\\left(x-1\\right)^{2}+\\left(y-2\\right)^{2}<9', '\\int_{1}^{x}\\frac{1}{t}dt>y', '\\sum_{n=1}^{500}\\frac{\\cos\\left(nx+y\\right)}{n}>0', 'y=\\sin\\left(x\\right)'];
    const still = async (e, l) => { await e.page.evaluate(g => engine.load(g), JSON.stringify(graph([l]))); await e.page.waitForTimeout(1300); return e.page.screenshot(); };
    const e = await open(graph(['y=1']), { card, options: { list: false } });
    for (const [k, l] of all.entries()) {
      const got = await still(e, l), own = await open(graph([l]), { card, options: { list: false } });
      await own.page.waitForTimeout(1300);
      const want = await own.page.screenshot(); await own.close();
      const [a, b] = [`after${k}.png`, `after${k}-own.png`].map(f => path.join(out, f)); fs.writeFileSync(a, got); fs.writeFileSync(b, want);
      const off = apart(a, b, path.join(out, `after${k}-off.png`));
      check(off.far < 0.02, `${l.slice(0, 34)} after another graph is as in a window of its own: ${(off.far * 100).toFixed(2)} % of the pixels differ`);
    }
    await e.close();
  },

  /** The driver may read a formula's program for seconds: that is asked for beside the pictures, never in a way that holds them up. */
  async beside() {
    const e = await open(graph(['y=1']), { options: { list: false } });
    await e.page.waitForTimeout(500);
    const got = await e.page.evaluate(async g => {
      const all = { createRenderPipeline: 0, createRenderPipelineAsync: 0 };
      for (const k of Object.keys(all)) { const was = GPUDevice.prototype[k]; GPUDevice.prototype[k] = function (d) { all[k]++; return was.call(this, d); }; }
      window.draws = 0; const draw = GPURenderPassEncoder.prototype.setPipeline, made = new WeakSet(), later = GPUDevice.prototype.createRenderPipelineAsync;
      GPUDevice.prototype.createRenderPipelineAsync = function (d) { return later.call(this, d).then(p => { made.add(p); return p; }); };
      GPURenderPassEncoder.prototype.setPipeline = function (p) { if (made.has(p)) window.draws++; return draw.call(this, p); };
      engine.load(g); await new Promise(r => setTimeout(r, 1200));
      return all;
    }, JSON.stringify(graph([`\\sin\\left(${(1 + Math.random()).toFixed(6)}x^{2}+y^{2}\\right)<\\cos\\left(xy\\right)`])));
    check(got.createRenderPipeline === 0 && got.createRenderPipelineAsync > 0, `a formula's program is made beside the pictures: ${got.createRenderPipelineAsync}, and ${got.createRenderPipeline} that hold them up`);
    // the first picture may come from the program that reads any formula; from the next movement on it is the formula's own
    await e.page.evaluate(() => { window.draws = 0; });
    await e.page.mouse.move(500, 300); await e.page.mouse.wheel(0, -200); await e.page.waitForTimeout(500);
    const draws = await e.page.evaluate(() => window.draws);
    check(draws > 0, `... and the card draws with it: ${draws} times`);
    await e.close();
  },

  /** The box of a 3D graph turns under the mouse, picture after picture, also without a list beside it that changes. */
  async turns() {
    const space = list => ({ ...graph(list), graph: { viewport: { xmin: -5, xmax: 5, ymin: -5, ymax: 5, zmin: -5, zmax: 5 }, product: 'graphing-3d', threeDMode: true } });
    const e = await open(space(['z=\\sin\\left(x\\right)']), { options: { list: false } }), { page } = e;
    await page.evaluate(() => { window.shown = 0; const was = GPUCanvasContext.prototype.getCurrentTexture; GPUCanvasContext.prototype.getCurrentTexture = function () { window.shown++; return was.call(this); }; });
    await page.mouse.move(500, 300); await page.mouse.down();
    for (let k = 1; k <= 30; k++) { await page.mouse.move(500 + 8 * k, 300); await page.waitForTimeout(16); }
    const shown = await page.evaluate(() => window.shown);
    await page.mouse.up();
    check(shown >= 15, `30 moves of the mouse are ${shown} pictures of a box that turns`);
    // a function in a function, 625 times: a browser has little stack
    const five = (f, g) => `${f}\\left(z\\right)=${`${g}\\left(`.repeat(5)}z${'\\right)'.repeat(5)}`, deep = space(['f\\left(A\\right)=\\left(A.x^{2}-A.y^{2}+x,2A.x\\cdot A.y+y\\right)', five('g', 'f'), five('h', 'g'), five('p', 'h'), five('q', 'p'), 'c=\\operatorname{hsv}\\left(\\left|q\\left(\\left(x,y\\right)\\right)\\right|,1,1\\right)']);
    deep.expressions.list.push({ type: 'expression', id: 'deep', color: '#c74440', latex: 'z=0', colorLatex: 'c' });
    await page.evaluate(g => engine.load(g), JSON.stringify(deep)); await e.rest(1000);
    same(await page.evaluate(g => { try { engine.load(g); return 'goes on'; } catch (e) { return String(e); } }, JSON.stringify(space(['z=1']))), 'goes on', 'a colour that is 625 functions deep');
    await e.close();
  },

  async nothing() {
    const e = await open(CASES.curves.graph, { card: 'none' });
    const said = await e.page.locator('#problem').innerText();
    check(/WebGPU/.test(said) && /WebGL/.test(said), `no graphics at all: "${said}"`);
    await e.close();
  },
};

try {
  for (const card of ['webgpu', 'webgl']) for (const [name, test] of Object.entries(TESTS)) {
    // those that take the graphics as an argument are done with both
    if (only && only !== name || card === 'webgl' && !test.length) continue;
    console.log(`\n${name}${test.length ? ` (${card})` : ''}`);
    try { await test(card); } catch (e) { check(false, `${name}: ${e.stack?.split('\n').slice(0, 3).join(' ')}`); }
  }
} finally { await browser.close(); server.close(); free(); }
console.log(`\n${checks - bad} of ${checks} as they should be. Pictures: ${out}`);
process.exit(bad ? 1 : 0);
