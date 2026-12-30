// The extension on the real desmos.com: node test/e2e.mjs [folder for pictures]    ONLY=words of a test's name
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { sleep, start } from './browser.mjs';
import { decode, unzip } from './decode.mjs';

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
const sync = () => f.locator('#sync').textContent();
const latex = id => page.evaluate(id => Calc.getState().expressions.list.find(e => e.id === id)?.latex ?? null, id);
// (async: while the editor is being made anew there is no frame to ask)
const text = async () => b.real().evaluate(() => window.hotplot.text());
const button = name => page.getByRole('button', { name, exact: true });
const write = async t => { await b.real().evaluate(t => window.hotplot.write(t), t); };
const put = async (line, column) => { await b.real().evaluate(([l, c]) => window.hotplot.put(l, c), [line, column]); };
const engine = () => page.frames().find(x => /engine\.html$/.test(x.url()));

// ---- films: a point at (a+s-3, 2), of a graph 20 wide and 11.25 high; a goes on by one in so many ms
const moving = (playing = false, slow = 100) => ({ version: 11, graph: { viewport: { xmin: -10, xmax: 10, ymin: -5.625, ymax: 5.625 } }, expressions: {
  list: [['a=0'], ['s=0', { slider: { hardMin: true, hardMax: true, min: '-5', max: '5', step: '1' } }], ['\\left(a+s-3,2\\right)', { color: '#2d70b3', pointSize: '40' }], ['g_{o}=a\\to a+1']].map(([latex, more], k) => ({ type: 'expression', id: `m${k + 1}`, color: '#c74440', latex, ...more })),
  ticker: { handlerLatex: `a\\to a+\\frac{\\operatorname{dt}}{${slow}}`, minStepLatex: '10', open: true, playing } } });
const inEngine = async graph => { await page.evaluate(g => Calc.setState(g), graph); await sleep(600); await button('Engine').click(); await page.waitForFunction(() => document.documentElement.classList.contains('hotplot-running')); };
const outOfEngine = async () => { await button('Engine').click(); await page.waitForFunction(() => !document.querySelector('.hotplot-engine')); };
const film = id => engine().locator(`#film-${id}`);
/** the height goes along with the width until it is written itself: first one, then the other */
const sized = async (w, h) => { await film('width').fill(String(w)); await film('width').press('Tab'); await film('height').fill(String(h)); await film('height').press('Tab'); };
const taken = (n, what, ms) => until(() => film('sum').textContent(), new RegExp(`^${n} frames?, `), what, ms);
const TYPES = { mp4: 'video/mp4', webm: 'video/webm', gif: 'image/gif', apng: 'image/png', webp: 'image/webp', png: 'image/png' };
const saved = async kind => {
  await film('kind').selectOption(kind);
  const [file] = await Promise.all([page.waitForEvent('download', { timeout: 60000 }), film('save').click()]);
  return { name: file.suggestedFilename(), path: await file.path() };
};
const near = (a, b, by, what) => assert.ok(Math.abs(a - b) <= by, `${what}: ${a} instead of ${b}`);
/** the film as it is written and read again: so many frames, seconds, and where the point is at first and at last */
const same = async (kind, count, seconds, from, to, [width, height] = [640, 360]) => {
  const got = await decode(page, (await saved(kind)).path, TYPES[kind]), first = got.places[0], last = got.places.at(-1);
  assert.deepEqual([got.count, got.width, got.height], [count, width, height], kind);
  // a GIF counts in hundredths of a second: half of one is as near as it gets
  near(got.seconds, seconds, kind === 'gif' ? 0.00501 : 0.0021, `${kind}: seconds`);
  for (const [p, x] of [[first, from], [last, to]]) { near(p[0] * 20 - 10, x, 0.05, `${kind}: x`); near(5.625 - p[1] * 11.25, 2, 0.05, `${kind}: y`); }
  // no frame twice, none left out
  got.places.forEach((p, k) => near(p[0] * 20 - 10, from + (to - from) * k / (count - 1), 0.05, `${kind}: frame ${k + 1}`));
};
const videos = async () => { await until(() => film('kind').locator('option').first().textContent(), /^MP4/, 'the formats'); await sleep(400); return film('kind').locator('option:enabled').evaluateAll(all => all.map(o => o.value).filter(v => v === 'mp4' || v === 'webm')); };

