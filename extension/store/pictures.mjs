// The pictures of the store page, out of the real extension on the real desmos.com: node store/pictures.mjs [name]
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { sleep, start } from '../test/browser.mjs';

const here = fileURLToPath(new URL('.', import.meta.url)), only = process.argv[2];
const example = n => JSON.parse(readFileSync(join(here, '../src/editor/examples.json'), 'utf8')).find(e => e.name === n).files['main.plot'];
const program = n => readFileSync(join(here, `${n}.plot`), 'utf8').replaceAll('\r\n', '\n');
const b = await start({ width: 1280, height: 800 }), { page } = b;
await b.open();
const f = await b.editor();
const real = (run, x) => b.real().evaluate(run, x);
const show = async (text, view, paper = false) => {
  await real(t => window.hotplot.write(t), text);
  await real(() => window.hotplot.put(1, 1));
  for (let n = 0; n < 60 && !/ items? in Desmos/.test(await f.locator('#sync').textContent()); n++) await sleep(100);
  await page.evaluate(on => Calc.updateSettings({ showGrid: on, showXAxis: on, showYAxis: on }), paper);
  if (view) await page.evaluate(v => Calc.setMathBounds(v), view);
  await sleep(1200);
};
const button = name => page.getByRole('button', { name, exact: true });
const shots = {
  async '1-code'() { await show(program('sunflower'), { left: -11, right: 11, bottom: -11, top: 11 }); },
  async '2-both'() {
    await page.evaluate(() => Calc.updateSettings({ expressionsCollapsed: false })); await show(program('sunflower'));
    await page.evaluate(() => { const p = Calc.graphpaperBounds.pixelCoordinates, high = 11 * p.height / p.width; Calc.setMathBounds({ left: -11, right: 11, bottom: -high, top: high }); }); await sleep(600);
  },
  async '3-writing'() {
    await page.evaluate(() => Calc.updateSettings({ expressionsCollapsed: true }));
    const text = program('sunflower'); await show(text, { left: -11, right: 11, bottom: -11, top: 11 });
    const lines = text.trimEnd().split('\n').length; await real(l => window.hotplot.put(l, 1), lines + 1);
    await page.keyboard.type('\nnum middle = me', { delay: 40 }); await sleep(1200);
  },
  async '4-engine'() { await show(example('Clicker')); await button('Engine').click(); await sleep(2000);
    for (let n = 0; n < 34; n++) { await page.mouse.click(757, 400); await sleep(60); }
    for (let n = 0; n < 2; n++) { await page.mouse.click(1050, 420); await sleep(200); }
    await sleep(3000); },
  async '5-dark'() { if (await button('Desmos').count()) await button('Desmos').click(); else await button('Engine').click(); await sleep(800); await f.locator('#look').click(); await show(example('Neural network'), { left: -3, right: 11, bottom: -7, top: 7 }); await sleep(2500); },
};
for (const [name, take] of Object.entries(shots)) if (only !== 'tile' && (!only || name.includes(only))) { await take(); await page.mouse.move(5, 795); await sleep(300); await page.screenshot({ path: join(here, `${name}.png`) }); console.log(name); }
// the icon in its three sizes, and the small tile
const logo = readFileSync(join(here, '../icons/logo.svg'), 'utf8'), blank = await b.context.newPage();
if (!only) for (const [size, edge] of [[16, 0], [48, 0], [128, 16]]) {
  await blank.setViewportSize({ width: size, height: size });
  await blank.setContent(`<style>html,body{margin:0;background:transparent}svg{display:block;margin:${edge}px;width:${size - 2 * edge}px;height:${size - 2 * edge}px}</style>${logo}`);
  writeFileSync(join(here, `../icons/${size}.png`), await blank.screenshot({ omitBackground: true }));
}
// the tile: the flame, its wave going on to both sides
if (!only || only === 'tile') {
  const wave = (from, to) => 'M' + Array.from({ length: 81 }, (_, n) => { const x = from + (to - from) * n / 80; return `${x.toFixed(2)} ${(63 - 7.5 * Math.cos((x - 17.3) / 58.7 * 2 * Math.PI)).toFixed(2)}`; }).join('L');
  const mark = logo.replace(/^<svg[^>]*>/, '').replace(/<\/svg>\s*$/, '');
  await blank.setViewportSize({ width: 440, height: 280 });
  await blank.setContent(`<style>html,body{margin:0}svg{display:block}</style><svg width="440" height="280" viewBox="-60.4 -19 220.8 140.5"><rect x="-70" y="-30" width="240" height="160" fill="#e2432a"/>${mark}<path d="${wave(-70, 1)}${wave(99, 170)}" fill="none" stroke="#fff" stroke-width="7.4" stroke-linecap="round"/></svg>`);
  await blank.screenshot({ path: join(here, 'tile.png') });
}
await b.close();
