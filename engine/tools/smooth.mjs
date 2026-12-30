// How smoothly Desmos moves a graph: the counterpart of `hotplot-engine smooth`.
//   node smooth.mjs graph.json [--size 2560x1440] [--seconds 2] [--desmodder folder [--lines no]] [--shot a.png]
// Dragged, zoomed and with its sliders moving as in play.rs (`moved`). A browser shows as many pictures as it can; printed is the time from each
// to the next: the median and the worst twentieth. Desmos works curves out beside its pictures: also printed is how often it brought new ones, and
// how long after the movement the last came.
// With --desmodder (the unpacked extension) areas are drawn by its GLesmos, with their borders unless --lines no (as it is by itself); then the graph is opened on desmos.com, in a new empty profile.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { mayRun, playwright, turn } from './desmos.mjs';

const args = process.argv.slice(2);
const option = name => { const i = args.indexOf(name); return i < 0 ? null : args.splice(i, 2)[1]; };
const [width, height] = (option('--size') || '2560x1440').split('x').map(Number);
const seconds = Number(option('--seconds') || 2), extension = option('--desmodder'), shot = option('--shot'), lines = option('--lines') !== 'no';
const state = JSON.parse(fs.readFileSync(args[0], 'utf8'));
// sliders move only when that is what is timed
for (const e of state.expressions.list) if (e.slider) delete e.slider.isPlaying;
// a browser waits for no screen, and has the graphics card though nobody sees it
const flags = ['--disable-gpu-vsync', '--disable-frame-rate-limit', '--enable-gpu', '--ignore-gpu-blocklist', '--force_high_performance_gpu', ...(process.platform === 'win32' ? ['--use-angle=d3d11'] : [])];

