// What the 3D calculator's page says about lines in its list, what they are worth and whether it draws them:
//   node tools/space-says.mjs cases.json tests/space-says.json
// A case: { setup: [formulas that stand before each part], lines: [...] }; @name is \operatorname{name}, brackets need no \left.
import fs from 'node:fs';
import { open, sleep } from './pages.mjs';

const [from, to] = process.argv.slice(2);
const groups = JSON.parse(fs.readFileSync(from, 'utf8'));
const tex = l => l.replace(/@(\w+)/g, (_, w) => `\\operatorname{${w}}`).replace(/(?<!\\left|\\right)([()[\]]|\\[{}])/g, (_, c) => ('([\\{'.includes(c) ? '\\left' : '\\right') + c);
const { page, close } = await open('3d');
const all = [];
for (const { setup, lines } of groups) {
  const said = [];
  for (let k = 0; k < lines.length; k += 30) {
    const list = [...setup, ...lines.slice(k, k + 30)].map((l, i) => ({ type: 'expression', id: String(i), latex: tex(l) }));
    await page.evaluate(list => Calc.setState({ version: 11, graph: { viewport: { xmin: -5, xmax: 5, ymin: -5, ymax: 5, zmin: -5, zmax: 5 }, product: 'graphing-3d' }, expressions: { list } }), list);
    await sleep(2500);
    const got = await page.evaluate(() => Calc.expressionAnalysis);
    list.slice(setup.length).forEach((e, i) => {
      const a = got[e.id];
      said.push([e.latex, a?.errorMessage ?? null, !!a?.isGraphable, a?.evaluation?.value ?? null]);
    });
  }
  all.push({ setup: setup.map(tex), said });
}
fs.writeFileSync(to, JSON.stringify(all).replaceAll('],[', '],\n['));
await close();
