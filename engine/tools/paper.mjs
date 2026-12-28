// The graph paper of Desmos beside the engine's, for many small graphs at once.
//   node paper.mjs ask cases.json folder [name ...]       a screenshot of each in Desmos (folder/name.png) and what it told the canvas to draw (folder/name.txt)
//   node paper.mjs compare cases.json folder [name ...]   the engine's picture (name.engine.png), both and their difference in one (name.both.png), and numbers
// A case: { name, size: [w, h], scale: 1.25, options: {}, graph: {...}, list: [...], mouse: [["move", x, y], ["down"], ["up"], ["wait", ms]] }
// size, scale, options, graph, mouse may be left out; an item of the list may be just its LaTeX.
import fs from 'fs';
import path from 'path';
import { execFileSync } from 'child_process';
import { fileURLToPath } from 'url';
import { LISTEN } from './paper-listen.mjs';
import { start, READ } from './desmos.mjs';

const [what, file, folder, ...names] = process.argv.slice(2);
const exe = process.env.ENGINE || path.join(path.dirname(fileURLToPath(import.meta.url)), '../target/release/hotplot-engine' + (process.platform === 'win32' ? '.exe' : ''));
const cases = JSON.parse(fs.readFileSync(file, 'utf8')).filter(c => !names.length || names.some(n => n.endsWith('*') ? c.name.startsWith(n.slice(0, -1)) : c.name === n));
fs.mkdirSync(folder, { recursive: true });
const sizeOf = c => c.size || [800, 500];
export const stateOf = c => ({
  version: 11, randomSeed: 'seed', graph: { viewport: { xmin: -10, ymin: -6.25, xmax: 10, ymax: 6.25 }, ...c.graph },
  expressions: { list: (c.list || []).map((e, i) => ({ type: 'expression', id: String(i + 1), color: '#c74440', ...(typeof e === 'string' ? { latex: e } : e) })) },
});

function laid() {
  const out = [], root = document.querySelector('.dcg-grapher') || document.querySelector('.dcg-container');
  for (const e of root.querySelectorAll('*')) {
    const r = e.getBoundingClientRect(), s = getComputedStyle(e);
    if (!r.width || r.width > 700 || s.visibility === 'hidden' || e.closest('.dcg-graphpaper-branding, .dcg-overgraph-pillbox-elements, svg') && e.tagName !== 'svg') continue;
    const own = [...e.childNodes].filter(n => n.nodeType === 3).map(n => n.data).join('');
    out.push([e.tagName.toLowerCase() + '.' + (e.getAttribute('class') || ''), [r.left, r.top, r.width, r.height].map(v => +v.toFixed(3)).join(' '), own && JSON.stringify(own),
      own && `${s.fontSize} ${s.fontFamily.slice(0, 30)} ${s.color}`, s.backgroundColor !== 'rgba(0, 0, 0, 0)' && s.backgroundColor, s.borderTopWidth !== '0px' && `border ${s.borderTopWidth} ${s.borderTopColor}`,
      s.boxShadow !== 'none' && s.boxShadow, s.borderRadius !== '0px' && `round ${s.borderRadius}`, s.opacity !== '1' && `opacity ${s.opacity}`, s.cursor !== 'auto' && s.cursor].filter(Boolean).join(' | '));
  }
  return out.join('\n');
}

async function ask() {
  // one browser for all with the same options and scale
  const groups = new Map();
  for (const c of cases) { const k = JSON.stringify([c.options || {}, c.scale || 1]); groups.set(k, [...groups.get(k) || [], c]); }
  for (const [k, list] of groups) {
    const [options, scale] = JSON.parse(k);
    const d = await start({ width: 800, height: 500, scale, options });
    try {
      await d.page.evaluate(READ);
      await d.page.evaluate(LISTEN);
      for (const c of list) {
        const [width, height] = sizeOf(c), before = d.log.length;
        await d.page.mouse.move(0, 0);
        await d.page.setViewportSize({ width, height });
        await d.page.evaluate(async s => { Calc.updateSettings({ randomSeed: 'seed' }); Calc.setState(s); await settled(); await settled(); }, stateOf(c));
        await d.page.waitForTimeout(c.wait || 500);
        for (const [how, ...a] of c.mouse || []) {
          if (how === 'wait') await d.page.waitForTimeout(a[0]);
          else if (how === 'key') await d.page.keyboard[a[0]](a[1]);
          else if (how === 'eval') await d.page.evaluate(a[0]);
          else await d.page.mouse[how === 'click' ? 'click' : how](...a);
          await d.page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
        }
        const out = await d.page.evaluate(async () => {
          calls.length = 0;
          Calc.controller.requestRedrawGraph();
          await new Promise(r => setTimeout(r, 250));
          const b = Calc.graphpaperBounds, e = Calc.expressionAnalysis;
          return { calls, bounds: b.mathCoordinates, pixels: b.pixelCoordinates, errors: Object.entries(e).filter(x => x[1].isError).map(x => x[0] + ': ' + x[1].errorMessage) };
        });
        await d.page.screenshot({ path: path.join(folder, c.name + '.png') });
        // what the page itself lays over the paper: boxes with coordinates, fields of labels
        if (c.page) fs.writeFileSync(path.join(folder, c.name + '.page.txt'), await d.page.evaluate(laid));
        const { left, right, bottom, top } = out.bounds;
        fs.writeFileSync(path.join(folder, c.name + '.txt'), `${JSON.stringify([left, right, bottom, top])} ${out.errors.join('; ')}\n${out.calls.join('\n')}\n`);
        console.log(`${c.name}: ${out.calls.length} calls ${out.errors.join('; ')} ${d.log.slice(before).join('; ')}`);
      }
    } finally { await d.close(); }
  }
}

if (what === 'ask') await ask();
else if (what === 'compare') await (await import('./paper-compare.mjs')).compare(cases, folder, exe, stateOf, sizeOf);