const tests = {
  async 'another calculator of Desmos is followed'() {
    await page.evaluate(() => Calc.destroy());
    await until(() => page.locator('.hotplot-button').count(), 0, 'no buttons without a calculator');
    await page.evaluate(() => {
      const d = document.getElementById('graph-container').appendChild(Object.assign(document.createElement('div'), { style: 'position:absolute;inset:0' }));
      window.Calc = Desmos.GraphingCalculator(d); Calc.setExpression({ id: 'q', latex: 'q=41' });
    });
    await until(() => page.locator('.hotplot-button').count(), 2, 'the buttons');
    await until(() => text().catch(() => ''), /q = 41/, 'the code of its graph');
    await b.open(); f = await b.editor();
    // the page of Desmos itself goes on asking the calculator that was thrown away here
    b.log.splice(0, b.log.length, ...b.log.filter(x => !/hasUnsavedChanges.*at \S*hasUnsavedChanges \(https:\/\/www\.desmos\.com\/assets/.test(x)));
  },
  async 'code becomes a graph'() {
    await write('num speed = 3\n    slider: 0 to 10\n\npoint ball = (speed, 2)\n    show: yes\n');
    await until(() => latex('src-ball'), 'b_{all}=\\left(s_{peed},2\\right)', 'the point');
    await until(sync, /2 items in Desmos/, 'the status');
    assert.ok(await page.locator('.dcg-action-save.dcg-btn-blue').count(), 'it can be saved');
    await until(() => f.locator('.view-lines').textContent().then(t => /= ?.?\(3, 2\)/.test(t.replace(/\u00a0/g, ' '))), true, 'the value beside the line');
  },
  async 'a mistake is told and the graph stays'() {
    await write('num speed = 3\n    slider: 0 to 10\n\npoint ball = (speeed, 2)\n    show: yes\n');
    await until(sync, /waits until the code is right/, 'the status');
    await f.locator('#counts').click();
    await until(() => f.locator('#problems-list li').first().textContent(), /speeed.*Ln 4/, 'the list of problems');
    assert.equal(await latex('src-ball'), 'b_{all}=\\left(s_{peed},2\\right)');
    await picture('mistake');
    await f.locator('#counts').click();
    await write('num speed = 3\n    slider: 0 to 10\n\npoint ball = (speed, 2)\n    show: yes\n');
    await until(sync, /2 items in Desmos/, 'the status after');
  },
  async 'changes in Desmos become code'() {
    await page.evaluate(() => { Calc.updateSettings({ expressionsCollapsed: false }); }); await sleep(700);
    // a slider dragged with the mouse
    const thumb = page.locator('.dcg-slider-container .dcg-thumb, .dcg-thumb').first();
    await thumb.waitFor({ timeout: 5000 });
    const box = await thumb.boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2); await page.mouse.down(); await page.mouse.move(box.x + 60, box.y + box.height / 2, { steps: 5 }); await page.mouse.up();
    await until(async () => /^num speed = (?!3\n)[\d.]+\n {4}slider: 0 to 10\n/.test(await text()), true, 'the slider in the code');
    // a formula typed at the end of the list
    const last = await page.locator('.dcg-expressionitem').last().boundingBox();
    await page.mouse.click(last.x + 160, last.y + 22); await sleep(200);
    await page.keyboard.type('y=s_peed', { delay: 25 });
    await until(async () => /\ny = speed\n/.test(await text()), true, 'the new formula in the code');
    await picture('both');
    const code = await text();
    await sleep(700);
    assert.equal(await text(), code, 'nothing goes round in circles');
    await page.evaluate(() => Calc.updateSettings({ expressionsCollapsed: true }));
  },
  async 'a point gets its name in Desmos'() {
    await write('# the corner\n(1, 1)   # here\n    color: red\n');
    await until(sync, /1 item/, 'the status');
    await page.evaluate(() => { Calc.updateSettings({ expressionsCollapsed: false }); }); await sleep(700);
    const box = await page.locator('.dcg-expressionitem .dcg-mq-root-block').first().boundingBox();
    await page.mouse.click(box.x + 6, box.y + box.height / 2); await page.keyboard.press('Home');
    await page.keyboard.type('P=', { delay: 400 });
    await until(text, '# the corner\npoint P = (1, 1)   # here\n    color: red\n    show: yes\n', 'the named point in the code');
    await page.evaluate(() => Calc.updateSettings({ expressionsCollapsed: true }));
  },
  async 'completion'() {
    await write('num speed = 3\npoint ball = (speed, 2)\n    show: yes\n\npart button(text, place)\n    point spot = place\n        label: text\n\nbutton("Buy", (1, 2))\nnum faster = \n');
    await put(10, 17);
    await page.keyboard.type('sp', { delay: 60 });
    await f.locator('.suggest-widget.visible .monaco-list-row').first().waitFor({ timeout: 5000 });
    assert.match(await f.locator('.suggest-widget .monaco-list-row.focused').textContent(), /^speed/);
    await picture('completion');
    await page.keyboard.press('Tab');
    await until(async () => (await text()).split('\n')[9], 'num faster = speed', 'the completed name');
    await page.keyboard.type(' * hyp', { delay: 60 }); await sleep(400);
    assert.match(await f.locator('.suggest-widget .monaco-list-row.focused').textContent(), /hypot/);
    await page.keyboard.press('Tab'); await sleep(400);
    assert.match(await f.locator('.parameter-hints-widget').textContent(), /hypot\(a, b\)/);
    await picture('parameters');
    await page.keyboard.press('Escape'); await page.keyboard.press('Escape');
  },
  async 'hover, go to, rename'() {
    await write('num speed = 3\npoint ball = (speed, 2)\n    show: yes\n\nfcn twice(speed) = 2 * speed\n"ring": x^2 + y^2 = speed\n');
    await until(sync, /4 items/, 'the status');
    await sleep(500);
    await f.locator('.view-line').nth(1).getByText('speed').hover(); await sleep(900);
    assert.match(await f.locator('.monaco-hover:visible').first().textContent(), /num speed = 3/);
    await picture('hover');
    await put(6, 1); await f.locator('.view-line').nth(1).getByText('speed').hover();
    await f.locator('.monaco-hover:visible a', { hasText: 'show me' }).click(); await until(() => f.locator('#position').textContent(), /^Ln 1, /, 'the line that `show me` goes to');
    await f.locator('.hp-flash').first().waitFor({ timeout: 1000 });
    await put(6, 22); await page.keyboard.press('F12'); await until(() => f.locator('#position').textContent(), /^Ln 1, /, 'the place of the definition');
    await page.keyboard.press('F2'); await f.locator('.rename-box input, .rename-input').first().waitFor({ timeout: 4000 }); await sleep(250); await page.keyboard.press('Control+a'); await page.keyboard.type('pace'); await picture('rename'); await page.keyboard.press('Enter');
    await until(text, 'num pace = 3\npoint ball = (pace, 2)\n    show: yes\n\nfcn twice(speed) = 2 * speed\n"ring": x^2 + y^2 = pace\n', 'the renamed program');
    await until(() => latex('src-pace'), 'p_{ace}=3', 'the renamed graph');
  },
  async 'typing helps'() {
    await write('');
    await put(1, 1);
    await page.keyboard.type('num \\phi = 2', { delay: 20 }); await page.keyboard.press('Escape'); await page.keyboard.press('Enter');
    await until(text, 'num φ = 2\n', 'the Greek letter');
    await page.keyboard.type('num all = sum', { delay: 20 }); await page.keyboard.press('Escape'); await page.keyboard.press('Enter');
    await until(text, 'num φ = 2\nnum all = sum\n    lower: k = 1\n    upper: 10\n    of: ', 'the lines of a sum');
    await page.keyboard.press('Escape');
    await write('point P=(1,2)\n    show:yes\n'); await sleep(500);
    await f.locator('#format').click();
    await until(text, 'point P = (1, 2)\n    show: yes\n', 'the formatted text');
  },
  async 'a text over several lines'() {
    const note = () => page.evaluate(() => Calc.getState().expressions.list.find(e => e.type === 'text')?.text ?? null);
    await write(''); await put(1, 1);
    await page.keyboard.type('quote "hello', { delay: 20 }); await page.keyboard.press('Escape'); await page.keyboard.press('Enter');
    await page.keyboard.type('this did not end', { delay: 20 });
    await until(text, 'quote "hello\n    this did not end"', 'the lines as they are typed');
    await until(note, 'hello\nthis did not end', 'the note in Desmos');
    await write('num a = 1\n\nquote\n    "START quote\n    end quote"\npoint p = (a, 1)\n    label: "two\n        lines"\n    show: yes\n');
    await until(note, 'START quote\nend quote', 'the note under its word');
    await until(() => page.evaluate(() => Calc.getState().expressions.list.at(-1).label), 'two\nlines', 'the label');
    await sleep(400); await picture('quote');
    await page.evaluate(() => { const s = Calc.getState(); s.expressions.list.find(e => e.type === 'text').text = 'changed\n\nin Desmos'; Calc.setState(s, { allowUndo: true }); });
    await until(text, 'num a = 1\n\nquote\n    "changed\n\n    in Desmos"\npoint p = (a, 1)\n    label: "two\n        lines"\n    show: yes\n', 'the note back in the code');
  },
  async 'the engine runs and hands the graph back'() {
    await write('num clock = 0\npoint ball = (clock, 2)\n    show: yes\n    color: orange\n    pointSize: 30\n\nticker\n    period: 20\n    clock -> clock + 0.01\n');
    await until(sync, /2 items in Desmos/, 'the status');
    await button('Engine').click();
    await until(sync, /in the engine, [\d.]+ ms per tick/, 'the engine at work');
    await sleep(500); await picture('engine');
    const value = async () => Number((await f.locator('.view-lines').textContent()).match(/clock\s=\s0\D+([\d.]+)/)?.[1]);
    const first = await value(); await sleep(700); assert.ok(await value() > first, `the clock runs: ${first}`);
    assert.equal(await page.evaluate(() => Calc.getState().expressions.ticker.playing ?? false), false, 'Desmos rests');
    await write((await text()).replace('pointSize: 30', 'pointSize: 12')); await until(sync, /in the engine/, 'the status'); await sleep(500);
    await button('Engine').click();
    await page.waitForFunction(() => !document.querySelector('.hotplot-engine'));
    const there = await page.evaluate(() => { const s = Calc.getState(), at = id => s.expressions.list.find(e => e.id === id); return { clock: at('src-clock').latex, size: at('src-ball').pointSize, playing: s.expressions.ticker.playing }; });
    assert.ok(Number(there.clock.split('=')[1]) > 0.3, there.clock); assert.equal(there.size, '12'); assert.equal(there.playing, true);
    assert.match(await text(), /^num clock = 0\n/);
  },
  async 'changes made in the engine, saving, another graph'() {
    await write('num tall = 3\n    slider: 0 to 10\n\npoint ball = (1, 2)\n    show: yes\n\nnum clock = 0\nticker\n    clock -> clock + 1\n'); await until(sync, /3 items in Desmos/, 'the status');
    await button('Engine').click(); await until(sync, /in the engine, /, 'the engine at work');
    const place = await page.locator('.hotplot-engine').boundingBox(), bounds = await page.evaluate(() => Calc.getState().graph.viewport);
    const at = (x, y) => [place.x + place.width * (x - bounds.xmin) / (bounds.xmax - bounds.xmin), place.y + place.height * (1 - (y - bounds.ymin) / (bounds.ymax - bounds.ymin))];
    await sleep(600); await page.mouse.move(...at(1, 2)); await page.mouse.down(); await page.mouse.move(...at(3, 4), { steps: 8 }); await page.mouse.up();
    await until(async () => /point ball = \((?!1,)[\d.]+, (?!2\))[\d.]+\)/.test(await text()), true, 'the dragged point in the code');
    assert.match(await text(), /num clock = 0\n/);
    // Save stores what the engine shows, from the page and from the editor
    const signUp = () => page.evaluate(() => /cookies only for logged in users/.test(document.body.innerText));
    await put(1, 1); await page.keyboard.press('Control+s'); await until(signUp, true, 'Save asks to log in');
    assert.match(await latex('src-ball'), /^b_\{all\}=\\left\((?!1,)/);
    await page.keyboard.press('Escape'); await until(signUp, false, 'the dialog is gone');
    await page.locator('.dcg-action-save').click(); await until(signUp, true, 'the button asks to log in'); await page.keyboard.press('Escape'); await until(signUp, false, 'the dialog is gone');
    // another graph
    await page.evaluate(() => Calc.setState({ version: 11, graph: { viewport: { xmin: -5, xmax: 5, ymin: -5, ymax: 5 } }, expressions: { list: [{ type: 'expression', id: '1', latex: 'b=7', color: '#c74440' }] } }));
    await until(text, 'num b = 7\n', 'the code of the other graph'); await until(sync, /1 item in the engine/, 'the engine goes on');
    await button('Engine').click(); await page.waitForFunction(() => !document.querySelector('.hotplot-engine')); assert.equal(await latex('1'), 'b=7');
  },
  async 'undo in Desmos'() {
    await write('num b = 7\n'); await until(() => latex('1'), 'b=7', 'the graph'); await write('num b = 8\n'); await until(() => latex('1'), 'b=8', 'the change');
    await page.evaluate(() => Calc.updateSettings({ expressionsCollapsed: false })); await sleep(600);
    await page.locator('.dcg-action-undo').click(); await until(text, 'num b = 7\n', 'the undone change in the code'); await page.evaluate(() => Calc.updateSettings({ expressionsCollapsed: true }));
  },
  async 'both looks'() {
    await write('quote\n    "A wave that you can bend.\n    Drag tall in the list, or change it here."\n\nfolder "Wave"\n    num tall = 2\n        slider: 0 to 5\n\n    fcn wave(x) = tall * sin(x)\n\n    "the wave": y = wave(x)\n        color: purple\n        lineWidth: 4\n\nlist dots = [(k, wave(k)) for k = [1...12]]\nlist many = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]\n\npart star(place, size)\n    "star": polygon([place + size * (cos(t), sin(t)) for t = [0, 2.5...12.5]])\n        color: orange\n\nstar((3, 3), 1)\n');
    await until(sync, /items in Desmos/, 'the status'); await sleep(500);
    const said = () => f.locator('html').getAttribute('data-look'), worn = () => page.evaluate(() => document.documentElement.dataset.hotplotLook), font = () => f.locator('.view-lines').evaluate(e => getComputedStyle(e).fontFamily.split(',')[0]);
    assert.deepEqual([await said(), await worn()], ['light', 'light'], 'light is the first look');
    assert.match(await font(), /IBM Plex Mono/); assert.ok(await b.real().evaluate(() => document.fonts.check('italic 14px "IBM Plex Mono"')), 'the font is there');
    await picture('light');
    await f.locator('#look').click(); await until(said, 'dark', 'the editor'); await until(worn, 'dark', 'the buttons on the page'); assert.match(await font(), /Consolas/); await sleep(300); await picture('dark');
    await f.locator('#more').click(); await picture('menu'); await f.getByText('Light, like Desmos').click(); await until(said, 'light', 'the editor again'); await until(worn, 'light', 'the buttons again');
  },
  async 'the settings in a file of their own'() {
    const paper = () => page.evaluate(() => { const s = Calc.getState(); return { ...s.graph, seed: s.randomSeed }; }), tab = name => f.locator('.tab button', { hasText: name }).first().click();
    await write('y = x\n'); await until(sync, /1 item/, 'the status');
    await tab('graph.settings');
    await until(text, /^viewport: x -?[\d.]+ to [\d.]+, y -?[\d.]+ to [\d.]+\n/, 'the view');
    // the file into the graph
    await write('viewport: x -4 to 4, y -3 to 3\nshowGrid: no\nxAxisLabel: "time"\nrandomSeed: "abc"\n');
    await until(async () => { const p = await paper(); return [p.showGrid, p.xAxisLabel, p.seed, p.viewport.xmin, p.viewport.xmax].join(); }, 'false,time,abc,-4,4', 'the settings in Desmos');
    await picture('settings');
    // the names and values that can stand there
    await write('showGrid: no\n'); await put(2, 1); await page.keyboard.type('yAxisSc', { delay: 40 });
    await until(() => f.locator('.suggest-widget.visible .monaco-list-row').first().textContent().catch(() => ''), /yAxisScale/, 'the name');
    await page.keyboard.press('Enter'); await until(() => f.locator('.suggest-widget.visible .monaco-list-row').allTextContents().then(t => t.join()), /linear.*logarithmic/, 'its values'); await picture('settings completion');
    await page.keyboard.press('ArrowDown'); await page.keyboard.press('Enter'); await until(text, 'showGrid: no\nyAxisScale: "logarithmic"', 'the line');
    await until(() => paper().then(p => p.yAxisScale), 'logarithmic', 'the scale in Desmos');
    await f.locator('.view-line').first().getByText('showGrid').hover(); await until(() => f.locator('.monaco-hover:visible').first().textContent().catch(() => ''), /The lines of the grid.*yes/s, 'what it is');
    await write('viewport: x -4 to 4, y -3 to 3\nshowGrid: no\nxAxisLabel: "time"\nrandomSeed: "abc"\n'); await until(() => paper().then(p => p.xAxisLabel), 'time', 'the settings again'); await page.keyboard.press('Escape');
    // moved with the mouse, beside the curve
    const at = await page.locator('.dcg-graph-outer').first().boundingBox();
    await page.mouse.move(at.x + at.width / 2, at.y + 150); await page.mouse.down(); await page.mouse.move(at.x + at.width / 2 + 90, at.y + 180, { steps: 6 }); await page.mouse.up();
    await until(text, /^viewport: x -(?!4 )[\d.]+ to (?!4,)[\d.]+, .*\nshowGrid: no\nxAxisLabel: "time"\nrandomSeed: "abc"\n$/, 'the moved view in the file');
    const moved = await text(); await sleep(900); assert.equal(await text(), moved, 'nothing goes round in circles');
    // the engine
    await button('Engine').click(); await page.waitForFunction(() => document.documentElement.classList.contains('hotplot-running'));
    await write(moved.replace('showGrid: no', 'showGrid: yes')); await until(sync, /in the engine/, 'the status with the engine');
    const view = await engine().locator('#view').boundingBox();
    await page.mouse.move(view.x + view.width / 2, view.y + view.height / 2); await page.mouse.wheel(0, -300);
    await until(async () => (await text()).split('\n')[0] !== moved.split('\n')[0], true, 'zoomed in the engine');
    const zoomed = await text(); await outOfEngine();
    const [xmin, xmax] = zoomed.match(/x (\S+) to ([^,]+),/).slice(1).map(Number), after = await paper();
    near(after.viewport.xmin, xmin, 1e-3, 'left'); near(after.viewport.xmax, xmax, 1e-3, 'right'); assert.notEqual(after.showGrid, false);
    await tab('main.plot'); assert.equal(await text(), 'y = x\n');
  },
  async 'more files'() {
    await write('num tall = 2\n\ninclude "waves.plot"\n'); await until(sync, /waits/, 'a missing file is a mistake');
    await write('num tall = 2\n'); await until(sync, /1 item/, 'the status');
    await f.locator('#more').click(); await f.getByText('New file').click();
    await until(() => f.locator('.tab.on').textContent(), 'part2.plot', 'the new file');
    await write('"wave": y = tall * sin(x)\n'); await until(sync, /2 items in Desmos/, 'the item of the new file');
    await f.locator('#files button').first().click(); assert.equal(await text(), 'num tall = 2\n\ninclude "part2.plot"\n'); await sleep(600); await picture('files');
    await page.keyboard.down('Control'); await f.locator('.view-line').nth(2).getByText('part2.plot').click(); await page.keyboard.up('Control');
    await until(() => f.locator('.tab.on').textContent(), 'part2.plot', 'the file behind the link');
    await f.locator('#more').click(); await f.getByText('Delete part2.plot').click();
    await until(sync, /1 item in Desmos/, 'the status after deleting'); assert.equal((await text()).trimEnd(), 'num tall = 2');
  },
  async 'pictures'() {
    await write('num tall = 2\n'); await until(sync, /1 item/, 'the status');
    await b.real().evaluate(async () => {
      const c = new OffscreenCanvas(40, 20), g = c.getContext('2d'); g.fillStyle = 'tomato'; g.fillRect(0, 0, 40, 20);
      const files = new DataTransfer(); files.items.add(new File([await c.convertToBlob()], 'Red Box.png', { type: 'image/png' }));
      document.getElementById('editor').dispatchEvent(new DragEvent('drop', { dataTransfer: files, bubbles: true, cancelable: true }));
    });
    await until(sync, /2 items in Desmos/, 'the picture in the graph');
    assert.equal(await text(), 'num tall = 2\n\nimage "red-box"\n    picture: "pictures/red-box.png"\n    center: (0, 0)\n    width: 4\n    height: 2\n\n'.replace(/\n\n$/, '\n\n'));
    assert.match(await page.evaluate(() => Calc.getState().expressions.list[1].image_url), /^data:image\/png;base64,/);
    await sleep(300); await picture('picture');
    await f.locator('#more').click(); await f.getByRole('menuitem', { name: 'Catch the star' }).click(); await until(sync, /items in Desmos/, 'the example with a picture');
    assert.equal(await f.locator('#counts').textContent(), '00');
  },
  async 'closing, opening, the same program again'() {
    const before = await text();
    await sleep(600);
    await button('Code').click(); await page.waitForFunction(() => !document.querySelector('.hotplot-code'));
    f = await b.editor();
    await until(sync, /items? in Desmos/, 'the status');
    assert.equal(await text(), before);
  },
  async 'a graph without code becomes code'() {
    await page.evaluate(() => Calc.setState({ version: 11, graph: { viewport: { xmin: -5, xmax: 5, ymin: -5, ymax: 5 } }, expressions: { list: [{ type: 'expression', id: '1', latex: 'a_{mount}=4', slider: { hardMin: true, hardMax: true, min: '0', max: '8' }, color: '#c74440' }, { type: 'expression', id: '2', latex: 'y=a_{mount}\\sin\\left(x\\right)', color: '#2d70b3' }] } }));
    await until(async () => /var amount = 4\n {4}slider: 0 to 8/.test(await text()) && /y = amount \* sin\(x\)/.test(await text()), true, 'the code of the graph');
    await write((await text()).replace('amount = 4', 'amount = 2')); await until(() => latex('1'), 'a_{mount}=2', 'the item with its own id');
  },
  async 'pictures in the engine: linked and written into the graph, chosen, moved, stretched'() {
    // half red, half blue. The first server allows everybody, the second desmos.com alone, the third nobody
    const png = await page.evaluate(() => { const c = document.createElement('canvas'); c.width = 40; c.height = 20; const p = c.getContext('2d'); p.fillStyle = '#e03c3c'; p.fillRect(0, 0, 20, 20); p.fillStyle = '#3c78dc'; p.fillRect(20, 0, 20, 20); return c.toDataURL('image/png'); });
    const body = Buffer.from(png.split(',')[1], 'base64');
    for (const [host, allows] of [['open', '*'], ['ours', 'https://www.desmos.com'], ['closed', 'https://nobody.test']]) await b.context.route(`https://${host}.test/**`, r => r.fulfill({ status: 200, contentType: 'image/png', headers: { 'access-control-allow-origin': allows }, body }));
    const image = (id, image_url, x, y) => ({ type: 'image', id, name: id, image_url, center: `\\left(${x},${y}\\right)`, width: '4', height: '2' });
    const drawing = `data:image/svg+xml;utf8,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><rect width="20" height="20" fill="#e03c3c"/><rect x="20" width="20" height="20" fill="#3c78dc"/></svg>')}`;
    await page.evaluate(list => Calc.setState({ version: 11, graph: { viewport: { xmin: -10, xmax: 10, ymin: -10, ymax: 10 } }, expressions: { list } }), [image('open', 'https://open.test/a.png', -5, 5), image('ours', 'https://ours.test/a.png', 5, 5), image('raw', png, 0, 0), image('drawing', drawing, -5, -5), image('closed', 'https://closed.test/a.png', 5, -5)]);
    await until(text, /closed/, 'the code'); await button('Engine').click(); await until(sync, /in the engine/, 'the engine at work');
    const place = await page.locator('.hotplot-engine').boundingBox(), unit = place.width / 20;
    const at = (x, y) => [place.x + place.width / 2 + x * unit, place.y + place.height / 2 - y * unit];
    const colors = async (...spots) => {
      const shot = (await page.screenshot()).toString('base64');
      return page.evaluate(async ([shot, spots]) => {
        const i = new Image(); i.src = `data:image/png;base64,${shot}`; await i.decode();
        const c = document.createElement('canvas'); c.width = i.width; c.height = i.height; const p = c.getContext('2d'); p.drawImage(i, 0, 0);
        return spots.map(([x, y]) => { const [r, g, b] = p.getImageData(Math.round(x), Math.round(y), 1, 1).data; return r > 180 && g < 100 ? 'red' : b > 180 && r < 100 ? 'blue' : 'other'; }).join(' ');
      }, [shot, spots]);
    };
    // (away from the lines of the grid, which lie over them)
    const halves = (x, y) => [at(x - 0.77, y + 0.63), at(x + 0.77, y + 0.63)];
    await until(() => colors(...halves(-5, 5), ...halves(5, 5), ...halves(0, 0), ...halves(-5, -5), ...halves(5, -5)), 'red blue red blue red blue red blue other other', 'the pictures');
    const drag = async (from, to) => { await page.mouse.move(...at(...from)); await page.mouse.down(); await page.mouse.move(...at(...to), { steps: 6 }); await page.mouse.up(); };
    await page.mouse.click(...at(1.4, 0.6));
    // what the engine wrote, as the code editor shows it
    const field = async key => (await text()).split('image "raw"')[1].match(new RegExp(`${key}: (.*)`))[1];
    await drag([0, 0], [2, -2]);
    await until(async () => { const [x, y] = (await field('center')).match(/-?[\d.]+/g).map(Number); return Math.hypot(x - 2, y + 2) < 0.1; }, true, 'the middle');
    await drag([4, -2], [5, -2]);
    await until(async () => Math.abs(await field('width') - 6) < 0.15 && await field('height'), '2', 'the edge: the middle stays, the height too');
    await drag([5, -1], [8, 0]);
    await until(async () => { const [w, h] = [Number(await field('width')), Number(await field('height'))]; return Math.abs(w - 12) < 0.3 && Math.abs(w / h - 3) < 0.15; }, true, 'the corner: as wide for its height as before');
    await picture('pictures');
    await button('Engine').click(); await page.waitForFunction(() => !document.querySelector('.hotplot-engine'));
    const raw = await page.evaluate(() => Calc.getState().expressions.list.find(e => e.id === 'raw'));
    assert.ok(Math.abs(raw.width - 12) < 0.3, `Desmos has it too: ${raw.width}`); assert.equal(raw.image_url, png);
  },
  async 'a film of the running graph'() {
    await inEngine(moving());
    await engine().getByRole('button', { name: 'Video' }).click();
    assert.equal(await film('from').inputValue(), 'ticks');
    await film('count').fill('31'); await sized(640, 360); await film('fps').fill('30');
    await film('range').selectOption('own');
    for (const [id, v] of Object.entries({ left: -10, right: 10, bottom: -5.625, top: 5.625 })) await film(id).fill(String(v));
    await film('take').click(); await taken(31, 'the frames');
    await picture('film light');
    const can = await videos();
    assert.ok(can.includes('webm'), 'WebM can be written');
    if (!can.includes('mp4')) assert.match(await film('why').textContent(), /can’t write MP4.*WebM/);
    console.log(`     videos written here: ${can.join(', ')}`);
    // 30 steps of 1/30 s: 10 to the right
    for (const kind of [...can, 'gif', 'apng', 'webp']) await same(kind, 31, 31 / 30, -3, 7);
    assert.match((await saved('webm')).name, /^[^|\\/]+\.webm$/);
    // faster than a GIF can be
    await film('fps').fill('60'); await film('kind').selectOption('gif'); await film('fps').press('Tab');
    assert.ok(await film('save').isDisabled()); assert.match(await film('why').textContent(), /at most 50/);
    // the graph itself knows nothing of it
    await outOfEngine();
    assert.equal(await latex('m1'), 'a=0');
    assert.equal(await page.evaluate(() => Calc.getState().expressions.ticker.playing ?? false), false);
  },
  async 'films of a slider and of an action'() {
    await inEngine(moving());
    await engine().getByRole('button', { name: 'Video' }).click();
    await film('from').selectOption('slider');
    assert.deepEqual(await film('slider').locator('option').allTextContents(), ['a', 's']);
    await film('slider').selectOption({ label: 's' });
    assert.deepEqual([await film('a').inputValue(), await film('b').inputValue(), await film('step').inputValue()], ['-5', '5', '1'], 'the slider’s own way');
    await sized(640, 360); await film('fps').fill('10');
    await film('take').click(); await taken(11, 'the values of the slider');
    await same('webp', 11, 1.1, -8, 2);
    await same('webm', 11, 1.1, -8, 2);
    await film('clear').click(); assert.ok(await film('taken').isHidden(), 'all are deleted');
    await film('from').selectOption('action');
    assert.deepEqual(await film('action').locator('option').allTextContents(), ['go']);
    await film('count').fill('6'); await film('take').click(); await taken(6, 'the action again and again');
    await same('apng', 6, 0.6, -3, 2);
    // one deleted with the keys: the last
    assert.ok(await film('delete').isEnabled() && await film('clear').isEnabled(), 'before anything was saved'); await film('strip').focus(); await page.keyboard.press('End'); await page.keyboard.press('Delete'); await taken(5, 'one less');
    await same('gif', 5, 0.5, -3, 1);
    await outOfEngine();
    assert.deepEqual([await latex('m1'), await latex('m2')], ['a=0', 's=0']);
  },
  async 'frames by hand, larger than the window; until stopped; cancelled'() {
    const called = await page.evaluate(() => { const was = document.title; document.title = 'Ball: 1/2 | Desmos'; return was; });
    // slowly: without a graphics card such a large frame takes a second, and the point shall be on both
    await inEngine(moving(true, 1000));
    await engine().getByRole('button', { name: 'Video' }).click();
    assert.equal(await film('name').inputValue(), 'Ball 1 2', 'the title of the graph'); await page.evaluate(t => { document.title = t; }, called);
    await film('from').selectOption('hand'); await sized(2560, 1440);
    // the point as it is now is on it: the graph runs on between them
    await film('take').click(); await taken(1, 'the first'); await sleep(300);
    await film('take').click(); await taken(2, 'the second');
    assert.ok(await film('width').isDisabled(), 'all frames have one size');
    const zip = await saved('zip'), { readFileSync } = await import('node:fs'), files = unzip(readFileSync(zip.path)), names = Object.keys(files);
    assert.match(names.join(), /^(.+)-0001\.png,\1-0002\.png$/);
    const two = await Promise.all(names.map(n => decode(page, files[n], 'image/png')));
    assert.deepEqual([two[0].width, two[0].height], [2560, 1440]);
    const moved = (two[1].places[0][0] - two[0].places[0][0]) * 20; assert.ok(moved > 0.1, `the graph went on: ${moved}`);
    const one = await saved('png'); assert.match(one.name, /\.png$/); assert.deepEqual((await decode(page, one.path, 'image/png')).places, two[1].places, 'the chosen frame');
    await film('clear').click();
    // too large for H.264, not for WebGL without a graphics card: it says so and offers another
    await sized(8000, 5000); await film('take').click(); await taken(1, 'a very large one', 30000);
    await until(() => film('why').textContent(), /can’t write MP4/, 'no MP4 in this size'); assert.ok(await film('kind').locator('option[value=mp4]').isDisabled()); assert.notEqual(await film('kind').inputValue(), 'mp4');
    await film('clear').click();
    // the ticker, until it is stopped
    await film('from').selectOption('ticks'); await sized(1280, 720);
    await film('take').click(); await until(() => film('note').textContent(), /^[2-9]\d frames/, 'frames are counted'); await film('take').click();
    const n = Number((await until(() => film('sum').textContent(), /^\d+ frames, .*1280 × 720/, 'stopped')).split(' ')[0]); assert.ok(n >= 20, `${n} frames`);
    await film('kind').selectOption('gif'); await film('fps').fill('30'); await film('fps').press('Tab');
    await film('save').click(); await film('stop').click(); await film('progress').waitFor({ state: 'hidden' });
    assert.ok(await film('file').isHidden(), 'nothing was written'); assert.ok(await film('save').isEnabled());
    // the graph is changed while frames are taken: it ends, what is there stays
    await film('clear').click(); await film('take').click(); await until(() => film('note').textContent(), /frames/, 'frames again');
    await write('num z = 4\n'); await until(() => film('note').textContent(), /ended.*taken/, 'why it ended');
    await until(sync, /1 item in the engine/, 'the changed graph');
    await outOfEngine();
  },
  async 'what the graph costs'() {
    await inEngine(moving(true));
    const open = engine().getByRole('button', { name: 'Performance' }), row = async name => (await engine().locator('#numbers tr', { hasText: name }).locator('td').first().textContent());
    await open.focus(); await page.keyboard.press('Enter'); await sleep(1500);
    assert.ok(Number(await row('Ticks a second')) > 10, 'it ticks'); assert.ok(Number(await row('Frames a second')) > 10, 'it draws');
    // the point (the action isn't kept)
    assert.equal(await row('Items'), '4'); assert.equal(await row('Worked out anew'), '2'); assert.ok(Number(await row('Vertices')) > 50);
    assert.match(await engine().locator('#numbers-cost').textContent(), /ms a frame/);
    await picture('numbers light');
    await page.keyboard.press('Escape'); assert.ok(await engine().locator('#numbers').isHidden());
    assert.equal(await engine().evaluate(() => document.activeElement.id), 'numbers-button', 'the focus goes back');
    await f.locator('#look').click(); await until(() => engine().locator('html').getAttribute('data-look'), 'dark', 'the look of the panels');
    await open.click(); await engine().getByRole('button', { name: 'Video' }).click(); await film('from').selectOption('hand'); await film('take').click(); await taken(1, 'a frame'); await sleep(1200); await picture('panels dark');
    await f.locator('#look').click();
    await outOfEngine();
  },
};

