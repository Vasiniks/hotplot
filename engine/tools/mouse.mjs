// What Desmos does with the mouse on its paper, step by step.
//   node mouse.mjs cases.json out.json [name]
// A case: { name, size: [w, h], options, graph, list, steps: [["move", x, y], ["down"], ["up"], ["wheel", dx, dy], ["key", "down", "Shift"], ["wait", ms], ["look"]] }
// "look" (and the end of every case) writes down the boxes with coordinates, the dots, the cursor, the chosen item and what is seen of the plane.
import fs from 'node:fs';
import { LISTEN } from './paper-listen.mjs';
import { start, READ } from './desmos.mjs';

const [, , file, to, only] = process.argv;
const cases = JSON.parse(fs.readFileSync(file, 'utf8')).filter(c => !only || c.name === only);

function look([x, y]) {
  const box = e => { const r = e.getBoundingClientRect(); return [r.left, r.top, r.width, r.height].map(v => +v.toFixed(2)); };
  const seen = e => { const r = e.getBoundingClientRect(); return r.width && getComputedStyle(e).visibility !== 'hidden' && getComputedStyle(e).display !== 'none'; };
  const text = e => (e.querySelector('.dcg-mq-root-block') || e).textContent.replace(/[​\s]+/g, ' ').trim();
  const v = Calc.graphpaperBounds.mathCoordinates, under = document.elementFromPoint(x, y);
  return {
    dots: [...document.querySelectorAll('.dcg-pt')].filter(seen).map(e => ({ box: box(e), color: getComputedStyle(e).borderTopColor, more: e.className.replace('dcg-pt', '').trim() })),
    boxes: [...document.querySelectorAll('.dcg-label')].filter(seen).map(e => ({ box: box(e), text: text(e), more: e.className.replace('dcg-label', '').trim() })),
    cursor: under && getComputedStyle(under).cursor,
    chosen: Calc.controller.getSelectedItem?.()?.id ?? null,
    view: [v.left, v.right, v.bottom, v.top],
    marks: calls.filter(c => c.startsWith('fill') && c.includes('arc') || c.startsWith('stroke') && c.includes('arc')).map(c => c.replace(/\s+/g, ' ')),
    lines: calls.filter(c => c.startsWith('stroke |') && c.includes('#')).map(c => c.replace(/\s+/g, ' ').slice(0, 60)),
    values: Object.fromEntries((Calc.getExpressions() || []).filter(e => /^[a-zA-Z](_\{?\w+\}?)?=/.test(e.latex || '')).map(e => [e.id, e.latex])),
  };
}

const groups = new Map();
for (const c of cases) { const k = JSON.stringify(c.options || {}); groups.set(k, [...groups.get(k) || [], c]); }
const out = [];
for (const [k, list] of groups) {
  const d = await start({ width: 800, height: 500, options: JSON.parse(k) });
  try {
    await d.page.evaluate(READ);
    await d.page.evaluate(LISTEN);
    for (const c of list) {
      const [width, height] = c.size || [800, 500], half = 10 * height / width;
      const list = c.list.map((e, i) => ({ type: 'expression', id: String(i + 1), color: '#c74440', ...typeof e === 'string' ? { latex: e } : e }));
      await d.page.mouse.move(1, 1);
      await d.page.setViewportSize({ width, height });
      await d.page.evaluate(async s => { Calc.updateSettings({ randomSeed: 'seed' }); Calc.setState(s); await settled(); await settled(); }, { version: 11, randomSeed: 'seed', graph: { viewport: { xmin: -10, xmax: 10, ymin: -half, ymax: half }, ...c.graph }, expressions: { list } });
      await d.page.waitForTimeout(300);
      let at = [1, 1];
      const looks = [];
      const see = async () => {
        await d.page.evaluate(() => { calls.length = 0; Calc.controller.requestRedrawGraph(); });
        await d.page.waitForTimeout(120);
        looks.push(await d.page.evaluate(look, at));
        if (process.env.SHOTS) await d.page.screenshot({ path: `${process.env.SHOTS}/${c.name}.${looks.length}.png` });
      };
      for (const [how, ...a] of c.steps) {
        if (how === 'wait') await d.page.waitForTimeout(a[0]);
        else if (how === 'look') await see();
        else if (how === 'key') await d.page.keyboard[a[0]](a[1]);
        else if (how === 'eval') await d.page.evaluate(a[0]);
        else await d.page.mouse[how](...a);
        if (how === 'move') at = a;
        await d.page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
      }
      await see();
      if (c.steps.some(s => s[0] === 'down') && c.steps.filter(s => s[0] === 'down').length > c.steps.filter(s => s[0] === 'up').length) await d.page.mouse.up();
      out.push({ ...c, looks });
      console.log(`${c.name}: ${looks.length} looks ${d.log.splice(0).join('; ')}`);
    }
  } finally { await d.close(); }
}
fs.writeFileSync(to, JSON.stringify(out, null, 1));
