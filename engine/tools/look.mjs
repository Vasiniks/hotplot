// What the real Desmos calls to draw a graph: every canvas call with the colours and widths it had, and a screenshot.
//   node look.mjs graph.json out [--size 1000x600] [--raw]     writes out.png (the graph alone) and out.json (the calls)
// --raw: with the graph's own pictures from the web; otherwise each is one plain pixel.
import fs from 'fs';
import { start, READ } from './desmos.mjs';

const args = process.argv.slice(2), at = args.indexOf('--size');
const [width, height] = (at < 0 ? '1000x600' : args.splice(at, 2)[1]).split('x').map(Number);
const raw = args.includes('--raw') && !!args.splice(args.indexOf('--raw'), 1);
const [file, out] = args;
const PIXEL = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
const state = JSON.parse(fs.readFileSync(file, 'utf8'));
if (state.expressions.ticker) state.expressions.ticker.playing = false;
const d = await start({ width, height });
try {
  if (!raw) await d.page.route(/^https?:(?!.*calculator\.js)/, r => r.fulfill({ body: PIXEL, contentType: 'image/png', headers: { 'access-control-allow-origin': '*' } }));
  await d.page.evaluate(READ);
  await d.page.evaluate(() => {
    const P = CanvasRenderingContext2D.prototype;
    window.calls = [];
    for (const name of ['fill', 'stroke', 'fillRect', 'strokeRect', 'clearRect', 'fillText', 'strokeText', 'drawImage', 'clip', 'beginPath', 'moveTo', 'lineTo', 'arc', 'closePath', 'rect', 'bezierCurveTo', 'quadraticCurveTo', 'ellipse', 'setLineDash']) {
      const real = P[name];
      P[name] = function (...a) {
        const m = this.getTransform(), c = { call: name, args: a.map(x => x instanceof Path2D ? 'path' : x instanceof HTMLImageElement ? [x.naturalWidth, x.naturalHeight, x.src.slice(0, 60)] : x instanceof HTMLCanvasElement ? 'canvas' : x) };
        if (/fill|stroke|draw/.test(name)) Object.assign(c, { at: [m.a, m.b, m.c, m.d, m.e, m.f], fill: this.fillStyle, stroke: this.strokeStyle, width: this.lineWidth, join: this.lineJoin, cap: this.lineCap, alpha: this.globalAlpha, dash: this.getLineDash(), font: this.font, align: this.textAlign, base: this.textBaseline, smooth: [this.imageSmoothingEnabled, this.imageSmoothingQuality], mix: this.globalCompositeOperation, canvas: [this.canvas.width, this.canvas.height, this.canvas.className] });
        calls.push(c);
        return real.apply(this, a);
      };
    }
  });
  await d.page.evaluate(async s => { Calc.setState(s); await settled(); await settled(); }, state);
  await d.page.waitForTimeout(raw ? 15000 : 3000);
  const calls = await d.page.evaluate(async () => { calls.length = 0; Calc.controller.requestRedrawGraph ? Calc.controller.requestRedrawGraph() : Calc.resize(); await new Promise(r => setTimeout(r, 1500)); return calls; });
  fs.writeFileSync(out + '.json', JSON.stringify(calls).replaceAll('},{"call"', '},\n{"call"'));
  const shot = await d.page.evaluate(() => new Promise(r => Calc.asyncScreenshot({ mode: 'stretch', width: innerWidth, height: innerHeight, targetPixelRatio: 1, showLabels: true }, r)));
  fs.writeFileSync(out + '.api.png', Buffer.from(shot.split(',')[1], 'base64'));
  await d.page.screenshot({ path: out + '.png' });
  console.log(`${calls.length} calls; the graph is ${JSON.stringify(await d.page.evaluate(() => Calc.graphpaperBounds))}`);
} finally { await d.close(); }
