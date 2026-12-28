// What the real calculator does with the window's scripts: small graphs, steps as for window.mjs, and the state wherever a step says "report".
//   node window-cases.mjs            does tests/window.json again (cases and answers are in the same file)
//   node window-cases.mjs name ...   only these cases
// The engine's test `the_window_as_in_desmos` (desk.rs) does the same steps and compares.
import fs from 'fs';
import { fileURLToPath } from 'url';
import { open, steps } from './window.mjs';

const file = fileURLToPath(new URL('../tests/window.json', import.meta.url));
const all = JSON.parse(fs.readFileSync(file, 'utf8')), only = process.argv.slice(2);
const d = await open({ width: 1200, height: 800, scale: 1 });
// what is animated is over by then
const report = async () => { await d.page.waitForTimeout(350); return d.page.evaluate(look); };
const look = async () => {
  await settled();
  const s = Calc.getState(), a = document.activeElement, row = a.closest?.('.dcg-expressionitem');
  const typing = a.matches('input:not([type=checkbox]), textarea');
  delete s.graph.__v12ViewportLatexStash;
  const { list, ...rest } = s.expressions;
  return { list, ...rest, graph: s.graph, selected: Calc.selectedExpressionId ?? null, typing: typing ? row?.getAttribute('expr-id') ?? '' : null,
    undo: !document.querySelector('.dcg-action-undo')?.matches('.dcg-disabled'), redo: !document.querySelector('.dcg-action-redo')?.matches('.dcg-disabled') };
};
try {
  for (const c of all.filter(c => !only.length || only.includes(c.name))) {
    await d.page.evaluate(async list => {
      document.activeElement?.blur(); Calc.setBlank();
      const b = Calc.getState();
      if (list.length) { b.expressions.list = list; Calc.setState(b); }
      await settled();
    }, c.list);
    await d.page.mouse.move(700, 790);
    await d.page.waitForTimeout(150);
    c.seen = [];
    try {
      for (const s of c.steps) if (s === 'report') c.seen.push(await report()); else await steps(d, [s], '.');
    } catch (e) { console.log(c.name, String(e).slice(0, 200)); }
    // back to one kind of window
    if (await d.page.evaluate(() => !!named('Done'))) await steps(d, [{ press: 'Done' }], '.');
  }
} finally { await d.close(); }
fs.writeFileSync(file, '[\n' + all.map(c => JSON.stringify(c)).join(',\n') + '\n]\n');
console.log(all.length, 'cases');
