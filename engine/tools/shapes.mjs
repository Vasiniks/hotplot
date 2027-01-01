// What Desmos Geometry says of every function of its own, on every kind of object: engine/tests/shapes.json.   node tools/shapes.mjs [out.json]
import fs from 'node:fs';
import { READ } from './desmos.mjs';
import { open } from './pages.mjs';

const f = (name, ...args) => `\\operatorname{${name}}\\left(${args.join(',')}\\right)`, at = (x, y) => `\\left(${x},${y}\\right)`, list = (...l) => `\\left[${l.join(',')}\\right]`;
const setup = ['P=' + at(1, 2), 'Q=' + at(4, 6), 'R=' + at(-2, 3), 'T=' + at(5, -1), 'n=0.3', 'L=' + list('P', 'Q', 'R'), 'N=' + list('0', '0.5', '1'),
  's_{1}=' + f('segment', 'P', 'Q'), 's_{2}=' + f('segment', 'R', 'T'), 'l_{1}=' + f('line', 'P', 'Q'), 'l_{2}=' + f('line', 'R', 'T'), 'r_{1}=' + f('ray', 'P', 'Q'), 'r_{2}=' + f('ray', 'T', 'R'),
  'v_{1}=' + f('vector', 'P', 'Q'), 'v_{2}=' + f('vector', 'R', 'T'), 'c_{1}=' + f('circle', 'P', 'Q'), 'c_{2}=' + f('circle', 'T', '4'), 'a_{1}=' + f('arc', 'P', 'Q', 'R'), 'a_{2}=' + f('arc', 'R', 'P', 'T'),
  'g_{1}=' + f('polygon', 'P', 'Q', 'R'), 'g_{2}=' + f('polygon', at(0, 0), at(3, 0), at(3, 5), at(0, 5)), 'n_{1}=' + f('angle', 'P', 'Q', 'R'), 'n_{2}=' + f('angle', 'R', 'P', 'T'), 'd_{1}=' + f('directedangle', 'P', 'Q', 'R'), 'd_{2}=' + f('directedangle', 'R', 'P', 'T'),
  'S_{1}=' + list('s_{1}', 's_{2}'), 'C_{1}=' + list('c_{1}', 'c_{2}'), 'z_{1}=' + f('circle', 'P', '0'), 'z_{2}=' + f('segment', 'P', 'P')];
