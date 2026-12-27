// What the real Desmos draws of a graph, picture by picture in order, beside `hotplot-engine frame`: place, size, angle, opacity and mask.
//   node drawn.mjs graph.json [graph2.json ...] [--size 1000x600]
// The browser's own drawing calls are listened to (canvas drawImage, clip). The graphs' random numbers are given to the engine.
import fs from 'fs';
import os from 'os';
import path from 'path';
import zlib from 'zlib';
import { execFileSync } from 'child_process';
import { fileURLToPath } from 'url';
import { start, READ } from './desmos.mjs';

const args = process.argv.slice(2), at = args.indexOf('--size');
const size = at < 0 ? '1000x600' : args.splice(at, 2)[1], [width, height] = size.split('x').map(Number);
const exe = path.join(path.dirname(fileURLToPath(import.meta.url)), '../target/release/hotplot-engine' + (process.platform === 'win32' ? '.exe' : ''));
const engine = (...a) => execFileSync(exe, a, { stdio: ['ignore', 'pipe', 'ignore'], maxBuffer: 1 << 28 }).toString();
const nameOf = e => ((e.latex || '').match(/^(?:\\ |\s)*((?:\\[A-Za-z]+|[A-Za-z])(?:_\{\w+\}|_\w)?)=/) || [])[1];
// every address gets a colour of its own: Desmos turns the pictures into data, their colour stays and tells which one it was
const numbers = new Map(), nameless = new Map();
const chunk = (type, data) => { const b = Buffer.concat([Buffer.from(type), data]), out = Buffer.alloc(b.length + 8); out.writeUInt32BE(data.length, 0); b.copy(out, 4); out.writeUInt32BE(zlib.crc32(b), b.length + 4); return out; };
const pixel = n => Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', Buffer.from([0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0])), chunk('IDAT', zlib.deflateSync(Buffer.from([0, 7, n >> 8, n & 255, 255]))), chunk('IEND', Buffer.alloc(0))]);