let page, close;
mayRun();
const free = await turn();
const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'hotplot-smooth-'));
const more = extension ? [`--disable-extensions-except=${path.resolve(extension)}`, `--load-extension=${path.resolve(extension)}`] : [];
const browser = await playwright().chromium.launchPersistentContext(profile, { headless: true, channel: 'chromium', viewport: { width, height }, args: [...flags, ...more] });
close = async () => { await browser.close(); free(); fs.rmSync(profile, { recursive: true, force: true }); };
page = browser.pages()[0] || await browser.newPage();
try {
  await page.goto('https://www.desmos.com/calculator', { waitUntil: 'domcontentloaded' });
  await page.waitForFunction(() => window.Calc && window.Calc.setState, null, { timeout: 60000 });
  if (extension) {
    await page.waitForFunction(() => window.DSM && window.DSM.enablePlugin, null, { timeout: 60000 });
    // off until somebody wants it
    await page.evaluate(() => { if (!DSM.glesmos) DSM.enablePlugin('GLesmos'); });
    await page.waitForFunction(() => window.DSM.glesmos, null, { timeout: 10000 });
  }
  const told = await page.evaluate(async ({ state, extension, lines }) => {
    const gl = document.createElement('canvas').getContext('webgl2'), info = gl && gl.getExtension('WEBGL_debug_renderer_info');
    Calc.updateSettings({ expressionsCollapsed: true });
    Calc.setState(state);
    await new Promise(r => setTimeout(r, 1500));
    const on = [];
    // it knows what an item is only when Desmos has worked it out
    const areas = Calc.getState().expressions.list.filter(e => e.type === 'expression' && /[<>]|\\[lg]e/.test(e.latex || '') && !/^[^=]*\)=/.test(e.latex));
    if (extension) for (const end = performance.now() + 25000; performance.now() < end && !areas.every(e => DSM.glesmos.canBeGLesmos(e.id));) await new Promise(r => setTimeout(r, 100));
    if (extension) for (const e of Calc.getState().expressions.list) if (e.type === 'expression' && DSM.glesmos.canBeGLesmos(e.id)) {
      if (!DSM.glesmos.isGlesmosMode(e.id)) DSM.glesmos.toggleGlesmos(e.id);
      if (lines && DSM.glesmos.isInequality(e.id) && !DSM.glesmos.isGLesmosLinesConfirmed(e.id)) DSM.glesmos.toggleGLesmosLinesConfirmed(e.id);
      on.push(e.id);
    }
    await new Promise(r => setTimeout(r, 3000));
    return { card: gl ? gl.getParameter(info ? info.UNMASKED_RENDERER_WEBGL : gl.RENDERER) : 'no WebGL', on, version: window.Desmos && Desmos.version };
  }, { state, extension: !!extension, lines });
  console.log(`Desmos${extension ? ' with GLesmos for ' + (told.on.length ? 'items ' + told.on.join(', ') + (lines ? '' : ', no borders') : 'nothing') : ''} at ${width} x ${height} (${told.card}); milliseconds: median, worst twentieth`);
  if (shot) await page.screenshot({ path: shot });
  for (const what of ['still', 'dragged', 'zoomed', 'time']) {
    const r = await page.evaluate(async ({ what, seconds }) => {
      const c = Calc.controller, dispatch = c.dispatch.bind(c), came = [];
      c.dispatch = a => { if (a && a.type === 'on-evaluator-changes') came.push(performance.now()); return dispatch(a); };
      const { width: w, height: h } = Calc.graphpaperBounds.pixelCoordinates, { left, right, bottom, top } = Calc.graphpaperBounds.mathCoordinates;
      const W = right - left, H = top - bottom;
      const sliders = Calc.getState().expressions.list.filter(e => e.slider && e.slider.hardMin).map(e => ({ id: e.id, name: e.latex.split('=')[0], from: Calc.HelperExpression({ latex: e.slider.min }), to: Calc.HelperExpression({ latex: e.slider.max }) }));
      await new Promise(r => setTimeout(r, 300));
      const times = [];
      const next = () => new Promise(requestAnimationFrame);
      let last = await next();
      const begun = last;
      for (;;) {
        const t = Math.min((last - begun) / 1000 / seconds, 1), turn = t * 2 * Math.PI;
        if (what === 'dragged') {
          const x = Math.round(Math.sin(turn) * w / 3) * W / w, y = Math.round((1 - Math.cos(turn)) * h / 6) * H / h;
          Calc.setMathBounds({ left: left + x, right: right + x, bottom: bottom + y, top: top + y });
        } else if (what === 'zoomed') {
          const by = 3 ** -Math.sin(turn), x = left + W * 0.6, y = bottom + H * 0.45;
          Calc.setMathBounds({ left: x - W * 0.6 * by, right: x + W * 0.4 * by, bottom: y - H * 0.45 * by, top: y + H * 0.55 * by });
        } else if (what === 'time') {
          for (const s of sliders) Calc.setExpression({ id: s.id, latex: `${s.name}=${(s.from.numericValue + (s.to.numericValue - s.from.numericValue) * t).toFixed(6)}` });
        }
        const now = await next();
        times.push(now - last);
        last = now;
        if (t >= 1) break;
      }
      const end = performance.now(), during = came.length;
      await new Promise(r => setTimeout(r, 2500));
      c.dispatch = dispatch;
      times.sort((a, b) => a - b);
      const after = came.length > during ? came[came.length - 1] - end : 0;
      Calc.setMathBounds({ left, right, bottom, top });
      await new Promise(r => setTimeout(r, 1000));
      return { median: times[times.length >> 1], worst: times[Math.min(times.length * 19 / 20 | 0, times.length - 1)], most: times[times.length - 1], many: times.length, during, after };
    }, { what, seconds });
    console.log(`${what.padEnd(8)} ${r.median.toFixed(2).padStart(7)} ${r.worst.toFixed(2).padStart(7)}   longest ${r.most.toFixed(1)}, ${r.many} pictures, new curves ${r.during} times, the last ${r.after.toFixed(0)} after the end`);
  }
} finally {
  await close();
}
