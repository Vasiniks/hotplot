// The extension on the other calculators of Desmos, the real ones: node test/pages.mjs [folder for pictures]    ONLY=geometry
import assert from 'node:assert/strict';
import { mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { sleep, start } from './browser.mjs';

const pictures = process.argv[2] ?? '', only = process.env.ONLY ?? '';
if (pictures) mkdirSync(pictures, { recursive: true });
const b = await start(), { page } = b;
let f;
const picture = async name => { if (pictures) await page.screenshot({ path: join(pictures, `${name}.png`) }); };
const until = async (look, want, what, ms = 8000) => {
  let got;
  for (const end = Date.now() + ms; Date.now() < end; await sleep(80)) { got = await look(); if (want instanceof RegExp ? want.test(got) : got === want) return got; }
  assert.fail(`${what}: ${JSON.stringify(got)} instead of ${want}`);
};
const sync = () => f.locator('#sync').textContent(), text = async () => b.real().evaluate(() => window.hotplot.text());
const write = async t => { await b.real().evaluate(t => window.hotplot.write(t), t); };
const tab = name => f.locator('.tab button', { hasText: name }).first().click();
const state = () => page.evaluate(() => Calc.getState());
// (the helpers that read the coordinates of points have an analysis, too)
const wrong = () => page.evaluate(() => Object.entries(Calc.expressionAnalysis).filter(([id, a]) => a.isError && Calc.getState().expressions.list.some(e => e.id === id)).map(([id, a]) => `${id}: ${a.errorMessage}`).join('\n'));
const tool = async (name, ...places) => { await page.getByRole('button', { name, exact: true }).first().click(); for (const [x, y] of places) { await page.mouse.click(x, y); await sleep(150); } };
const graph = async () => (await page.locator('.dcg-graph-outer').first().boundingBox());
const program = file => readFileSync(new URL(`../../plugin/skills/hotplot/manual/${file}.md`, import.meta.url), 'utf8').replaceAll('\r\n', '\n').match(new RegExp('```' + file + '\n([^]*?)```'))[1];
/** the engine takes the page's place, and leaves it */
const engineButton = () => page.locator('.hotplot-buttons button', { hasText: 'Engine' }).click();
const run = async () => { await engineButton(); await until(sync, /in the engine, [\d.]+ ms per tick/, 'the engine at work', 20000); await sleep(1200); return page.frames().find(x => /engine\.html$/.test(x.url())).locator('#view'); };
const rest = async () => { await engineButton(); await page.waitForFunction(() => !document.querySelector('.hotplot-engine')); };
const recorded = name => JSON.parse(readFileSync(new URL(`../../tests/graphs/${name}.json`, import.meta.url), 'utf8'));
/** a recorded graph is loaded into an empty one, becomes code, and the code changes nothing in it */
const taken = async name => {
  await write(''); await until(sync, /0 items/, 'nothing'); await sleep(700);
  await page.evaluate(g => Calc.setState(g), recorded(name)); await until(sync, /[1-9]\d* items in Desmos/, 'the loaded graph'); await sleep(600);
  const before = await state(), code = await text();
  await write(code + '\nquote "one more"\n'); await until(async () => (await state()).expressions.list.some(e => e.text === 'one more'), true, 'the new line');
  const after = await state(), say = g => g.expressions.list.filter(e => e.latex).map(e => [e.id, e.latex, e.color, e.hidden ?? false, e.folderId ?? null]);
  assert.deepEqual(say(after), say(before)); assert.deepEqual({ ...after.graph }, { ...before.graph });
  return code;
};

const tests = {
  async 'geometry: code'() {
    await write(program('geometry')); await until(sync, /[1-9]\d* items in Desmos/, 'the status'); await sleep(800);
    assert.equal(await wrong(), ''); assert.equal((await state()).graph.product, 'geometry-calculator'); await picture('geometry code');
  },
  async 'geometry: the tools write code'() {
    await write(''); await until(sync, /0 items/, 'nothing'); await sleep(500);
    const g = await graph(), at = (x, y) => [g.x + g.width * x, g.y + g.height * y];
    await tool('Point', at(0.3, 0.7), at(0.7, 0.7));
    await until(text, /^construction\n    point point\d+ = \(-?[\d.]+, -?[\d.]+\)\n    point point\d+ = \(-?[\d.]+, -?[\d.]+\)\n$/, 'two points in the code');
    await tool('Segment', at(0.3, 0.7), at(0.7, 0.7));
    await until(text, /\n    \w+ segment\d+ = segment\(point\d+, point\d+\)\n$/, 'the segment in the code');
    await tool('Circle', at(0.3, 0.7), at(0.7, 0.7)); await until(text, /\n    \w+ circle\d+ = circle\(point\d+, point\d+\)\n$/, 'the circle');
    await tool('Select'); await picture('geometry tools');
    // a point dragged
    const was = await text(); await page.mouse.move(...at(0.7, 0.7)); await page.mouse.down(); await page.mouse.move(...at(0.6, 0.5), { steps: 8 }); await page.mouse.up();
    await until(async () => (await text()) !== was, true, 'the moved point'); const moved = await text(); await sleep(900); assert.equal(await text(), moved, 'nothing goes round in circles');
    assert.equal(moved.split('\n').length, was.split('\n').length);
    // the code moves it back
    const [line] = was.split('\n').filter(l => !moved.includes(l)); await write(was); const place = line.match(/\((\S+), (\S+)\)/).slice(1).map(Number);
    await until(async () => (await state()).expressions.list.some(e => e.latex?.endsWith(`=\\left(${place.join(',')}\\right)`)), true, 'the point where it was');
    assert.equal(await wrong(), '');
  },
  async 'geometry: a graph of its tools'() { assert.match(await taken('geometry-tools'), /^construction\n/m); await picture('geometry taken over'); await taken('geometry-moves'); },
  async '3d: code'() {
    await write(program('space')); await until(sync, /[1-9]\d* items in Desmos/, 'the status'); await sleep(1500);
    assert.equal(await wrong(), ''); assert.equal((await state()).graph.product, 'graphing-3d'); await picture('3d code');
    await write('point P = (1, 1 + 1, 3)\n    show: yes\n'); await until(() => f.locator('.monaco-editor').first().textContent(), /\(1,\s2,\s3\)/, 'the value beside it');
  },
  async '3d: turned by hand'() {
    await write('z = sin(x) * cos(y)\n'); await until(sync, /1 item /, 'the status');
    await tab('graph.settings'); await until(text, /^product: "graphing-3d"\nviewport: x -5 to 5, y -5 to 5, z -5 to 5\n/, 'the settings');
    const g = await graph(), x = g.x + 60, y = g.y + 120;      // beside the surface: a click on it goes to its line
    await sleep(1500);                                        // while Desmos makes the surface it doesn't take a drag
    await page.mouse.move(x, y); await page.mouse.down(); await page.mouse.move(x + 120, y + 30, { steps: 8 }); await page.mouse.up();
    await until(text, /\nworldRotation3D: (-?[\d.]+, ){8}-?[\d.]+\n/, 'the turn in the file'); const turned = await text(); await sleep(1200); assert.equal(await text(), turned, 'nothing goes round in circles');
    await write(turned.replace(/worldRotation3D: .*/, 'worldRotation3D: 1, 0, 0, 0, 1, 0, 0, 0, 1') + 'showBox3D: no\n');
    await until(async () => { const { graph } = await state(); return `${graph.showBox3D} ${graph.worldRotation3D}`; }, 'false 1,0,0,0,1,0,0,0,1', 'the settings in Desmos'); await sleep(500); await picture('3d from above');
    await write('showBox3D: no\n'); await until(sync, /waits until the code is right/, 'the settings of 3D without its product'); assert.equal((await state()).expressions.list.length, 1);
    await write(turned); await tab('main.plot');
  },
  async '3d: the engine'() {
    await write('z = sin(x) * cos(y)\npoint P = (1, 1 + 1, 3)\n    show: yes\n'); await until(sync, /2 items /, 'the status'); await sleep(1500); await picture('3d before the engine');
    const engine = await run(); await picture('3d engine'); await until(() => f.locator('.monaco-editor').first().textContent(), /\(1,\s2,\s3\)/, 'the value beside it');
    const { x, y } = await engine.boundingBox(), was = (await state()).graph.worldRotation3D;
    await page.mouse.move(x + 60, y + 120); await page.mouse.down(); await page.mouse.move(x + 180, y + 150, { steps: 8 }); await page.mouse.up();
    await tab('graph.settings'); await until(text, /\nworldRotation3D: (-?[\d.]+, ){8}-?[\d.]+\n/, 'the turn in the file'); await tab('main.plot');
    await rest(); const now = await state(); assert.notDeepEqual(now.graph.worldRotation3D, was); assert.equal(now.graph.product, 'graphing-3d'); assert.equal(await wrong(), ''); await sleep(800); await picture('3d after the engine');
  },
  async 'geometry: the engine'() {
    await taken('geometry-tools'); const before = await state(), code = await text();
    await until(async () => (await f.locator('.view-line', { hasText: 'angle31' }).first().textContent()).replaceAll('\u00a0', ' '), /^ +num angle31 = directedangle\(point32, point33, point34\) *= -57\.8288°$/, 'the measure of an angle beside it');
    await run(); await picture('geometry engine'); await rest();
    const after = await state(), say = g => g.expressions.list.filter(e => e.latex).map(e => [e.id, e.latex, e.color, e.hidden ?? false]);
    assert.deepEqual(say(after), say(before)); assert.equal(after.graph.product, 'geometry-calculator'); assert.equal(await text(), code); await sleep(800); await picture('geometry after the engine');
  },
  async '3d: a graph'() { await taken('space'); await picture('3d taken over'); },
};

let failed = 0, there = '';
for (const [name, work] of Object.entries(tests)) {
  if (!name.includes(only)) continue;
  const which = `/${name.split(':')[0]}`, from = Date.now();
  try {
    if (there !== which) { await b.open(`${which}?lang=en`); await sleep(500); f = await b.editor(); await until(sync, /0 items in Desmos/, 'an empty graph'); there = which; }
    await work(); console.log(`PASS ${name} (${((Date.now() - from) / 1000).toFixed(1)} s)`);
  } catch (e) { failed++; there = ''; console.log(`FAIL ${name}: ${e.message.slice(0, 900)}`); await picture(`failed ${name}`.replace(/[^\w ]+/g, '')); }
}
if (b.log.length) { failed++; console.log(`FAIL errors in the browser:\n${[...new Set(b.log)].join('\n').slice(0, 3000)}`); }
await b.close();
console.log(failed ? `${failed} FAILED` : 'ALL PASSED');
process.exit(failed ? 1 : 0);
