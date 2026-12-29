// What Desmos does with pictures on its paper when the mouse chooses, moves and stretches them.
//   node pictures.mjs cases.json out.json [name]
// Cases are those of mouse.mjs; a picture in the list needs no address. With "options": {"expressions": true} the list is there, 800 pixels of paper beside it.
// "look" (and the end of every case) writes down the pictures' fields, the chosen item, the cursor and the handles.
import fs from 'node:fs';
import { LISTEN } from './paper-listen.mjs';
import { start, READ } from './desmos.mjs';

const [, , file, to, only] = process.argv;
const cases = JSON.parse(fs.readFileSync(file, 'utf8')).filter(c => !only || c.name.startsWith(only));
// 40 x 30 pixels, blue, the upper left quarter red
const PICTURE = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACgAAAAeCAYAAABe3VzdAAAAP0lEQVR4nO3OsQ0AIAgAQQZjMIeldg1dggRNrvj2c7EzT2e5qrUABAQEBAQEBPwb2D0EfC1AwOkAAacDBJzuAm/3xF5lThXcAAAAAElFTkSuQmCC';

function look([x, y]) {
  const under = document.elementFromPoint(x, y), v = Calc.graphpaperBounds.mathCoordinates, short = n => Math.round(n * 10) / 10;
  const strokes = calls.filter(c => c.startsWith('stroke |') && /w=3 round/.test(c) && !/rgba\(0, 0, 0|elsewhere/.test(c));
  // a handle: a disc and a dot on it, in blue; a point of the graph has another colour
  const discs = calls.filter(c => c.startsWith('fill | #2d70b3') && /\| arc/.test(c) && !/elsewhere/.test(c)).map(c => c.match(/arc([\d.e-]+),([\d.e-]+),([\d.e-]+),.*alpha=([\d.]+)/).slice(1).map(Number));
  const handles = discs.flatMap((d, k) => d[3] === 0.35 && discs[k + 1]?.[3] === 1 ? [[...d.slice(0, 3), discs[k + 1][2]].map(short)] : []);
  return {
    items: Object.fromEntries(Calc.getState().expressions.list.map(e => [e.id, Object.fromEntries(['latex', 'center', 'width', 'height'].filter(k => e[k] !== undefined).map(k => [k, e[k]]))])),
    chosen: Calc.controller.getSelectedItem?.()?.id ?? null,
    cursor: under && getComputedStyle(under).cursor,
    view: [v.left, v.right, v.bottom, v.top],
    // it may have been drawn more than once since; the last time counts
    frames: handles.length ? 1 : new Set(strokes).size,
    handles: handles.slice(handles.length && -handles.length / strokes.length),
  };
}

const groups = new Map();
for (const c of cases) { const k = JSON.stringify(c.options || {}); groups.set(k, [...groups.get(k) || [], c]); }
const out = [];
for (const [k, list] of groups) {
  const options = JSON.parse(k), left = options.expressions ? 400 : 0;
  const d = await start({ width: 800 + left, height: 500, options });
  try {
    await d.page.evaluate(READ);
    await d.page.evaluate(LISTEN);
    const frame = () => d.page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
    for (const c of list) {
      const list = c.list.map((e, i) => ({ type: 'expression', id: String(i + 1), ...typeof e === 'string' ? { latex: e } : e }));
      for (const e of list) if (e.type === 'image') e.image_url ??= PICTURE; else e.color ??= '#c74440';
      await d.page.mouse.move(1, 1);
      await d.page.evaluate(async s => { Calc.setState(s); await settled(); await settled(); }, { version: 11, randomSeed: 'seed', graph: { viewport: { xmin: -10, xmax: 10, ymin: -6.25, ymax: 6.25 }, ...c.graph }, expressions: { list } });
      await d.page.waitForTimeout(400);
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
        else if (how === 'move') await d.page.mouse.move(...at = [a[0] + left, a[1]]);
        else await d.page.mouse[how](...a);
        await frame();
      }
      await see();
      const count = s => c.steps.filter(x => x[0] === s).length;
      if (count('down') > count('up')) await d.page.mouse.up();
      out.push({ ...c, looks });
      console.log(`${c.name}: ${looks.length} looks ${d.log.splice(0).join('; ')}`);
    }
  } finally { await d.close(); }
}
fs.writeFileSync(to, JSON.stringify(out, null, 1));
