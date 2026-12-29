// What the real calculator does with the window's scripts: small graphs, steps as for window.mjs, and the state wherever a step says "report".
//   node window-cases.mjs            does tests/window.json again (cases and answers are in the same file)
//   node window-cases.mjs name ...   only these cases
// "menu" is the same for the open menu of an item: where it lies, what can be pressed in it (+ on, - off) and what the keys work.
// "ticker" is what the row of the ticker says: what is wrong with its two fields, whether it can be started, whether its metronome swings, for which names it offers sliders.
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
// the menu of an item
const inMenu = () => {
  const box = document.querySelector('.dcg-dropdown-popover__interior'), a = document.activeElement;
  if (!box) return { menu: null };
  const words = e => (e.innerText || '').trim().replace(/\s+/g, ' ');
  const what = 'dcg-toggle-view,dcg-segmented-control-btn,dcg-color-tile,dcg-orientation-option,dcg-opacity-option,dcg-style-icon-container,dcg-checkbox__box,dcg-action-slower,dcg-action-faster,dcg-options-menu__regression-btn-container button'.split(',').map(c => '.' + c).join() + ',[aria-label$="ed Image"]';
  const name = e => e.matches('.dcg-checkbox__box') ? words(e.closest('label') || e.parentElement) : e.getAttribute('aria-label') || words(e);
  const on = e => e.checked ?? (e.matches('.dcg-toggled, .dcg-selected') || e.getAttribute('aria-checked') === 'true' || e.getAttribute('aria-selected') === 'true');
  const r = box.getBoundingClientRect();
  const inside = box.contains(a);
  return { menu: [r.x, r.y, r.width, r.height].map(v => +v.toFixed(1)), holds: [...box.querySelectorAll(what)].map(e => name(e)), works: a.closest('.dcg-mq-editable-field, .dcg-math-field') && inside ? 'field' : a.matches('textarea') ? 'text' : inside ? name(a) : a.matches('.dcg-circular-icon-container') ? 'sign' : null };
};
// the row of the ticker
const ofTicker = () => {
  const row = document.querySelector('.dcg-ticker');
  if (!row) return { ticker: null };
  const [run, step] = [...row.querySelectorAll('.dcg-math-field')];
  // (what is wrong is read out after the formula)
  const said = e => e.classList.contains('dcg-invalid') ? e.querySelector('.dcg-mq-mathspeak').textContent : null;
  return { ticker: said(run), step: said(step) !== null, off: row.querySelector('.dcg-circular-icon-container').matches('.dcg-disabled'), swings: !!row.querySelector('.dcg-metronome-playing'),
    names: [...row.querySelectorAll('.dcg-btn-slider')].map(b => b.querySelector('.dcg-mq-root-block')?.textContent.replace('\u200b', '') ?? b.textContent) };
};
try {
  for (const c of all.filter(c => !only.length || only.includes(c.name))) {
    // (a menu left open keeps the keys)
    if (await d.page.evaluate(() => !!document.querySelector('.dcg-dropdown-popover__interior'))) await d.page.keyboard.press('Escape');
    await d.page.evaluate(async ({ list, ticker }) => {
      document.activeElement?.blur(); Calc.setBlank();
      const b = Calc.getState();
      if (list.length) b.expressions.list = list;
      if (ticker) b.expressions.ticker = ticker;
      if (list.length || ticker) Calc.setState(b);
      await settled();
    }, c);
    await d.page.mouse.move(700, 790);
    await d.page.waitForTimeout(150);
    c.seen = [];
    try {
      for (const s of c.steps) if (s === 'report') c.seen.push(await report()); else if (s === 'menu') { await d.page.waitForTimeout(250); c.seen.push(await d.page.evaluate(inMenu)); } else if (s === 'ticker') { await d.page.waitForTimeout(250); c.seen.push(await d.page.evaluate(ofTicker)); } else await steps(d, [s], '.');
    } catch (e) { console.log(c.name, String(e).slice(0, 200)); }
    // back to one kind of window
    if (await d.page.evaluate(() => !!named('Done'))) await steps(d, [{ press: 'Done' }], '.');
  }
} finally { await d.close(); }
fs.writeFileSync(file, '[\n' + all.map(c => JSON.stringify(c)).join(',\n') + '\n]\n');
console.log(all.length, 'cases');