let failed = 0;
try {
  await b.open(); await sleep(500);
  f = await b.editor();
  await until(sync, /0 items in Desmos/, 'an empty graph');
  for (const [name, work] of Object.entries(tests)) {
    if (!name.includes(only)) continue;
    const from = Date.now();
    try { await work(); console.log(`PASS ${name} (${((Date.now() - from) / 1000).toFixed(1)} s)`); }
    catch (e) { failed++; console.log(`FAIL ${name}: ${e.message.slice(0, 700)}`); await picture(`failed ${name}`.replace(/[^\w ]+/g, '')); await page.keyboard.press('Escape'); if (await page.locator('.hotplot-engine').count()) await button('Engine').click(); await b.open(); f = await b.editor(); }
  }
} catch (e) { failed++; console.log(`FAIL at the start: ${e.message}`); await picture('failed start'); }
// the browser says which pictures it refused, and says it again whenever a frame of the extension opens
b.log.splice(0, b.log.length, ...b.log.filter(l => !/https:\/\/(ours|closed)\.test\//.test(l)));
if (b.log.length) { failed++; console.log(`FAIL errors in the browser:\n${[...new Set(b.log)].join('\n').slice(0, 3000)}`); }
await b.close();
console.log(failed ? `${failed} FAILED` : 'ALL PASSED');
process.exit(failed ? 1 : 0);