const POINTS = ['P', 'Q', 'R', 'T'], LINES = ['s_{1}', 's_{2}', 'l_{1}', 'l_{2}', 'r_{1}', 'r_{2}', 'v_{1}', 'v_{2}'], ROUND = ['c_{1}', 'c_{2}', 'a_{1}', 'a_{2}'], AREAS = ['g_{1}', 'g_{2}'], ANGLES = ['n_{1}', 'n_{2}', 'd_{1}', 'd_{2}'];
const OBJECTS = [...LINES, ...ROUND, ...AREAS, ...ANGLES], ALL = ['P', 'n', 'L', 'N', ...OBJECTS, 'S_{1}', 'C_{1}'];
const one = ['s_{1}', 'l_{1}', 'r_{1}', 'v_{1}', 'c_{1}', 'a_{1}', 'g_{1}', 'n_{1}', 'd_{1}'];
const groups = {
  parts: ['start', 'end', 'center', 'radius', 'length', 'perimeter', 'area', 'vertices', 'segments', 'angles', 'directedangles', 'coterminal', 'midpoint', 'supplement', 'abs', 'anglebisector', 'count', 'total', 'sin'].flatMap(w => ALL.map(o => w === 'abs' ? `\\left|${o}\\right|` : f(w, o)))
    .concat(ALL.flatMap(o => [`${o}.x`, `${o}.\\operatorname{length}`, `${o}.\\operatorname{start}`, `${o}.\\operatorname{center}`, `${o}.\\operatorname{radius}`, `${o}.\\operatorname{vertices}`])),
  made: [[], ['P'], ['P', 'Q'], ['P', '2'], ['2', 'P'], ['P', 'P'], ['P', 'Q', 'R'], ['P', 'Q', 'T'], ['L'], ['L', 'P'], ['P', 'N'], ['s_{1}'], ['P', 's_{1}'], ['s_{1}', 's_{2}'], ['P', 'v_{1}'], ['v_{1}', 'P'], ['c_{1}'], ['P', '-2'], ['P', 'Q', 'R', 'T']]
    .flatMap(a => ['segment', 'line', 'ray', 'vector', 'circle', 'arc', 'angle', 'directedangle', 'polygon', 'midpoint', 'distance', 'triangle', 'anglebisector', 'strictintersection'].map(w => f(w, ...a))),
  gliders: OBJECTS.flatMap(o => [-1, 0, 0.25, 0.5, 1, 1.7, 3.2].map(t => f('glider', o, t))).concat([f('glider', 's_{1}', 'N'), f('glider', 'S_{1}', '0.5'), f('glider', 'P', '1'), f('glider', 's_{1}')]),
  crossings: [...LINES, ...ROUND, ...AREAS].flatMap((a, i, l) => l.flatMap(b => [f('intersection', a, b), f('intersection', a, b, '1'), f('intersection', a, b, '2')])).concat(ANGLES.map(a => f('intersection', a, 's_{1}')), ['S_{1}', 'P', 'n', 'L'].map(a => f('intersection', a, 'l_{1}'))),
  across: ['parallel', 'perpendicular'].flatMap(w => ALL.flatMap(o => [f(w, o, 'R'), f(w, 'R', o)])),
  away: [...POINTS.slice(0, 2), ...one].flatMap(a => [...POINTS.slice(0, 2), ...one].map(b => f('distance', a, b))),
  moves: ['P', 'n', 'L', ...one, 'S_{1}'].flatMap(o => [f('translate', o, 'P', 'Q'), f('translate', o, 'v_{1}'), f('rotate', o, 'R', '90'), f('rotate', o, 'R', 'n_{1}'), f('rotate', o, 'R', 'd_{1}'), f('rotate', o, 'P', 'Q', 'R'), f('dilate', o, 'R', '2'), f('dilate', o, 'R', '-0.5'), f('dilate', o, 'R', '0'), f('reflect', o, 'l_{2}'), f('reflect', o, 's_{2}'), f('reflect', o, 'r_{2}'), f('reflect', o, 'v_{2}'), f('reflect', o, 'T'), f('reflect', o, 'c_{1}'), f('translate', o, 'P'), f('rotate', o, '90'), f('dilate', o, '2')]),
  sums: ALL.flatMap(a => [`${a}+${a}`, `${a}+1`, `2${a}`, `${a}+P`, `${a}-${a}`, `-${a}`, `\\frac{${a}}{2}`, `${a}^{2}`]).concat(ANGLES.flatMap(a => ANGLES.flatMap(b => [`${a}+${b}`, `${a}-${b}`, `\\left\\{${a}<${b}:1,0\\right\\}`, `\\left\\{${a}=${b}:1,0\\right\\}`]))),
  lists: ALL.flatMap(a => [`\\left[${a},${a}\\right]`, `\\left[${a}\\right]\\left[1\\right]`, `\\left\\{n>0:${a},${a}\\right\\}`, `\\left\\{n>1:${a}\\right\\}`]).concat([list('s_{1}', 'l_{1}'), list('s_{1}', 'v_{1}'), list('n_{1}', 'd_{1}'), list('n_{1}', '1'), `\\left\\{n>0:s_{1},l_{1}\\right\\}`, f('join', 'S_{1}', 's_{1}'), f('segment', 'L', 'T'), f('segment', 'L', list('Q', 'R', 'T')), f('circle', 'L', '1'), f('circle', 'P', 'N'), f('segment', 'L', 'T') + '.\\operatorname{length}']),
  empty: ['z_{1}', 'z_{2}'].flatMap(o => [...['start', 'end', 'center', 'radius', 'length'].map(w => f(w, o)), f('glider', o, '0.5'), f('intersection', o, 'l_{1}'), f('parallel', o, 'R'), f('perpendicular', o, 'R')]).concat([f('angle', 'P', 'P', 'Q'), f('arc', 'P', 'Q', at(7, 10)), f('arc', 'P', 'P', 'Q'), f('intersection', 'l_{1}', f('line', at(0, 0), at(3, 4))), f('intersection', 'l_{1}', 'l_{1}'), f('intersection', 'c_{1}', 'c_{1}'), f('angle', 'P', 'Q', 'P'), f('directedangle', 'P', 'Q', 'P')]),
  // the order of two crossings: arcs one way round and the other, circles, points that both are made of, by name and by value
  order: (() => {
    const A = at(-3, 0), B = at(0, 3), C = at(3, 0), D = at(0, -3), low = at(-6, 1), high = at(6, 2), up = at(1, -7), down = at(2, 7);
    const lines = [f('line', low, high), f('line', high, low), f('line', up, down), f('segment', A, high), f('line', A, C), f('line', C, A)];
    const rounds = [f('arc', A, B, C), f('arc', C, B, A), f('arc', A, D, C), f('arc', C, D, A), f('arc', B, C, D), f('circle', at(0, 0), '3'), f('circle', at(0, 0), A), f('circle', at(1, 4), '3'), f('arc', at(-2, 4), at(1, 7), at(4, 4)), f('arc', at(4, 4), at(1, 7), at(-2, 4)), f('circle', at(1, 4), at(4, 4))];
    return [...lines.flatMap(l => rounds.flatMap(r => [f('intersection', l, r), f('intersection', r, l)])), ...rounds.flatMap(a => rounds.map(b => f('intersection', a, b)))]
      .concat([f('intersection', f('circle', 'P', 'Q'), f('line', 'P', at(4, 6))), f('intersection', f('circle', at(1, 2), at(4, 6)), f('line', 'P', 'Q')), f('intersection', f('circle', 'P', 'Q'), f('line', 'Q', 'R')), f('intersection', f('line', 'Q', 'R'), f('circle', 'P', 'Q')), f('intersection', f('circle', 'P', 'Q'), f('circle', 'R', 'Q')),
        f('intersection', f('circle', 'P', 'Q'), f('parallel', f('line', 'R', 'T'), 'Q')), f('intersection', f('circle', 'P', 'Q'), f('perpendicular', f('line', 'R', 'T'), 'Q')), f('intersection', f('line', 'Q', 'R'), f('line', 'Q', 'T')), f('intersection', f('circle', 'P', 'Q'), f('reflect', f('line', 'Q', 'R'), f('line', 'R', 'T')))]);
  })(),
  turned: [f('polygon', at(0, 5), at(3, 5), at(3, 0), at(0, 0)), f('polygon', at(0, 0), at(4, 0), at(1, 1), at(0, 4)), f('polygon', at(0, 0), at(4, 4), at(4, 0), at(0, 4)), f('polygon', 'P', 'Q')].flatMap(g => [f('angles', g), f('directedangles', g), f('area', g), f('perimeter', g)])
    .concat([f('supplement', f('directedangle', at(1, 0), at(0, 0), at(0, -1))), f('coterminal', f('coterminal', 'd_{1}')), f('coterminal', f('angle', at(1, 0), at(0, 0), at(2, 0))), f('anglebisector', f('directedangle', at(1, 0), at(0, 0), at(-1, 0))), f('anglebisector', f('coterminal', 'n_{1}')), f('angle', at(1, 0), at(0, 0), at(-1, 0)), f('angle', at(-1, 0), at(0, 0), at(1, 0)), f('glider', f('arc', at(-3, 0), at(0, 3), at(3, 0)), '0.25'),
      f('length', f('arc', 'P', 'Q', at(7, 10))), f('center', f('arc', 'P', 'Q', at(7, 10))), f('glider', f('arc', 'P', 'Q', at(7, 10)), '0.25'), f('intersection', f('arc', 'P', 'Q', at(7, 10)), 'l_{2}'), f('radius', f('arc', 'P', 'P', 'Q')), f('glider', f('circle', 'P', '-2'), '0.25'), f('glider', f('polygon', 'P', 'Q'), '1.5'), f('intersection', f('circle', 'P', '-5'), f('line', at(0, 0), at(1, 0)))]),
  // crossings that count only where both really are, functions behind a dot, vectors from numbers, how many values
  strict: [...LINES, ...ROUND, 'z_{1}'].flatMap((a, i, l) => l.map(b => f('strictintersection', a, b))).concat(['g_{1}', 'n_{1}', 'P', 'S_{1}'].map(a => f('strictintersection', a, 'l_{2}'))),
  dots: ['s_{1}', 'l_{1}', 'v_{1}', 'c_{1}', 'a_{1}', 'g_{1}', 'n_{1}', 'd_{1}', 'P'].flatMap(o => ['end', 'midpoint', 'area', 'perimeter', 'segments', 'angles', 'directedangles', 'coterminal', 'supplement', 'anglebisector', 'count'].map(w => `${o}.\\operatorname{${w}}`)
    .concat([`${o}.\\operatorname{glider}\\left(0.5\\right)`, `${o}.\\operatorname{intersection}\\left(l_{2}\\right)`, `${o}.\\operatorname{translate}\\left(P,Q\\right)`, `${o}.\\operatorname{length}\\left(\\right)`, `${o}.y`])),
  vectors: [f('vector', '1', '2'), f('vector', '1', '2', '3'), f('vector', 'N', '1'), f('vector', '1'), f('vector', '\\left(1,2,3\\right)'), 'v_{1}+v_{2}', 'v_{1}-v_{2}', 'v_{1}v_{2}', 'v_{1}\\cdot v_{2}', 'v_{1}\\times v_{2}', 'P+v_{1}', 'P-v_{1}', 'v_{1}-P', 'P+s_{1}', 'P-s_{1}', 's_{1}-P', 'c_{1}-P', 'P-c_{1}',
    's_{1}+v_{1}', 'v_{1}+s_{1}', 'c_{1}+v_{1}', 'v_{1}P', 's_{1}\\cdot P', 's_{1}+L', 'S_{1}+L', 'c_{1}N', 'n_{1}P', '\\frac{1}{s_{1}}', '\\frac{s_{1}}{s_{2}}', 'n+s_{1}', 'n+n_{1}', 'n_{1}n_{2}', '\\frac{n_{1}}{n_{2}}', '\\left(n_{1},1\\right)', '\\left(s_{1},1\\right)', '\\left[1...n_{1}\\right].\\operatorname{count}',
    '\\left|S_{1}\\right|', '\\left|v_{1}-v_{1}\\right|', '\\operatorname{round}\\left(n_{1}\\right)', '\\operatorname{round}\\left(d_{1},1\\right)', '\\operatorname{max}\\left(n_{1},n_{2}\\right)', '\\operatorname{mean}\\left(\\left[n_{1},n_{2}\\right]\\right)', '\\operatorname{total}\\left(\\left[d_{1},d_{2}\\right]\\right)',
    '\\operatorname{sort}\\left(\\left[n_{2},n_{1}\\right]\\right)', '\\operatorname{unique}\\left(\\left[s_{1},s_{1}\\right]\\right)', 'S_{1}\\left[2\\right]', 'S_{1}\\left[3\\right]', 'S_{1}\\left[2...\\right]', 'C_{1}\\left[C_{1}.\\operatorname{radius}>4\\right]', '\\left\\{s_{1}=s_{1}:1,0\\right\\}',
    '\\operatorname{length}\\left(\\left[\\right]\\right)', '\\operatorname{center}\\left(\\left[\\right]\\right)', '\\operatorname{area}\\left(\\left[\\right]\\right)', '\\operatorname{segment}\\left(\\left[\\right],P\\right)', '\\operatorname{vertices}\\left(\\left[g_{1},g_{2}\\right]\\right)', '\\operatorname{area}\\left(\\left[g_{1},g_{2}\\right]\\right)', '\\operatorname{angles}\\left(\\left[g_{1}\\right]\\right)',
    '\\operatorname{sin}\\left(30\\right)', '\\operatorname{arctan}\\left(1\\right)', '30\\degree', f('rotate', 'P', 'R', '30\\degree'), f('rotate', 'P', 'R', '\\frac{n_{1}}{2}'), f('rotate', 'P', 'N', 'R'), f('rotate', 'P', 'R', 'N'), f('dilate', 'P', 'R', 'n_{1}'), f('circle', 'P', 'n_{1}'), f('glider', 's_{1}', 'n_{1}'), '\\operatorname{join}\\left(L,P\\right)', f('distance', 'L', 'P'),
    f('point', '1', '2'), f('polygon', 'S_{1}'), f('polygon', 'L', 'L'), f('segment', '\\left(1,2,3\\right)', 'P'), 's_{1}\\operatorname{for}k=N', f('length', '\\left[a_{1},a_{2}\\right]'), f('length', '\\left[v_{1},v_{2}\\right]'), '\\left[v_{1},v_{2}\\right].\\operatorname{start}'],
  toomany: ['center', 'radius', 'start', 'end', 'length', 'area', 'perimeter', 'vertices', 'segments', 'angles', 'directedangles', 'coterminal', 'supplement'].flatMap(w => { const o = { center: 'c_{1}', radius: 'c_{1}', start: 'v_{1}', end: 'v_{1}', length: 's_{1}', coterminal: 'n_{1}', supplement: 'd_{1}' }[w] ?? 'g_{1}'; return [f(w), f(w, o, o), f(w, o, '1')]; })
    .concat([f('glider', 's_{1}', '1', '1'), f('parallel', 'l_{1}', 'P', 'Q'), f('perpendicular', 'l_{1}', 'P', 'Q'), f('translate', 's_{1}', 'P', 'Q', 'R'), f('translate', 's_{1}'), f('translate'), f('rotate', 's_{1}'), f('rotate'), f('rotate', 's_{1}', 'P', '90', '1'), f('dilate', 's_{1}'), f('dilate', 's_{1}', 'P', '2', '2'),
      f('reflect', 's_{1}'), f('reflect'), f('reflect', 's_{1}', 'l_{1}', 'l_{1}'), f('reflect', 's_{1}', 'P', 'Q'), f('reflect', 's_{1}', '2'), f('reflect', 's_{1}', 'g_{1}'), f('reflect', 's_{1}', 'a_{1}'), f('reflect', 's_{1}', 'n_{1}'), f('translate', 's_{1}', '2'), f('translate', 's_{1}', 's_{2}'), f('translate', 's_{1}', 'c_{1}'), f('rotate', 's_{1}', 'P', 'Q'), f('dilate', 's_{1}', 'P', 'Q'), f('intersection'), f('intersection', 's_{1}')]),
};
const p = await open('geometry'), out = [];
await p.page.evaluate(READ);
for (const [name, formulas] of Object.entries(groups)) for (let k = 0; k < formulas.length; k += 120) {
  const some = [...new Set(formulas.slice(k, k + 120))];
  const got = await p.page.evaluate(async ([formulas, setup]) => {
    // (each formula an unnamed item: a name would refuse what can't be stored)
    Calc.setExpressions([...setup.map((latex, i) => ({ id: 's' + i, latex })), ...formulas.map((latex, i) => ({ id: 'p' + i, latex }))]);
    await settled(); await new Promise(r => setTimeout(r, 500));
    const all = Calc.expressionAnalysis, bad = setup.map((l, i) => [l, valueOf_('s' + i, all)]).filter(([, v]) => v.error), out = formulas.map((_, i) => valueOf_('p' + i, all));
    Calc.removeExpressions(formulas.map((_, i) => ({ id: 'p' + i })));
    return { bad, out };
  }, [some, setup]);
  if (got.bad.length) console.log('the setup is refused:', JSON.stringify(got.bad));
  out.push({ group: name, probes: some.map((latex, i) => ({ latex, ...got.out[i] })) });
  console.log(name, some.length, 'errors', got.out.filter(o => o.error).length, 'none', got.out.filter(o => o.none).length);
}
await p.close();
const file = process.argv[2] ?? new URL('../tests/shapes.json', import.meta.url);
fs.writeFileSync(file, '{"setup": ' + JSON.stringify(setup) + ',\n"groups": [\n' + out.map(g => `{"group": ${JSON.stringify(g.group)}, "probes": [\n${g.probes.map(x => JSON.stringify(x)).join(',\n')}]}`).join(',\n') + ']}\n');
