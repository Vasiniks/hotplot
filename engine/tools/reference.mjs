// What the real Desmos says: the value of every formula of a graph in its state, the ticker standing still.
//   node reference.mjs graph.json out.json [--size 1000x600] [--set '{"S_{core}": "5"}']
// --set writes variables first; the graph with them is saved as out.graph.json, to give the engine the same.
import fs from 'fs';
import { start, READ } from './desmos.mjs';
import { askAll, countOf } from './ask.mjs';

const args = process.argv.slice(2);
const option = (name, or) => { const i = args.indexOf(name); return i < 0 ? or : args.splice(i, 2)[1]; };
const [width, height] = option('--size', '1000x600').split('x').map(Number);
const set = JSON.parse(option('--set', '{}'));
const [file, out] = args;
const state = JSON.parse(fs.readFileSync(file, 'utf8'));
for (const [name, value] of Object.entries(set)) {
  const e = state.expressions.list.find(e => (e.latex || '').startsWith(name + '='));
  if (!e) throw new Error(`the graph has no ${name}`);
  e.latex = `${name}=${value}`;
}
fs.writeFileSync(out.replace(/\.json$/, '') + '.graph.json', JSON.stringify(state));

const d = await start({ width, height });
try {
  await d.page.route(/^https?:(?!.*calculator\.js)/, r => r.abort());        // the pictures themselves aren't needed
  await d.page.evaluate(READ);
  const values = await askAll(d, state);
  fs.writeFileSync(out, JSON.stringify(values));
  console.log(countOf(values));
  if (d.log.length) console.log(d.log.slice(0, 5).join('\n'));
} finally { await d.close(); }
