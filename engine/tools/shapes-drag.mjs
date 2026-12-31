// What dragging does in Desmos Geometry: objects and points on them are taken with the mouse on the real page; the formulas after that, how the
// paper lies, and the cursor before the button is pressed.   node tools/shapes-drag.mjs > tests/shapes-drag.json
import { open, sleep } from './pages.mjs';
const f = (name, ...args) => `\\operatorname{${name}}\\left(${args.join(',')}\\right)`, at = (x, y) => `\\left(${x},${y}\\right)`, T = n => `\\token{${n}}`;
const free = [T(1) + '=' + at(-6, -2), T(2) + '=' + at(3, 2), T(3) + '=' + at(5, -4)];
const cases = {
  gliderSegment: [[...free, T(4) + '=' + f('segment', T(1), T(2)), T(5) + '=' + f('glider', T(4), '0.3')], [-3.3, -0.8]],
  gliderLine: [[...free, T(4) + '=' + f('line', T(1), T(2)), T(5) + '=' + f('glider', T(4), '0.3')], [-3.3, -0.8]],
  gliderCircle: [[...free, T(4) + '=' + f('circle', at(0, 0), '3'), T(5) + '=' + f('glider', T(4), '0.25')], [0, 3]],
  gliderArc: [[...free, T(4) + '=' + f('arc', T(1), at(-3, 4), T(2)), T(5) + '=' + f('glider', T(4), '0')], [-6, -2]],
  gliderPolygon: [[...free, T(4) + '=' + f('polygon', T(1), T(2), T(3)), T(5) + '=' + f('glider', T(4), '1.5')], [4, -1]],
  gliderRay: [[...free, T(4) + '=' + f('ray', T(1), T(2)), T(5) + '=' + f('glider', T(4), '0.3')], [-3.3, -0.8]],
  gliderNamed: [[...free, T(4) + '=' + f('segment', T(1), T(2)), 'a=0.3', T(5) + '=' + f('glider', T(4), 'a')], [-3.3, -0.8]],
  segment: [[...free, T(4) + '=' + f('segment', T(1), T(2))], [-1.5, 0]],
  polygon: [[...free, T(4) + '=' + f('polygon', T(1), T(2), T(3))], [1, -1.5]],
  polygonSide: [[...free, T(4) + '=' + f('polygon', T(1), T(2), T(3))], [-1.5, 0]],
  circle: [[...free, T(4) + '=' + f('circle', T(1), T(2))], [-6 + 9.8488578 * Math.cos(0.1), -2 + 9.8488578 * Math.sin(0.1)]],
  circleRadius: [[...free, T(4) + '=' + f('circle', T(3), '2')], [3, -4]],
  arc: [[...free, T(4) + '=' + f('arc', T(1), at(-3, 4), T(2))], [-3, 4]],
  midpoint: [[...free, T(4) + '=' + f('midpoint', T(1), T(2))], [-1.5, 0]],
  mixed: [[...free, T(4) + '=' + f('midpoint', T(1), T(2)), T(5) + '=' + f('segment', T(4), T(3))], [1.75, -2]],
  point: [free, [3, 2]], typedSegment: [[f('segment', at(-6, -2), at(3, 2))], [-1.5, 0]], line: [[...free, T(4) + '=' + f('line', T(1), T(2))], [-1.5, 0]],
  vector: [[...free, T(4) + '=' + f('vector', T(1), T(2))], [-1.5, 0]], angle: [[...free, T(4) + '=' + f('angle', T(1), T(3), T(2))], [4.8, -3.9]],
  toGlider: [[...free, T(4) + '=' + f('segment', T(1), T(2)), T(5) + '=' + f('glider', T(4), '0.3'), T(6) + '=' + f('segment', T(5), T(3))], [0.85, -2.4]],
  halfTyped: [[...free, T(4) + '=' + f('segment', T(1), at(3, 2))], [-1.5, 0]],
  sliderPoint: [[...free, 'a=3', 'Q=\\left(a,2\\right)', T(4) + '=' + f('segment', T(1), 'Q')], [-1.5, 0]],
  sumPoint: [[...free, T(5) + '=' + T(1) + '+' + at(9, 4), T(4) + '=' + f('segment', T(1), T(5))], [-1.5, 0]],
  moved: [[...free, T(5) + '\\left(x\\right)=' + f('translate', 'x', T(1), T(3)), T(6) + '=' + f('segment', T(1), T(2)), T(7) + '=' + T(5) + '\\left(' + T(6) + '\\right)'], [9.5, -2]],
  parallel: [[...free, T(4) + '=' + f('segment', T(1), T(2)), T(5) + '=' + f('parallel', T(4), T(3))], [5, -4]],
  parallelLine: [[...free, T(4) + '=' + f('segment', T(1), T(2)), T(5) + '=' + f('parallel', T(4), T(3))], [8, -2.6667]],
  intersection: [[...free, 'P=\\left(-3,3\\right)', T(4) + '=' + f('segment', T(1), T(2)), T(5) + '=' + f('segment', T(3), 'P'), T(6) + '=' + f('intersection', T(4), T(5))], [-0.2211, 0.5684]],
  namedPoints: [['P=\\left(-6,-2\\right)', 'R=\\left(3,2\\right)', 'S=' + f('segment', 'P', 'R')], [-1.5, 0]],
  unnamed: [['P=\\left(-6,-2\\right)', 'R=\\left(3,2\\right)', f('segment', 'P', 'R')], [-1.5, 0]],
  curveBeside: [['P=\\left(-6,-2\\right)', 'R=\\left(3,2\\right)', 'y=0', f('segment', 'P', 'R')], [-1.5, 0]],
  gliderUnnamed: [['P=\\left(-6,-2\\right)', 'R=\\left(3,2\\right)', 'S=' + f('segment', 'P', 'R'), f('glider', 'S', '0.3')], [-3.3, -0.8]],
  gliderTyped: [[f('glider', f('segment', at(-6, -2), at(3, 2)), '0.3'), 'G=' + f('glider', f('segment', at(-6, 0), at(3, 4)), '0.3')], [-3.3, 1.2]],
  gliderNamedLetter: [['G=' + f('glider', f('segment', at(-6, -2), at(3, 2)), '0.3')], [-3.3, -0.8]],
  sliderCircle: [[...free, 'a=2', T(4) + '=' + f('circle', T(3), 'a')], [3, -4]],
  sliderTyped: [[...free, 'a=2', T(4) + '=' + f('circle', T(3), 'a+1')], [2, -4]],
  gliderSum: [['G=' + f('glider', f('segment', at(-6, -2), at(3, 2)), '0.1+0.2')], [-3.3, -0.8]],
  clicked: [[...free, T(4) + '=' + f('polygon', T(1), T(2), T(3)), T(5) + '=' + f('polygon', at(-1, -1), at(3, -1), at(1, -3))], [1, -1.5]],
  list: [['P=\\left(-6,-2\\right)', 'L=\\left[\\left(3,2\\right),\\left(3,3\\right)\\right]', f('segment', 'P', 'L')], [-1.5, 0]],
};
const p = await open('geometry', { width: 1220, height: 700 });
await sleep(500);
await p.page.evaluate(() => Calc.updateSettings({ expressions: false }));
await sleep(500);
const rows = [];
for (const [name, [all, from]] of Object.entries(cases)) {
  // what is in the folder has to stand together
  const list = [...all].sort((a, b) => /token/.test(b) - /token/.test(a));
  const state = { version: 11, graph: { viewport: { xmin: -10, ymin: -7.5, xmax: 10, ymax: 7.5 }, showGrid: false, showXAxis: false, showYAxis: false, degreeMode: true, product: 'geometry-calculator' }, doNotMigrateMovablePointStyle: true,
    expressions: { list: [{ type: 'folder', id: '**dcg_geo_folder**', title: 'geometry', secret: true }, ...list.map((latex, i) => ({ type: 'expression', id: 'e' + i, ...(/token/.test(latex) ? { folderId: '**dcg_geo_folder**' } : {}), color: '#2d70b3', latex }))] } };
  for (const by of [[50, 30], [-40, 7], [3, 200], [900, -900]]) {
    await p.page.evaluate(s => Calc.setState(s), state);
    await sleep(300);
    const box = await p.page.evaluate(() => { const c = [...document.querySelectorAll('canvas')].map(c => c.getBoundingClientRect()).sort((a, b) => b.width * b.height - a.width * a.height)[0]; return [c.x, c.y, c.width, c.height]; });
    const [x, y] = [box[2] / 2 + box[2] / 20 * from[0], box[3] / 2 - box[2] / 20 * from[1]], go = (x, y) => p.page.mouse.move(box[0] + x, box[1] + y);
    await go(x + 1, y);
    await sleep(30);
    await go(x, y);
    await sleep(60);
    const cursor = await p.page.evaluate(([x, y]) => getComputedStyle(document.elementFromPoint(x, y)).cursor, [box[0] + x, box[1] + y]);
    await p.page.mouse.down();
    for (let k = 1; k <= 5; k++) { await go(x + by[0] * k / 5, y + by[1] * k / 5); await sleep(30); }
    await p.page.mouse.up();
    await sleep(200);
    const [after, v] = await p.page.evaluate(() => { const s = Calc.getState(); return [s.expressions.list.filter(e => e.latex).map(e => e.latex), s.graph.viewport]; });
    rows.push(JSON.stringify({ name, list, size: box.slice(2), at: [x, y], by, cursor, after, left: v.xmin }));
  }
}
await p.close();
console.log('[\n' + rows.join(',\n') + '\n]');
