// The real Desmos, headless, for reference values. Needs a playwright-core with its Chromium somewhere on this PC.
//   const d = await start();  await d.load(state);  await d.items();  await d.probe(['1+1', ...]);  await d.close();
// The API script comes from the web once and is kept in DESMOS_CACHE (default: the system's temp folder).
import fs from 'fs';
import os from 'os';
import path from 'path';
import { createRequire } from 'module';
import { execSync } from 'child_process';

const require = createRequire(import.meta.url);
const API = 'https://www.desmos.com/api/v1.13/calculator.js?apiKey=dcb31709b452b1cf9dc26972add0fda6';

export function playwright() {
  try { return require('playwright-core'); } catch {}
  const win = process.platform === 'win32', local = process.env.LOCALAPPDATA || '';
  const cache = win ? path.join(local, 'ms-playwright') : path.join(os.homedir(), 'Library/Caches/ms-playwright');
  const installed = fs.existsSync(cache) ? fs.readdirSync(cache) : [];
  const npx = win ? path.join(local, 'npm-cache/_npx') : path.join(os.homedir(), '.npm/_npx');
  for (const dir of fs.existsSync(npx) ? fs.readdirSync(npx) : []) {
    const pkg = path.join(npx, dir, 'node_modules/playwright-core');
    if (!fs.existsSync(path.join(pkg, 'browsers.json'))) continue;
    const rev = require(path.join(pkg, 'browsers.json')).browsers.find(b => b.name === 'chromium').revision;
    if (installed.includes(`chromium-${rev}`)) return require(pkg);
  }
  throw new Error('No playwright-core with an installed Chromium found (npx playwright install chromium)');
}

async function api() {
  const file = path.join(process.env.DESMOS_CACHE || os.tmpdir(), 'desmos-calculator-v1.13.js');
  if (!fs.existsSync(file)) {
    const res = await fetch(API);
    if (!res.ok) throw new Error(`desmos.com answered ${res.status}`);
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, Buffer.from(await res.arrayBuffer()));
  }
  return file;
}

/** never beside a running game */
export function mayRun() {
  if (process.platform !== 'win32') return;
  if (/cs2\.exe/i.test(execSync('tasklist /FI "IMAGENAME eq cs2.exe"').toString())) throw new Error('cs2.exe is running: no browser now');
}

/** at most three of these browsers on the PC at once; the others wait for their turn. Gives what ends the turn */
export async function turn() {
  const dir = path.join(os.tmpdir(), 'hotplot-browsers');
  fs.mkdirSync(dir, { recursive: true });
  const lives = pid => { try { process.kill(pid, 0); return true; } catch { return false; } };
  for (;;) {
    for (let i = 0; i < 3; i++) {
      const f = path.join(dir, String(i));
      try {
        if (fs.existsSync(f) && !lives(Number(fs.readFileSync(f, 'utf8')))) fs.unlinkSync(f);
        fs.writeFileSync(f, String(process.pid), { flag: 'wx' });
        const free = () => { try { if (fs.readFileSync(f, 'utf8') === String(process.pid)) fs.unlinkSync(f); } catch {} };
        process.on('exit', free);
        return free;
      } catch {}
    }
    await new Promise(r => setTimeout(r, 500));
  }
}

/** `scale`: as on a screen that is enlarged so much; `real`: the browser itself is, as with its zoom (else that is emulated, and boxes lie on whole pixels of the page and not of the screen) */
export async function start({ width = 1000, height = 600, scale = 1, real = false, options = {} } = {}) {
  mayRun();
  const free = await turn();
  const file = await api();
  const { chromium } = playwright();
  const browser = await chromium.launch({ headless: true, args: real ? [`--force-device-scale-factor=${scale}`, `--window-size=${width},${height}`] : [] });
  const page = await browser.newPage(real ? { viewport: null } : { viewport: { width, height }, deviceScaleFactor: scale });
  const log = [];
  page.on('pageerror', e => log.push(e.message));
  await page.route('**/api/v1.13/calculator.js*', r => r.fulfill({ path: file, contentType: 'application/javascript' }));
  await page.setContent(`<!doctype html><style>html,body{margin:0;height:100%}#c{position:fixed;inset:0}</style><div id="c"></div><script src="${API}"></script>`);
  await page.waitForFunction(() => window.Desmos);
  await page.evaluate(options => {
    window.Calc = Desmos.GraphingCalculator(document.getElementById('c'),
      { actions: true, authorFeatures: true, keypad: false, border: false, expressions: false, settingsMenu: false, zoomButtons: false, ...options });
  }, options);
  // the notice about the trial key lies over the lower middle of the graph and takes clicks: closed with its own button
  await page.locator('.dcg-api-trial-notice').getByText('×').click({ timeout: 10000 }).catch(() => log.push('the notice about the trial key could not be closed'));
  return { page, browser, log, close: async () => { await browser.close(); free(); } };
}

/** What the page needs to give values: undefined is "nan", infinities "inf" and "-inf"; [type, value] or {error}. */
export const READ = `
window.plain = v => typeof v === 'number' ? (Number.isNaN(v) ? 'nan' : v === Infinity ? 'inf' : v === -Infinity ? '-inf' : v)
  : Array.isArray(v) ? v.map(plain) : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, w]) => [k, plain(w)])) : v === undefined ? null : v;
window.valueOf_ = (id, analysis = Calc.expressionAnalysis) => {
  const m = Calc.controller.getItemModel(id), a = analysis[id];
  if (!m) return { error: 'no item' };
  if (a && a.isError) return { error: a.errorMessage };
  const v = m.formula && m.formula.typed_constant_value;
  return v ? { type: v.valueType, value: plain(v.value) } : { none: m.formula ? String(m.formula.expression_type) : 'no formula' };
};
// until everything given to the evaluator so far is worked through
window.settled = async () => { for (let i = 0; i < 2; i++) await new Promise(done => {
  const h = Calc.HelperExpression({ latex: '' + Math.random() }); h.observe('numericValue', () => { h.unobserve('numericValue'); done(); }); }); };
`;

