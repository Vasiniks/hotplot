// How the mouse turns and zooms the 3D calculator's box: what the real page's state says after each move.
//   node tools/space-turn.mjs file.json [turns zooms grabs locks spins drifts]
import fs from 'node:fs';
import { open, sleep } from './pages.mjs';

const what = process.argv.slice(3).length ? process.argv.slice(3) : ['turns', 'zooms', 'grabs', 'locks', 'spins', 'drifts'];
const START = [-0.5132799671593365, -0.8314696123025455, -0.21260752369181402, 0.7681777567114165, -0.555570233019602, 0.3181896451432086, -0.3826834323650898, 0, 0.9238795325112867];
const page = await open('3d', { width: 1000, height: 700 });
await sleep(1000);
await page.page.evaluate(() => Calc.updateSettings({ expressions: false }));
await sleep(500);
const mouse = page.page.mouse;
const box = await page.page.evaluate(() => { const c = [...document.querySelectorAll('canvas')].map(c => c.getBoundingClientRect()).sort((a, b) => b.width * b.height - a.width * a.height)[0]; return { x: c.x, y: c.y, width: c.width, height: c.height }; });
const fresh = async (view, turn = START, more = {}) => {
  await page.page.evaluate(s => Calc.setState(s), { version: 11, graph: { viewport: view, product: 'graphing-3d', threeDMode: true, worldRotation3D: turn, axis3D: [0, 0, 1], ...more }, expressions: { list: [] } });
  await sleep(700);
};
const now = () => page.page.evaluate(() => { const g = Calc.getState().graph; return { view: g.viewport, turn: g.worldRotation3D, axis: g.axis3D, speed: g.speed3D }; });
const CUBE = { xmin: -5, xmax: 5, ymin: -5, ymax: 5, zmin: -5, zmax: 5 }, AWAY = { xmin: 2, xmax: 12, ymin: -30, ymax: 10, zmin: 0, zmax: 100 };
const out = { size: [box.width, box.height], start: START, turns: [], zooms: [] };
// from where, by how much; `rest`: the mouse stands still before it is let go
const drag = async (from, by, { rest = 400, steps = 10, view = CUBE, turn = START, shift = false, more = {} } = {}) => {
  await fresh(view, turn, more);
  await mouse.move(box.x + from[0], box.y + from[1]);
  if (shift) await page.page.keyboard.down('Shift');
  await mouse.down();
  for (let k = 1; k <= steps; k++) { await mouse.move(box.x + from[0] + by[0] * k / steps, box.y + from[1] + by[1] * k / steps); await sleep(16); }
  await sleep(rest);
  await mouse.up();
  if (shift) await page.page.keyboard.up('Shift');
  await sleep(1500);
  const one = { from, by, rest, steps, before: { view, turn, ...more }, shift, after: await now() };
  await sleep(1000);
  one.later = await now();
  out.turns.push(one);
  console.log(JSON.stringify([from, by, shift, one.after.turn.map(v => +v.toFixed(4)), one.after.view, one.later.speed]));
};
const middle = [box.width / 2, box.height / 2];
if (what.includes('turns')) {
for (const by of [[1, 0], [10, 0], [100, 0], [200, 0], [-100, 0], [0, 10], [0, 50], [0, 100], [0, 300], [0, -50], [0, -100], [0, -200], [100, 50], [-80, 60]]) await drag(middle, by);
await drag([200, 300], [100, 0]);
await drag([200, 100], [100, 40]);
await drag(middle, [100, 0], { steps: 25 });
await drag(middle, [100, 0], { more: { perspectiveDistortion: 0 } });
await drag(middle, [100, 0], { rest: 0 });
await drag(middle, [100, 30], { shift: true });
await drag(middle, [100, 30], { view: AWAY });
await drag(middle, [100, 30], { view: AWAY, shift: true });
}
const zoom = async (name, act, view, more = {}) => {
  await fresh(view, START, more);
  await act();
  await sleep(1500);
  const after = await now();
  out.zooms.push({ name, before: view, more, after: after.view });
  console.log(name, JSON.stringify(after.view));
};
if (what.includes('zooms')) {
for (const [view, called] of [[CUBE, 'cube'], [AWAY, 'away']]) {
  for (const by of [100, -100, 240, -240, 1, -10]) await zoom(`wheel ${by} ${called}`, async () => { await mouse.move(box.x + middle[0], box.y + middle[1]); await mouse.wheel(0, by); }, view);
  await zoom(`wheel beside ${called}`, async () => { await mouse.move(box.x + 250, box.y + 200); await mouse.wheel(0, -240); }, view);
  for (const n of ['in', 'out']) await zoom(`button ${n} ${called}`, () => page.page.click(n === 'in' ? '.dcg-action-zoomin' : '.dcg-action-zoomout'), view);
}
}
if (what.includes('grabs')) {
  // where it is taken decides which way it turns
  const high = h => { const a = 30 * Math.PI / 180, e = h * Math.PI / 180; return [-Math.cos(e) * Math.cos(a), -Math.sin(a), -Math.sin(e) * Math.cos(a), Math.cos(e) * Math.sin(a), -Math.cos(a), Math.sin(e) * Math.sin(a), -Math.sin(e), 0, Math.cos(e)]; };
  for (const h of [22.5, 60, 88, -40]) for (const y of [20, 90, 130, 200, 260, 400, 560, 630]) await drag([500 + (y % 20 ? 100 : 0), y], [60, 0], { turn: high(h), steps: 4 });
}
if (what.includes('locks')) for (const [x, y] of [[60, 24], [60, 28], [28, 60], [100, 42], [100, 44], [100, 46], [100, 48], [100, 50], [8, 2], [12, 3], [16, 4], [20, 5], [30, 6], [60, 6], [200, 85], [200, 95]]) await drag(middle, [x, y], { steps: 10 });
if (what.includes('spins')) for (const [steps, by] of [[4, 100], [10, 100], [20, 100], [40, 100], [80, 100], [10, -50], [10, 20]]) await drag(middle, [by, 0], { steps, rest: 0 });
if (what.includes('drifts')) {
  const v = (a, b, c, d, e, f) => ({ xmin: a, xmax: b, ymin: c, ymax: d, zmin: e, zmax: f });
  for (const [n, view] of Object.entries({ x7: v(2, 12, -5, 5, -5, 5), x2: v(-3, 7, -5, 5, -5, 5), x4: v(-1, 9, -5, 5, -5, 5), x5: v(0, 10, -5, 5, -5, 5), x30: v(25, 35, -5, 5, -5, 5), z7: v(-5, 5, -5, 5, 2, 12), z2: v(-5, 5, -5, 5, -3, 7), xyz: v(1, 11, -9, 1, 4, 14) }))
    for (const a of ['wheel', 'button', 'wheelin']) await zoom(`${a} ${n}`, a === 'button' ? () => page.page.click('.dcg-action-zoomout') : async () => { await mouse.move(box.x + middle[0], box.y + middle[1]); await mouse.wheel(0, a === 'wheel' ? 100 : -100); }, view);
}
fs.writeFileSync(process.argv[2], JSON.stringify(out));
await page.close();