const d = await start({ width, height });
try {
  await d.page.route(/^https?:(?!.*calculator\.js)/, r => { const u = r.request().url(); if (!numbers.has(u)) numbers.set(u, numbers.size); return r.fulfill({ body: pixel(numbers.get(u)), contentType: 'image/png', headers: { 'access-control-allow-origin': '*' } }); });
  await d.page.evaluate(READ);
  await d.page.evaluate(() => {
    const P = CanvasRenderingContext2D.prototype, state = new WeakMap(), of = c => { if (!state.has(c)) state.set(c, { path: [], clip: null, stack: [] }); return state.get(c); };
    const over = (name, f) => { const real = P[name]; P[name] = function (...a) { f(this, a, of(this)); return real.apply(this, a); }; };
    const put = (c, x, y) => { const m = c.getTransform(); return [m.a * x + m.c * y + m.e, m.b * x + m.d * y + m.f]; };
    over('beginPath', (c, a, s) => { s.path = []; });
    over('moveTo', (c, a, s) => { s.path.push(put(c, ...a)); });
    over('lineTo', (c, a, s) => { s.path.push(put(c, ...a)); });
    // a path of its own: its points are kept with it, the canvas's own turn is added when it is used
    const own = new WeakMap(), Q = Path2D.prototype;
    for (const name of ['moveTo', 'lineTo', 'closePath', 'addPath', 'rect', 'arc']) { const real = Q[name]; Q[name] = function (...a) { if (!own.has(this)) own.set(this, []); if (name === 'moveTo' || name === 'lineTo') own.get(this).push(a); else if (name === 'addPath') own.get(this).push(...own.get(a[0]) || []); return real.apply(this, a); }; }
    over('clip', (c, a, s) => { s.clip = a[0] instanceof Path2D ? (own.get(a[0]) || []).map(p => put(c, ...p)) : s.path.slice(); s.how = a[0] instanceof Path2D ? 'path' : 'canvas'; });
    over('save', (c, a, s) => { s.stack.push(s.clip); });
    over('restore', (c, a, s) => { s.clip = s.stack.pop() ?? null; });
    window.drawn = [];
    over('drawImage', (c, a, s) => {
      const [img] = a, r = a.length === 9 ? a.slice(5) : a.length === 5 ? a.slice(1) : [a[1], a[2], img.width, img.height];
      const m = c.getTransform(), [x, y] = put(c, r[0] + r[2] / 2, r[1] + r[3] / 2);
      drawn.push({ src: img.src || img.tagName, x, y, w: Math.hypot(m.a, m.b) * r[2], h: Math.hypot(m.c, m.d) * r[3], angle: -Math.atan2(m.b, m.a), flip: m.a * m.d - m.b * m.c < 0, opacity: c.globalAlpha, mask: s.clip, how: s.how });
    });
  });
  let wrong = 0;
  for (const file of args) {
    const state = JSON.parse(fs.readFileSync(file, 'utf8'));
    if (state.expressions.ticker) state.expressions.ticker.playing = false;
    const draws = JSON.parse(engine('draws', file)), ids = state.expressions.list.filter(e => draws.includes(nameOf(e))).map(e => [nameOf(e), e.id]);
    await d.page.evaluate(async s => { Calc.setState(s); await settled(); await settled(); }, state);
    await d.page.waitForTimeout(4000);
    const got = await d.page.evaluate(async ids => {
      const a = Calc.expressionAnalysis, given = Object.fromEntries(ids.map(([n, id]) => [n, valueOf_(id, a)]).filter(x => 'value' in x[1]));
      drawn.length = 0;
      const b = Calc.graphpaperBounds.mathCoordinates;
      Calc.controller.requestRedrawGraph ? Calc.controller.requestRedrawGraph() : Calc.resize();
      await new Promise(r => setTimeout(r, 800));
      return { given, drawn, zero: Calc.mathToPixels({ x: 0, y: 0 }), one: Calc.mathToPixels({ x: 1, y: 1 }), bounds: { left: b.left, right: b.right, top: b.top, bottom: b.bottom } };
    }, ids);
    const found = await d.page.evaluate(async list => {
      const c = document.createElement('canvas'), out = []; c.width = c.height = 1;
      const g = c.getContext('2d', { willReadFrequently: true });
      for (const src of list) { const i = new Image(); i.src = src; await i.decode(); g.clearRect(0, 0, 1, 1); g.drawImage(i, 0, 0, 1, 1); const [r, hi, lo] = g.getImageData(0, 0, 1, 1).data; out.push(r === 7 ? hi * 256 + lo : -1); }
      return out;
    }, [...new Set(got.drawn.map(c => c.src))].filter(s => /^(https?|data|blob):/.test(s)));
    [...new Set(got.drawn.map(c => c.src))].filter(s => /^(https?|data|blob):/.test(s)).forEach((s, i) => nameless.set(s, [...numbers.keys()][found[i]] || s));
    const set = path.join(os.tmpdir(), `drawn-${process.pid}.json`);
    fs.writeFileSync(set, JSON.stringify(got.given));
    const frame = JSON.parse(engine('frame', file, '--partly', '--size', size, '--set', set));
    fs.unlinkSync(set);
    const url = new Map(state.expressions.list.map(e => [e.id, e.image_url]));
    const ux = got.one.x - got.zero.x, uy = got.one.y - got.zero.y, px = p => [got.zero.x + p[0] * ux, got.zero.y + p[1] * uy];
    const ours = frame.items.filter(i => i.kind === 'picture').flatMap(i => i.shapes.map(s => ({ ...s, item: i.item, name: i.name })));
    const seen = ours;
    if (process.env.DUMP) fs.writeFileSync(process.env.DUMP, JSON.stringify({ zero: got.zero, one: got.one, bounds: got.bounds, all: got.drawn, ours, urls: [...url] }));
    // the graph's drawing is done in one pass; take the last full one
    const calls = got.drawn.filter(c => /^(https?|data|blob):/.test(c.src) && Number.isFinite(c.x + c.y + c.w + c.h) && c.w * c.h > 0).map(c => ({ ...c, src: nameless.get(c.src) }));
    // Desmos cuts a mask off 3 pixels outside the screen: they are the same if they cover the same places on it (every corner's surroundings and a grid are tried)
    const within = (p, x, y) => { let n = 0; p.forEach((b, i) => { const a = p.at(i - 1), side = (b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1]); if (a[1] <= y && b[1] > y && side > 0) n++; else if (a[1] > y && b[1] <= y && side < 0) n--; }); return n !== 0; };
    const alike = (a, b) => { const tries = [...a, ...b].flatMap(([x, y]) => [[x + 0.03, y + 0.03], [x - 0.03, y + 0.03], [x + 0.03, y - 0.03], [x - 0.03, y - 0.03]]);
      for (let x = 0.123; x < width; x += 23.7) for (let y = 0.377; y < height; y += 19.3) tries.push([x, y]);
      return tries.every(([x, y]) => x < 0 || y < 0 || x > width || y > height || within(a, x, y) === within(b, x, y)); };
    const same = (s, c) => { const [x, y] = px(s.center), off = v => Math.abs(v) < 0.02;
      const turn = Math.abs(Math.sin((s.angle - c.angle) / 2)) < 1e-4 || (s.width < 0 || s.height < 0);
const mask = !s.mask === !c.mask && (!s.mask || alike(s.mask.map(px), c.mask));
      return url.get(s.item) === c.src && off(x - c.x) && off(y - c.y) && off(Math.abs(s.width * ux) - c.w) && off(Math.abs(s.height * uy) - c.h) && turn && Math.abs(Math.min(1, s.opacity) - c.opacity) < 1e-4 ? (mask ? 1 : 2) : 0; };
    let i = 0, j = 0, hits = 0, masks = 0; const bad = [];
    while (i < seen.length && j < calls.length) {
      const v = same(seen[i], calls[j]);
      if (v) { hits++; if (v === 2) { masks++; bad.push(`mask of ${seen[i].item}[${seen[i].index}]: ${JSON.stringify(seen[i].mask && seen[i].mask.slice(0, 3).map(px))}, Desmos ${JSON.stringify(calls[j].mask && calls[j].mask.slice(0, 3))}`); } i++; j++; continue; }
      // whichever comes back into step first
      const a = seen.slice(i + 1).findIndex(s => same(s, calls[j])), b = calls.slice(j + 1).findIndex(c => same(seen[i], c));
      if (a >= 0 && (b < 0 || a <= b)) { bad.push(`only here: ${seen[i].item}[${seen[i].index}] ${seen[i].name || ''} at ${seen[i].center} ${seen[i].width}x${seen[i].height} opacity ${seen[i].opacity}`); i++; }
      else { bad.push(`only in Desmos: ${calls[j].src.slice(-40)} at ${[(calls[j].x - got.zero.x) / ux, (calls[j].y - got.zero.y) / uy]} opacity ${calls[j].opacity}`); j++; }
    }
    for (; i < seen.length; i++) bad.push(`only here: ${seen[i].item}[${seen[i].index}] ${seen[i].name || ''} at ${seen[i].center} ${seen[i].width}x${seen[i].height} opacity ${seen[i].opacity}`);
    for (; j < calls.length; j++) bad.push(`only in Desmos: ${calls[j].src.slice(-40)}`);
    console.log(`${path.basename(file)}: ${ours.length} pictures here; Desmos drew ${calls.length}; ${hits} the same in the same order, ${bad.length} differences`);
    for (const b of bad.slice(0, 20)) console.log('  ' + b);
    wrong += bad.length;
  }
  process.exitCode = wrong ? 1 : 0;
} finally { await d.close(); }
