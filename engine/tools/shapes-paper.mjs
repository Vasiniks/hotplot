// How Desmos Geometry draws its objects: small graphs on the real page, what each tells the canvas (folder/name.txt) and a picture of the paper
// (folder/name.png), then the engine's picture beside it (folder/name.both.png).
//   node tools/shapes-paper.mjs ask folder [name ...]        node tools/shapes-paper.mjs compare folder [engine program]
import fs from 'node:fs';
import { LISTEN } from './paper-listen.mjs';
import { compare } from './paper-compare.mjs';
import { open, sleep } from './pages.mjs';

const f = (name, ...args) => `\\operatorname{${name}}\\left(${args.join(',')}\\right)`, at = (x, y) => `\\left(${x},${y}\\right)`;
const [A, B, C, D] = [at(-6, -2), at(3, 2), at(5, -4), at(-3, 4)];
const alone = (latex, more = {}) => [{ latex, color: '#2d70b3', ...more }];
const cases = {
  segment: alone(f('segment', A, B)), line: alone(f('line', A, B)), ray: alone(f('ray', A, B)), vector: alone(f('vector', A, B)), circle: alone(f('circle', at(0, 0), '3')), arc: alone(f('arc', A, D, B)), polygon: alone(f('polygon', A, B, C)),
  turnedarc: alone(f('arc', B, D, A)), flatarc: alone(f('arc', A, at(0, 0), at(6, 2))), longray: alone(f('ray', B, A)), upline: alone(f('line', at(1, 1), at(1, 2))), arcfill: alone(f('arc', A, D, B), { fill: true }), circlefill: alone(f('circle', at(0, 0), '3'), { fill: true, fillOpacity: '0.6' }),
  shortvector: alone(f('vector', at(0, 0), at(0.3, 0.2))).concat(alone(f('vector', at(2, 0), at(2.1, 0)))).concat(alone(f('vector', at(4, 0), at(4, 0)))), thickvector: alone(f('vector', A, B), { lineWidth: '8', lineOpacity: '0.5' }), dashedvector: alone(f('vector', A, B), { lineStyle: 'DASHED', lineWidth: '4' }), thinvector: alone(f('vector', A, B), { lineWidth: '1' }),
  styles: ['DASHED', 'DOTTED', 'SOLID'].flatMap((lineStyle, i) => alone(f('segment', at(-6, i * 2), at(-1, i * 2 + 1)), { lineStyle }).concat(alone(f('circle', at(4, i * 2 - 2), '1.5'), { lineStyle, lineWidth: '5', lineOpacity: '0.4' }))),
  noline: alone(f('segment', A, B), { lines: false }).concat(alone(f('circle', at(0, 0), '3'), { lines: false, fill: true })), filledsegment: alone(f('segment', A, B), { fill: true }),
  angle: alone(f('angle', B, A, C), { color: '#000000' }), angleback: alone(f('angle', C, A, B), { color: '#000000' }), rightangle: alone(f('angle', at(0, 3), at(0, 0), at(3, 0)), { color: '#000000' }), slantright: alone(f('angle', at(3, 1), at(0, 0), at(-1, 3)), { color: '#000000' }), wideangle: alone(f('coterminal', f('angle', B, at(0, 0), C)), { color: '#000000' }),
  smallangle: alone(f('angle', at(5, 0.5), at(0, 0), at(5, 0)), { color: '#000000' }), halfangle: alone(f('angle', at(5, 0), at(0, 0), at(-5, 0)), { color: '#000000' }), directed: alone(f('directedangle', B, A, C), { color: '#000000' }), directedback: alone(f('directedangle', C, A, B), { color: '#000000' }), directedright: alone(f('directedangle', at(0, 3), at(0, 0), at(3, 0)), { color: '#000000' }),
  directedwide: alone(f('coterminal', f('directedangle', B, at(0, 0), C)), { color: '#000000' }), directedsmall: alone(f('directedangle', at(5, 0.5), at(0, 0), at(5, 0)), { color: '#000000' }), closeangle: alone(f('angle', at(0.2, 0.2), at(0, 0), at(0.3, 0)), { color: '#000000' }),
  anglelabel: alone(f('angle', B, A, C), { color: '#c74440', showLabel: true }), anglenamed: alone(f('angle', B, A, C), { color: '#c74440', showLabel: true, label: 'here' }), anglestyle: alone(f('angle', B, A, C), { color: '#c74440', lineWidth: '5', fillOpacity: '0.8', lineStyle: 'DASHED' }), anglelarge: alone(f('angle', B, A, C), { color: '#c74440', labelSize: '2', showLabel: true }),
  angles: alone(f('angles', f('polygon', A, B, C, D)), { color: '#000000' }), directedangles: alone(f('directedangles', f('polygon', A, B, C, D)), { color: '#000000' }),
  names: [{ latex: '\\token{1}=' + A, color: '#6042a6' }, { latex: '\\token{2}=' + B, color: '#6042a6' }, { latex: '\\token{3}=' + f('segment', '\\token{1}', '\\token{2}'), color: '#2d70b3' }, { latex: '\\token{4}=' + f('glider', '\\token{3}', '0.3'), color: '#6042a6' }, { latex: '\\token{5}=' + f('midpoint', '\\token{3}'), color: '#6042a6' }, { latex: 'P=' + C, color: '#6042a6' }, { latex: at(-4, 3), color: '#6042a6' }],
  labels: [{ latex: '\\token{1}=' + A, color: '#6042a6', showLabel: true, label: 'A' }, { latex: '\\token{2}=' + B, color: '#6042a6', showLabel: true }, { latex: '\\token{3}=' + f('segment', '\\token{1}', '\\token{2}'), color: '#2d70b3', showLabel: true, label: 'side' }, { latex: '\\token{4}=' + f('circle', at(2, -3), '2'), color: '#388c46', showLabel: true, label: 'round' }, { latex: '\\token{5}=' + f('polygon', at(-8, 3), at(-4, 3), at(-5, 6)), color: '#2d70b3', showLabel: true, label: 'three' }],
  sides: [[at(-8, 0), at(-4, 0)], [at(-2, -4), at(-2, 0)], [at(0, 0), at(3, 3)], [at(4, 3), at(7, 0)], [at(-8, -4), at(-4, -2)], [at(9, -1), at(5, -4)], [at(3, -1), at(0, -4)]].map(([a, b], i) => ({ latex: '\\token{' + (i + 1) + '}=' + f('segment', a, b), color: '#2d70b3', showLabel: true, label: 'side' })),
  sidesempty: [f('segment', at(-8, 0), at(-4, 1)), f('vector', at(-2, -4), at(-1, 0)), f('line', at(0, 0), at(3, 3)), f('ray', at(4, 3), at(7, 0)), f('arc', at(-8, -4), at(-6, -2), at(-4, -3)), f('circle', at(6, -2), '1')].map((latex, i) => ({ latex: '\\token{' + (i + 1) + '}=' + latex, color: '#2d70b3', showLabel: true })),
  sidesnamed: [f('segment', at(-8, 0), at(-4, 1)), f('vector', at(-2, -4), at(-1, 0)), f('line', at(0, 0), at(3, 3)), f('ray', at(4, 3), at(7, 0)), f('arc', at(-8, -4), at(-6, -2), at(-4, -3)), f('circle', at(6, -2), '1')].map((latex, i) => ({ latex: '\\token{' + (i + 1) + '}=' + latex, color: '#2d70b3', showLabel: true, label: 'word' })),
  thickdirected: alone(f('directedangle', B, A, C), { color: '#000000', lineWidth: '5' }).concat(alone(f('directedangle', at(8, 4), at(4, 2), at(4, 0)), { color: '#000000', lineWidth: '8', lineOpacity: '0.5' })).concat(alone(f('angle', at(-2, 4), at(-2, 1), at(1, 1)), { color: '#000000', lineWidth: '6' })),
  radians: Object.assign([f('angle', B, A, C), f('angle', at(0, 3), at(0, 0), at(3, 0)), f('directedangle', at(8, 0), at(6, 0), at(8, 3))].flatMap(l => alone(l, { color: '#000000' })), { graph: { degreeMode: false, measureAnglesInDegrees: false } }),
  order: [{ latex: at(1, 0), color: '#c74440', pointSize: '30' }, { latex: 'y=x', color: '#388c46' }, { latex: '\\token{1}=' + f('polygon', at(-3, -3), at(3, -3), at(0, 3)), color: '#2d70b3', fillOpacity: '1' }, { latex: '\\token{2}=' + f('segment', at(-5, 0), at(5, 0)), color: '#000000', lineWidth: '12' }, { latex: '\\token{3}=' + f('midpoint', '\\token{2}'), color: '#fa7e19', pointSize: '30' },
    { latex: '\\token{4}=' + f('polygon', at(-1, -1), at(4, -1), at(4, 1)), color: '#6042a6', fillOpacity: '1' }, { latex: '\\token{5}=' + f('circle', at(0, 0), '2'), color: '#c74440', lineWidth: '12' }, { latex: '\\token{6}=' + f('angle', at(2, 2), at(0, 0), at(2, -1)), color: '#000000', lineWidth: '6' }, { latex: '\\token{7}=' + at(2, 0), color: '#388c46' }, { latex: f('polygon', at(-1, 0), at(1, 1), at(0, 2)), color: '#fa7e19', fillOpacity: '1' }, { latex: f('segment', at(-1, 2), at(3, -2)), color: '#fa7e19', lineWidth: '12' }],
  lists: alone(f('segment', `\\left[${A},${B}\\right]`, C)).concat(alone(f('circle', at(-3, 1), '\\left[1,2,3\\right]'), { color: '#388c46' })).concat(alone(f('angle', `\\left[${at(5, 4)},${at(3, 5)}\\right]`, at(3, 1), at(6, 1)), { color: '#000000' })),
};
const graph = list => ({  version: 11, graph: { viewport: { xmin: -10, ymin: -7.5, xmax: 10, ymax: 7.5 }, showGrid: false, showXAxis: false, showYAxis: false, degreeMode: true, product: 'geometry-calculator', ...list.graph }, doNotMigrateMovablePointStyle: true,
  expressions: { list: [{ type: 'folder', id: '**dcg_geo_folder**', title: 'geometry', secret: true }, ...[...list].sort((a, b) => /token/.test(b.latex) - /token/.test(a.latex)).map((e, i) => ({ type: 'expression', id: 'e' + i, ...(/token/.test(e.latex) ? { folderId: '**dcg_geo_folder**' } : {}), ...e }))] } });

