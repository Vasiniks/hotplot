// Small graphs, loaded into the real Desmos one after the other: what it says of each of their items. The engine is asked the same by
//   TOGETHER=said.json cargo test --release tables_and_regressions
// Run:  node cases.mjs cases.json said.json [--pictures folder]
// A case: {"name", "items": [latex or a whole item of a state]}. In said.json: {"name", "settings", "list", "said": [{type, value} | {error} | {none}]}
import fs from 'fs';
import path from 'path';
import { start, READ } from './desmos.mjs';

const args = process.argv.slice(2);
const at = args.indexOf('--pictures'), pictures = at < 0 ? null : args.splice(at, 2)[1];
const [from, to] = args, cases = JSON.parse(fs.readFileSync(from, 'utf8')), out = [];
if (pictures) fs.mkdirSync(pictures, { recursive: true });
const d = await start({ width: 1000, height: 600 });
await d.page.evaluate(READ);
let k = 0;
for (const one of cases) {
  const list = one.items.map(e => typeof e === 'string' ? { type: 'expression', latex: e, color: '#c74440' } : e);
  const settings = { viewport: { xmin: -10, xmax: 10, ymin: -6, ymax: 6 }, ...one.settings };
  const state = { version: 11, randomSeed: "0123456789abcdef0123456789abcdef", ...one.state, graph: settings, expressions: { list: list.map((e, i) => ({ ...e, id: String(i) })) } };
  let said;
  try {
    said = await d.page.evaluate(async state => {
      Calc.setState(state);
      await Promise.race([settled(), new Promise(r => setTimeout(r, 6000))]);
      const all = Calc.expressionAnalysis;
      return state.expressions.list.map(e => {
        const v = e.type === 'expression' ? valueOf_(e.id, all) : {};
        const a = all[e.id];
        if (a) v.graphs = !!a.isGraphable;
        return v;
      });
    }, state);
    if (pictures) await d.page.screenshot({ path: path.join(pictures, `${k}.png`) });
  } catch (e) { said = String(e); }
  out.push({ name: `${one.area}: ${one.name}`, settings, seed: state.randomSeed, ...(one.state ? { state: one.state } : {}), list, said });
  k++;
}
fs.writeFileSync(to, JSON.stringify(out));
await d.close();
console.log(`${out.length} graphs, ${out.reduce((n, o) => n + o.list.length, 0)} items${d.log.length ? `; the page said: ${[...new Set(d.log)].slice(0, 5).join(' | ')}` : ''}`);