/** the values of latex formulas, beside the definitions in \`setup\` */
export async function probe(d, formulas, setup = []) {
  await d.page.evaluate(READ);
  return d.page.evaluate(async ([formulas, setup]) => {
    Calc.setExpressions([...setup.map((latex, i) => ({ id: 's' + i, latex })), ...formulas.map((latex, i) => ({ id: 'p' + i, latex: 'Z_{q' + i + '}=' + latex }))]);
    await settled();
    await new Promise(r => setTimeout(r, 300));
    const all = Calc.expressionAnalysis, out = formulas.map((_, i) => valueOf_('p' + i, all));
    Calc.removeExpressions([...formulas.map((_, i) => ({ id: 'p' + i })), ...setup.map((_, i) => ({ id: 's' + i }))]);
    return out;
  }, [formulas, setup]);
}

/** Desmos step by step: the ticker runs only when told to. Desmos measures `dt` itself (whole milliseconds since the tick before), so
 *  a step answers how long that was. Each step ends when Desmos has worked it through:
 *  { dt, at, hit: {id, index} or null, writes: {name: latex} }. A mouse is at whole pixels: `at` is the point that was really clicked. */
export async function drive(d) {
  await d.page.evaluate(READ);
  await d.page.evaluate(() => {
    const c = Calc.controller, dispatch = c.dispatch.bind(c);
    let answer = null;
    window.presses = [];
    c.dispatch = a => {
      if (a && a.type === 'tick-ticker') return;                             // its own clock
      if (a && a.type === 'clickable-item-clicked') presses.push({ id: a.id, index: a.listIndex === undefined ? null : a.listIndex + 1 });
      const r = dispatch(a);
      if (a && a.type === 'on-evaluator-changes' && a.eventUpdates && answer) answer(a.eventUpdates.updates || {});
      return r;
    };
    const written = updates => Object.fromEntries(Object.values(updates).map(u => { const i = u.latex.indexOf('='); return [u.latex.slice(0, i), u.latex.slice(i + 1)]; }));
    window.given = () => new Promise(done => {
      const t = setTimeout(() => { if (answer === mine) answer = null; done(null); }, 20000);
      const mine = u => { clearTimeout(t); answer = null; done(written(u)); };
      answer = mine;
    });
    window.tickByHand = async () => {
      const g = given();
      dispatch({ type: 'tick-ticker', time: performance.now() });
      const writes = await g;
      await settled();
      return writes;
    };
    window.loadByHand = async state => { Calc.setState(state); await settled(); await settled(); await tickByHand(); };   // the first tick only starts the clock
  });
  const SEEN = 'D_{tseenhere}';
  return {
    load(state) {
      state = JSON.parse(JSON.stringify(state));
      const t = state.expressions.ticker;
      if (t && t.handlerLatex) {
        t.handlerLatex = `\\left(${t.handlerLatex}\\right),${SEEN}\\to\\operatorname{dt}`;
        t.playing = true;
        state.expressions.list.push({ type: 'expression', id: 'dtseenhere', latex: `${SEEN}=0`, hidden: true });
      }
      return d.page.evaluate(s => loadByHand(s), state);
    },
    async tick() {
      const writes = await d.page.evaluate(() => tickByHand());
      if (!writes) throw new Error('Desmos did not answer a tick within 20 s');
      const dt = Number(writes[SEEN]);
      delete writes[SEEN];
      return { dt, hit: null, writes };
    },
    /** A press can come late, and now and then Desmos finds nothing under a click that lands squarely on a button; so a click that met
     *  nothing (and did nothing) is tried three times. */
    async click(x, y) {
      const p = await d.page.evaluate(([x, y]) => { presses.length = 0; const p = Calc.mathToPixels({ x, y }); return { x: Math.round(p.x), y: Math.round(p.y) }; }, [x, y]);
      const at = await d.page.evaluate(p => { const q = Calc.pixelsToMath(p); return [q.x, q.y]; }, p);
      let hit = null, writes = {}, tries = 0;
      while (!hit && tries++ < 3) {
        await d.page.mouse.move(p.x + 1, p.y);
        await d.page.mouse.move(p.x, p.y);
        await d.page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
        await d.page.evaluate(() => { window.given_ = given(); });
        await d.page.mouse.click(p.x, p.y);
        hit = await d.page.evaluate(async () => { for (let i = 0; i < 20 && !presses.length; i++) await new Promise(r => setTimeout(r, 30)); return presses[0] || null; });
      }
      if (hit) writes = await d.page.evaluate(() => given_);
      await d.page.evaluate(() => settled());
      return { at, hit, writes: writes || {}, tries };
    },
    set: set => d.page.evaluate(async set => {
      const list = Calc.getState().expressions.list;
      Calc.setExpressions(Object.entries(set).map(([name, value]) => {
        const e = list.find(e => (e.latex || '').startsWith(name + '='));
        if (!e) throw new Error(`the graph has no ${name}`);
        return { id: e.id, latex: `${name}=${value}` };
      }));
      await settled();
    }, set),
  };
}