const [what, folder, ...rest] = process.argv.slice(2);
fs.mkdirSync(folder, { recursive: true });
if (what === 'ask') {
  const p = await open('geometry', { width: 1220, height: 700 });
  await p.page.evaluate(LISTEN);
  await p.page.evaluate(() => Calc.updateSettings({ expressions: false }));
  await sleep(800);
  for (const [name, list] of Object.entries(cases)) {
    if (rest.length && !rest.includes(name)) continue;
    await p.page.evaluate(s => Calc.setState(s), graph(list));
    await sleep(900);
    const got = await p.page.evaluate(async () => {
      calls.length = 0; Calc.resize(); Calc.controller?.requestRedrawGraph?.();
      await new Promise(r => setTimeout(r, 500));
      const c = [...document.querySelectorAll('canvas')].map(c => c.getBoundingClientRect()).sort((a, b) => b.width * b.height - a.width * a.height)[0];
      return { calls: [...calls], box: [c.x, c.y, c.width, c.height], paper: Calc.graphpaperBounds, state: Calc.getState() };
    });
    fs.writeFileSync(`${folder}/${name}.txt`, JSON.stringify([got.box, got.paper]) + '\n' + got.calls.map(c => Array.isArray(c) ? c.join(' ') : c).join('\n'));
    const [x, y, width, height] = got.box;
    fs.writeFileSync(`${folder}/${name}.state.json`, JSON.stringify({ size: [width, height], state: got.state }));
    await p.page.screenshot({ path: `${folder}/${name}.png`, clip: { x, y, width, height } });
  }
  console.log(p.log.slice(0, 5));
  await p.close();
} else {
  const read = name => JSON.parse(fs.readFileSync(`${folder}/${name}.state.json`, 'utf8'));
  const all = Object.keys(cases).filter(n => fs.existsSync(`${folder}/${n}.state.json`)).map(name => ({ name }));
  await compare(all, folder, rest[0], c => read(c.name).state, c => read(c.name).size);
}
