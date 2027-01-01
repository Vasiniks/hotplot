// The 3D calculator's page beside the engine: pictures of small graphs, each with one thing to look at.
//   node tools/space-paper.mjs ask folder [names]        photographs the real page; the graph lies beside each picture
//   node tools/space-paper.mjs compare folder engine.exe [names]   name.both.png is page, engine, difference
import fs from 'node:fs';
import { compare } from './paper-compare.mjs';
import { open, sleep } from './pages.mjs';

const DEFAULT = [-0.5132799671593365, -0.8314696123025455, -0.21260752369181402, 0.7681777567114165, -0.555570233019602, 0.3181896451432086, -0.3826834323650898, 0, 0.9238795325112867];
const FRONT = [1, 0, 0, 0, 1, 0, 0, 0, 1], TOP = [0, 0, 1, 0, 1, 0, -1, 0, 0], LOW = [0.7071, 0, -0.7071, 0, 1, 0, 0.7071, 0, 0.7071];
const bare = { showBox3D: false, showPlane3D: false, showAxis3D: false, showNumbers3D: false, showAxisLabels3D: false };
const p = (...l) => `\\left(${l.join(',')}\\right)`, f = (n, ...l) => `\\operatorname{${n}}${p(...l)}`, view = (a, b, c = a, d = b, e = a, g = b) => ({ viewport: { xmin: a, xmax: b, ymin: c, ymax: d, zmin: e, zmax: g } });
const surface = (latex, more = {}) => ({ latex, parametricDomain3Du: { min: '0', max: '1' }, parametricDomain3Dv: { min: '0', max: '1' }, ...more });
const one = (latex, graph = bare, more = {}) => [graph, [{ latex, ...more }]];
const cases = {
  empty: [{}, []], emptyFront: [{ worldRotation3D: FRONT }, []], emptyTop: [{ worldRotation3D: TOP }, []], emptyLow: [{ worldRotation3D: LOW }, []], emptyFlat: [{ perspectiveDistortion: 0 }, []],
  emptyWide: [{ ...view(-3, 17, -40, 40, 0, 1000) }, []], emptySmall: [{ ...view(-0.02, 0.02) }, []], emptyAway: [{ ...view(3, 13) }, []], emptyBent: [{ perspectiveDistortion: 5.3 }, []], emptyDeep: [{ perspectiveDistortion: 8 }, []],
  axes: [{ ...bare, showAxis3D: true }, []], numbers: [{ ...bare, showAxis3D: true, showNumbers3D: true }, []], letters: [{ ...bare, showAxis3D: true, showAxisLabels3D: true }, []], plane: [{ ...bare, showPlane3D: true }, []], box: [{ ...bare, showBox3D: true }, []],
  noGrid: [{ showGrid: false }, []], numbersOnly: [{ ...bare, showNumbers3D: true, showAxisLabels3D: true }, []], unlit: [{ disableLighting: true }, [{ latex: 'z=\\sin\\left(x\\right)' }]],
  sine: one('z=\\sin\\left(x\\right)\\cos\\left(y\\right)', {}), steep: one('z=\\tan\\left(x\\right)'), step: one('z=\\operatorname{floor}\\left(x\\right)'), high: one('z=x^2+y^2'), root: one('z=\\sqrt{9-x^2-y^2}'), named: one('f\\left(x,y\\right)=\\frac{xy}{5}'), one: one('g\\left(x\\right)=x^2'),
  overX: one('x=y^2-z'), overY: one('y=\\sin\\left(z\\right)+x'), limited: one('z=x\\left\\{x^2+y^2<9\\right\\}'), many: one('z=\\left[-2,0,2\\right]+\\frac{x}{4}'), polar: one('z=r\\cos\\left(2\\theta\\right)'), tube: one('r=2+\\cos\\left(z\\right)'),
  ball: one('x^2+y^2+z^2=9'), saddle: one('x^2-y^2=z^2+1'), spherical: one('\\rho=2+\\cos\\left(4\\phi\\right)'), flower: one('\\rho=3\\sin\\left(\\phi\\right)\\cos\\left(2\\theta\\right)'),
  line2: one('y=x^2'), circle2: one('x^2+y^2=9'), extended: one('x^2+y^2=9', bare, { extendTo3D: true }), polar2: one('r=3'), area2: one('y>x^2'), areaExtended: one('y>x^2', bare, { extendTo3D: true }), dashed2: one('y=x^2', bare, { lineStyle: 'DASHED' }),
  above: one('z>\\sin\\left(x\\right)'), inside: one('x^2+y^2+z^2<9'), between: one('0<z<x'),
  curve: one(p('3\\cos\\left(t\\right)', '3\\sin\\left(t\\right)', '\\frac{t}{3}'), bare, { parametricDomain: { min: '-6', max: '6' } }), curve2: one(p('3\\cos\\left(t\\right)', '\\sin\\left(t\\right)'), bare, { parametricDomain: { min: '0', max: '6.3' } }), curveThick: one(p('3\\cos\\left(t\\right)', '3\\sin\\left(t\\right)', '\\frac{t}{3}'), bare, { parametricDomain: { min: '-6', max: '6' }, lineWidth: '10' }),
  curveDots: one(p('t', '\\sin\\left(t\\right)', '0'), bare, { parametricDomain: { min: '-4', max: '4' }, lineStyle: 'DOTTED', lineWidth: '4' }), curveOut: one(p('t', 't', 't'), bare, { parametricDomain: { min: '-9', max: '9' } }),
  sheet: [bare, [surface(p('4u', '4v', '4uv'))]], ring: [bare, [surface(p('\\left(3+\\cos\\left(v\\right)\\right)\\cos\\left(u\\right)', '\\left(3+\\cos\\left(v\\right)\\right)\\sin\\left(u\\right)', '\\sin\\left(v\\right)'), { parametricDomain3Du: { min: '0', max: '2\\pi' }, parametricDomain3Dv: { min: '0', max: '2\\pi' } })]],
  points: one(`\\left[${p(1, 2, 3)},${p(-2, 0, 1)},${p(0, -3, -2)}\\right]`), pointSizes: [bare, [1, 2, 5, 9, 20].map((n, i) => ({ latex: p(0, 2 * i - 4, 0), pointSize: String(n) }))], pointOpen: one(p(0, 0, 0), bare, { pointStyle: 'OPEN', pointSize: '20' }), pointCross: one(p(0, 0, 0), bare, { pointStyle: 'CROSS', pointSize: '20' }),
  point2: one(p(2, 1)), pointNamed: one('P=' + p(1, 2, 3)), pointFaint: one(p(0, 0, 0), bare, { pointSize: '20', pointOpacity: '0.4' }), pointOut: one(p(6, 0, 0)), pointLabel: one(p(1, 2, 3), bare, { showLabel: true }), pointWords: one(p(1, 2, 3), bare, { showLabel: true, label: 'Hello' }),
  joined: one(`\\left[${p(1, 2, 3)},${p(-2, 0, 1)},${p(0, -3, -2)}\\right]`, bare, { lines: true, points: true }), joined2: one(`\\left[${p(1, 2)},${p(-2, 0)},${p(0, -3)}\\right]`, bare, { lines: true }), polygon2: one(f('polygon', p(1, 2), p(-2, 0), p(0, -3))),
  segment: one(f('segment', p(-3, -2, -1), p(3, 2, 1))), segmentThick: one(f('segment', p(-3, -2, -1), p(3, 2, 1)), bare, { lineWidth: '10' }), segmentOut: one(f('segment', p(-9, -2, -1), p(9, 2, 1))), segmentEnds: one(f('segment', p(-3, -2, -1), p(3, 2, 1)), bare, { points: true, lineWidth: '5' }),
  vector: one(f('vector', p(0, 0, 0), p(3, 2, 1))), vectorThick: one(f('vector', p(0, 0, 0), p(3, 2, 1)), bare, { lineWidth: '6' }), vectorShort: one(f('vector', p(0, 0, 0), p(0, 0.2, 0)), bare, { lineWidth: '6' }), vector2: one(f('vector', p(0, 0), p(3, 2))),
  triangle: one(f('triangle', p(0, 0, 0), p(3, 2, 1), p(1, 0, 3))), triangleBack: one(f('triangle', p(1, 0, 3), p(3, 2, 1), p(0, 0, 0))), triangleOut: one(f('triangle', p(0, 0, 0), p(9, 2, 1), p(1, 0, 3))), triangleLines: one(f('triangle', p(0, 0, 0), p(3, 2, 1), p(1, 0, 3)), bare, { lines: false }), triangleFaint: one(f('triangle', p(0, 0, 0), p(3, 2, 1), p(1, 0, 3)), bare, { fillOpacity: '0.3' }),
  // something that lies in the plane of the grid
  onPlane: one('z=0', {}), onPlaneTop: one('z=0', { worldRotation3D: TOP }), onPlaneLow: one('z=0', { worldRotation3D: LOW }), onPlaneFlat: one('x^2+y^2<9', {}), onPlaneLine: one('y=x', {}), onPlaneNear: one('z=0.01', {}), onPlaneNear2: one('z=0.05', {}), onPlaneNear3: one('z=-0.01', {}),
  // arithmetic with objects
  sphereMinus: one(f('sphere', p(1, 0, 0), '-2')), sphereTwice: one('2' + f('sphere', p(1, 0, 1), '1')), sphereTurned: one('-' + f('sphere', p(2, 0, 1), '2')), sphereMoved: one(f('sphere', p(1, 0, 0), '2') + '+' + p(0, 0, 2)),
  segmentTwice: one('2' + f('segment', p(0, 0, 0), p(1, 2, 1)) + '-' + p(0, 0, 2)), segmentFrom: one(p(1, 2, 1) + '-' + f('segment', p(0, 0, 0), p(3, 2, 1))), triangleHalf: one(`\\frac{${f('triangle', p(4, 0, 0), p(0, 4, 0), p(0, 0, 4))}}{2}`),
  vectorSum: one(f('vector', p(0, 0, 0), p(1, 2, 3)) + '+' + f('vector', p(0, 0, 0), p(2, 0, 1))), vectorCross: one(f('vector', p(0, 0, 0), p(1, 2, 3)) + '\\times' + f('vector', p(1, 0, 0), p(2, 0, 1))), vectorMinus: one('-' + f('vector', p(1, 0, 0), p(1, 2, 3))),
  vectorSum2: one(f('vector', p(1, 0, 0), p(1, 2, 3)) + '+' + f('vector', p(0, 1, 1), p(2, 0, 1))), vectorLess: one(f('vector', p(1, 0, 0), p(1, 2, 3)) + '-' + f('vector', p(0, 1, 1), p(2, 0, 1))), vectorHalf: one(`\\frac{${f('vector', p(1, 0, 0), p(1, 2, 3))}}{2}`), vectorCross2: one(f('vector', p(0, 1, 1), p(1, 2, 3)) + '\\times' + f('vector', p(1, 0, 0), p(2, 0, 1))),
  vectorFlat: one('2' + f('vector', p(1, 1), p(1, 2)) + '+' + f('vector', p(-1, 1), p(2, 2))),
  vectorOne: one(f('vector', p(1, 2, 3))), vectorTwo: one(f('vector', '1', '2')), midSegment: one(f('midpoint', f('segment', p(0, 0, 0), p(1, 2, 3))), bare, { pointSize: '9' }), segmentFlat: one(f('segment', p(-3, -2), p(3, 2)) + '+' + p(1, 1)), vectorStart: one(f('start', f('vector', p(1, 2, 3), p(0, 0, 0))), bare, { pointSize: '9' }),
  sphere: one(f('sphere', p(1, 0, 0), '2')), sphereOut: one(f('sphere', p(4, 0, 0), '2')), sphereWide: one(f('sphere', p(0, 0, 0), '2'), { ...bare, ...view(-5, 5, -10, 10) }),
  bigEdge: [{ ...bare, showBox3D: true }, [{ latex: p(4.5, 0, 0), pointSize: '60' }, { latex: p(0, 4, 4.5), pointSize: '30' }]],
  bigTop: [{ ...bare, worldRotation3D: TOP }, [{ latex: p(4.5, 0), pointSize: '100' }]],
  polarBox: one('z=r'),
  oval: [{ ...bare, ...view(-5, 5, -10, 10) }, [{ latex: p(0, 0, 0), pointSize: '20' }, { latex: 'x^2+y^2+z^2=9' }]], coloured: one('z=\\sin\\left(x\\right)\\cos\\left(y\\right)', bare, { colorLatex: '\\operatorname{rgb}\\left(255,100\\left(z+1\\right),0\\right)' }), colouredList: one(`\\left[${p(1, 2, 3)},${p(-2, 0, 1)}\\right]`, bare, { colorLatex: '\\left[\\operatorname{rgb}\\left(255,0,0\\right),\\operatorname{rgb}\\left(0,200,0\\right)\\right]', pointSize: '12' }),
  crossing: [{}, [{ latex: 'x^2+y^2+z^2=9', color: '#c74440' }, { latex: 'z=0.2x' }]],
};
// from higher and lower, and from all around: how letters and numbers turn
const from = (around, high) => { const [a, h] = [around, high].map(d => d * Math.PI / 180), away = [-Math.cos(h) * Math.cos(a), -Math.cos(h) * Math.sin(a), -Math.sin(h)], up = [-Math.sin(h) * Math.cos(a), -Math.sin(h) * Math.sin(a), Math.cos(h)], left = [Math.sin(a), -Math.cos(a), 0]; return { worldRotation3D: [0, 1, 2].flatMap(k => [away[k], left[k], up[k]]) }; };
for (const high of [-50, -20, 10, 30, 40, 50, 60, 70, 80, 88]) cases[`high${high}`] = [from(-60, high), []];
for (const around of [-170, -135, -95, -80, -45, -20, -5, 5, 30, 45, 80, 100, 135, 170]) cases[`around${around}`] = [from(around, 25), []];
// how far apart lines and numbers are
for (const wide of [11, 12, 13, 14, 15, 16, 18, 22, 25, 28, 30, 33, 40, 45, 50, 60, 70, 80, 90]) cases[`wide${wide}`] = [{ worldRotation3D: TOP, perspectiveDistortion: 0, ...view(-wide / 2, wide / 2) }, []];
const window = (process.env.WINDOW ?? '1000x700').split('x').map(Number);
// colours that hang on the place; Desmos takes a colour only by its name
const inks = {
  paintXY: [{ ...bare, worldRotation3D: TOP }, [{ latex: 'z=0', colorLatex: '\\operatorname{rgb}\\left(255\\left\\{x^2+y^2<9:1,0\\right\\},50x,0\\right)' }]],
  paintFine: [{ ...bare, worldRotation3D: TOP, disableLighting: true }, [{ latex: 'z=0', colorLatex: '\\operatorname{hsv}\\left(3600x,1,\\operatorname{mod}\\left(20y,1\\right)\\right)' }]],
  paintZ: one('z=\\sin\\left(x\\right)\\cos\\left(y\\right)', bare, { colorLatex: '\\operatorname{rgb}\\left(127\\left(z+1\\right),0,0\\right)' }),
  paintBall: one('x^2+y^2+z^2=16', bare, { colorLatex: '\\operatorname{hsv}\\left(40x,1,\\left\\{z>y:1,0.5\\right\\}\\right)' }),
  paintUV: [bare, [surface('\\left(4u,4v,uv\\right)', { colorLatex: '\\operatorname{hsv}\\left(360u,1,\\left\\{v>0.5:1,0.5\\right\\}\\right)' })]],
  paintUVx: [bare, [surface('\\left(4u,4v,uv\\right)', { colorLatex: '\\operatorname{rgb}\\left(60x,60y,0\\right)' })]],
  paintT: [bare, [{ latex: '\\left(4\\cos\\left(6t\\right),4\\sin\\left(6t\\right),4t\\right)', lineWidth: '10', colorLatex: '\\operatorname{hsv}\\left(360t,1,1\\right)' }]],
  paintTx: [bare, [{ latex: '\\left(4\\cos\\left(6t\\right),4\\sin\\left(6t\\right),4t\\right)', lineWidth: '10', colorLatex: '\\operatorname{rgb}\\left(50x,50y,0\\right)' }]],
  paintR: one('z=r', bare, { colorLatex: '\\operatorname{hsv}\\left(60r,1,1\\right)' }),
  paintTheta: one('z=x', bare, { colorLatex: '\\operatorname{hsv}\\left(60\\theta,1,1\\right)' }),
  paintF: one('f\\left(x,y\\right)=x', bare, { colorLatex: '\\operatorname{rgb}\\left(50x,50y,0\\right)' }),
  paintSphere: [bare, [{ latex: f('sphere', p(0, 0, 0), 3), colorLatex: '\\operatorname{rgb}\\left(50x,50y,0\\right)' }, { latex: p(4, 4, 4), colorLatex: '\\operatorname{rgb}\\left(50x,50y,0\\right)' }]],
  paintFlat: one('x^2+y^2<9', bare, { colorLatex: '\\operatorname{rgb}\\left(50x,50y,0\\right)' }),
  paintLine: one('y=x', bare, { colorLatex: '\\operatorname{rgb}\\left(50x,50y,0\\right)', lineWidth: '10' }),
  paintList: one('z=[-3,0,3]', bare, { colorLatex: '\\operatorname{hsv}\\left([0,120,240],\\frac{\\left|x\\right|}{5},1\\right)' }),
  nanRgb: [{ ...bare, worldRotation3D: TOP, disableLighting: true }, [{ latex: 'z=0', colorLatex: '\\operatorname{rgb}\\left(100\\left\\{x>0:1\\right\\},200\\left\\{y>0:1\\right\\},50\\right)' }]],
  nanSat: [{ ...bare, worldRotation3D: TOP, disableLighting: true }, [{ latex: 'z=0', colorLatex: '\\operatorname{hsv}\\left(100,\\left\\{x>0:1\\right\\},\\left\\{y>0:1\\right\\}\\right)' }]],
  nanHue: [{ ...bare, worldRotation3D: TOP, disableLighting: true }, [{ latex: 'z=0', colorLatex: '\\operatorname{hsv}\\left(\\left\\{x>0:100\\right\\},1,1\\right)' }]],
  nanIf: [{ ...bare, worldRotation3D: TOP, disableLighting: true }, [{ latex: 'z=0', colorLatex: '\\left\\{x>0:\\operatorname{rgb}\\left(255,0,0\\right)\\right\\}' }]],
  paintLab: [{ ...bare, worldRotation3D: TOP, disableLighting: true }, [{ latex: 'z=0', colorLatex: '\\operatorname{oklab}\\left(0.7,\\frac{x}{10},\\frac{y}{10}\\right)' }]],
  paintLch: [{ ...bare, worldRotation3D: TOP, disableLighting: true }, [{ latex: 'z=0', colorLatex: '\\operatorname{oklch}\\left(\\frac{x+5}{10},0.2,72y\\right)' }]],
  paintOk: [{ ...bare, worldRotation3D: TOP, disableLighting: true }, [{ latex: 'z=0', colorLatex: '\\operatorname{okhsv}\\left(72y,\\frac{x+5}{10},0.9\\right)' }]],
  paintOut: [{ ...bare, worldRotation3D: TOP, disableLighting: true }, [{ latex: 'z=0', colorLatex: '\\operatorname{hsv}\\left(60x,\\frac{y}{2},1.5\\right)' }]],
  paintBad: one('z=x', bare, { colorLatex: '\\operatorname{rgb}\\left(\\frac{100}{\\left\\{x>0:1\\right\\}},400y,-20\\right)' }),
};
for (const [n, [graph, list]] of Object.entries(inks)) {
  const colors = [...new Set(list.map(e => e.colorLatex))];
  cases[n] = [graph, [...list.map(e => ({ ...e, colorLatex: `c_{${colors.indexOf(e.colorLatex)}}` })), ...colors.map((c, i) => ({ latex: `c_{${i}}=${c}` }))]];
}
const [what, folder, ...rest] = process.argv.slice(2);
fs.mkdirSync(folder, { recursive: true });
const read = name => JSON.parse(fs.readFileSync(`${folder}/${name}.state.json`, 'utf8'));
// graphs from files instead: STATES=folder (they are somebody's work and stay out of the repository)
if (process.env.STATES) for (const f of fs.readdirSync(process.env.STATES)) {
  const state = JSON.parse(fs.readFileSync(`${process.env.STATES}/${f}`, 'utf8'));
  if (state.graph?.product === 'graphing-3d') cases[f.replace('.json', '')] = state;
}
if (process.env.STATES) for (const n of Object.keys(cases)) if (Array.isArray(cases[n])) delete cases[n];
if (what === 'ask') {
  const start = async () => {
    const page = await open('3d', { width: window[0], height: window[1] });
    await sleep(1000);
    await page.page.evaluate(() => {
      Calc.updateSettings({ expressions: false });
      for (const c of document.querySelectorAll('canvas')) c.addEventListener('webglcontextlost', () => { globalThis.gone = true; });
    });
    await sleep(500);
    return page;
  };
  let page = await start();
  for (const name of Object.keys(cases).filter(n => !rest.length || rest.includes(n))) {
    const [graph, list] = Array.isArray(cases[name]) ? cases[name] : [];
    const state = !graph ? cases[name] : { version: 11, graph: { viewport: { xmin: -5, xmax: 5, ymin: -5, ymax: 5, zmin: -5, zmax: 5 }, product: 'graphing-3d', threeDMode: true, worldRotation3D: DEFAULT, axis3D: [0, 0, 1], ...graph }, expressions: { list: list.map((e, i) => ({ type: 'expression', id: 'e' + i, color: '#2d70b3', ...e })) } };
    if (!graph && fs.existsSync(`${folder}/${name}.state.json`)) continue; // photographed before
    try {
      await page.page.evaluate(s => Calc.setState(s), state);
      await sleep(graph ? 1800 : 5000);
      // a big graph takes its time: until two pictures are the same (one that moves by itself never is)
      if (!graph) for (let k = 0, last = ''; k < 8; k++) {
        const now = (await page.page.screenshot()).toString('base64');
        if (now === last) break;
        last = now;
        await sleep(2000);
      }
      if (await page.page.evaluate(() => globalThis.gone)) console.log(name, 'THE PAGE LOST ITS PICTURE');
      const said = await page.page.evaluate(() => Calc.expressionAnalysis && Object.values(Calc.expressionAnalysis).map(a => a.errorMessage || (a.isGraphable ? '' : 'not drawn')));
      const box = await page.page.evaluate(() => { const c = [...document.querySelectorAll('canvas')].map(c => c.getBoundingClientRect()).sort((a, b) => b.width * b.height - a.width * a.height)[0]; return { x: c.x, y: c.y, width: c.width, height: c.height }; });
      await page.page.screenshot({ path: `${folder}/${name}.png`, clip: box });
      fs.writeFileSync(`${folder}/${name}.state.json`, JSON.stringify({ size: [box.width, box.height], state }));
      const wrong = said?.filter(s => s && (graph || s !== 'not drawn'));
      if (wrong?.length) console.log(name, wrong);
    } catch (e) {
      if (graph) throw e;
      console.log(name, 'NO PICTURE:', e.message.split('\n')[0]); // too much for the page itself
    }
    // what one big graph breaks must not reach the next
    if (!graph) { await page.close(); page = await start(); }
  }
  await page.close();
} else {
  const all = Object.keys(cases).filter(n => fs.existsSync(`${folder}/${n}.state.json`) && (rest.length < 2 || rest.includes(n))).map(name => ({ name }));
  await compare(all, folder, rest[0], c => read(c.name).state, c => read(c.name).size);
}
