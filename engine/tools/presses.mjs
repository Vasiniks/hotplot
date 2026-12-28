// Where a press of the mouse puts the cursor in Desmos's field: writes tests/presses.json. Run: node presses.mjs   (or with formulas, to print them)
// For every formula: pressed along some lines (y, then from x to x and where the cursor went; beside the upper left corner of the formula, 2 pixels off its letters, as `maths::set` has it), drawn from one point
// to another, pressed twice and three times. The answers are trees as in keys.mjs.
import { start } from './desmos.mjs';
import { helpers } from './field.mjs';
import fs from 'fs';

const some = String.raw`
abc
y=2x+31
\frac{ab}{efghijk}
\frac{\left(ab\right)}{efghijk}
\frac{x^{2}+y_{3}}{efghijk}+1
\left(a+b\right)c
\sin\left(x\right)
x^{23}y
x_{23}y
x_{12}^{345}y
\sqrt{ab}c
\sqrt[3]{ab}c
\sum_{n=1}^{35}n^{2}
\int_{0}^{12}x^{2}dx
\prod_{n=1}^{3}\frac{n}{2}
\left\{x>0:1,2\right\}
\left[1,2...5\right]
\left|\frac{a}{b}\right|+3
\frac{1}{1+\frac{2}{3+\frac{x}{y}}}
\frac{\frac{ab}{cd}+\frac{ef}{gh}}{efghijk}
e^{x^{2}+\frac{1}{2}}c
\frac{}{}a
x^{}
\sqrt{}a
\sum_{}^{}a
\begin{bmatrix}1&2\\3&45\end{bmatrix}+1
\operatorname{mean}\left(L\right)30\%\operatorname{of}x
f\left(\frac{x}{2},\sqrt{y}\right)
\left(\left(a\right)\right)
a\cdot b\to c
m_{oney}+1
\overline{ab}c
\binom{n}{k}c
L\left[x>\frac{1}{2}\right]
\left(1,\frac{3}{4}\right)\operatorname{for}x=\left[1...3\right]
\frac{\int_{1}^{2}xdx}{2}
`.trim().split('\n');
const own = process.argv.slice(2), list = own.length ? own : some;
const d = await start({ width: 1280, height: 800, options: { keypad: true, expressions: true, settingsMenu: true, zoomButtons: true } });
await d.page.evaluate(helpers);
let seed = 99;
const dice = n => { seed = (seed * 1103515245 + 12345) % 2147483648; return Math.floor(seed / 65536) % n; };
const mouse = d.page.mouse, seen = [], now = () => d.page.evaluate(() => canon(field()));
for (const latex of list) {
  let first;
  while (!(first = await d.page.evaluate(l => begin(l), latex)));
  await d.page.waitForTimeout(150);
  const box = await d.page.evaluate(() => { const r = document.querySelector('[expr-id="2"] .dcg-mq-editable-field .dcg-mq-root-block').getBoundingClientRect(), s = getComputedStyle(document.querySelector('[expr-id="2"] .dcg-mq-editable-field .dcg-mq-root-block')); let right = 0; for (const e of document.querySelectorAll('[expr-id="2"] .dcg-mq-editable-field .dcg-mq-root-block > *')) right = Math.max(right, e.getBoundingClientRect().right); return [r.left + parseFloat(s.paddingLeft) - 2, r.top + parseFloat(s.paddingTop) - 2, right, r.bottom - parseFloat(s.paddingBottom) + 2]; });
  const [l, t, r, b] = box, points = [], drags = [], twice = [];
  const at = async (x, y, o) => { await mouse.click(x, y, o); return now(); };
  const place = () => [Math.round(l - 3 + dice(Math.round(r - l) + 9)), Math.round(t - 2 + dice(Math.round(b - t) + 4))];
  const rows = Math.max(3, Math.round((b - t) / 8));
  for (let i = 0; i <= rows; i++) {
    const y = Math.round(t - 3 + (b - t + 6) * i / rows), runs = [];
    for (let x = Math.round(l) - 3; x < r + 6; x += 2) {
      const now = await at(x, y);
      if (runs.at(-1)?.[2] === now) runs.at(-1)[1] = x - l; else runs.push([x - l, x - l, now]);
    }
    points.push([y - t, runs]);
  }
  for (let n = 0; n < 12; n++) {
    const p = place(), q = place();
    await mouse.move(...p); await mouse.down(); await mouse.move((p[0] + q[0]) / 2, (p[1] + q[1]) / 2); await mouse.move(...q); await mouse.up();
    drags.push([p[0] - l, p[1] - t, q[0] - l, q[1] - t, await now()]);
    await mouse.click(l + 1, t + 5);
  }
  for (let n = 0; n < 6; n++) { const p = place(); twice.push([p[0] - l, p[1] - t, await at(...p, { clickCount: 2 }), await at(...p, { clickCount: 3 })]); await mouse.click(l + 1, t + 5); }
  seen.push({ latex, high: b - t, points, drags, twice });
}
await d.close();
if (own.length) for (const s of seen) {
  console.log('## ' + s.latex, s.high);
  for (const [y, runs] of s.points) console.log(y.toFixed(1), runs.map(r => `${r[0]}..${r[1]} ${r[2]}`).join('   '));
  for (const p of s.drags) console.log('drag', p.map(v => v.toFixed?.(0) ?? v).join(' '));
  for (const p of s.twice) console.log('twice', p.map(v => v.toFixed?.(0) ?? v).join(' '));
} else fs.writeFileSync(process.env.OUT ?? new URL('../tests/presses.json', import.meta.url), '[\n' + seen.map(s => JSON.stringify(s)).join(',\n') + '\n]\n');
