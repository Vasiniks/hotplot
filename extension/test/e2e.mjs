// The extension on the real desmos.com: node test/e2e.mjs [folder for pictures]    ONLY=words of a test's name
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { sleep, start } from './browser.mjs';

const pictures = process.argv[2] ?? '', only = process.env.ONLY ?? '';
if (pictures) mkdirSync(pictures, { recursive: true });
const b = await start(), { page } = b;
let f;
const picture = async name => { if (pictures) await page.screenshot({ path: join(pictures, `${name}.png`) }); };
const until = async (look, want, what) => {
  let got;
  for (const end = Date.now() + 8000; Date.now() < end; await sleep(80)) { got = await look(); if (want instanceof RegExp ? want.test(got) : got === want) return got; }
  assert.fail(`${what}: ${JSON.stringify(got)} instead of ${want}`);
};
const sync = () => f.locator('#sync').textContent();
const latex = id => page.evaluate(id => Calc.getState().expressions.list.find(e => e.id === id)?.latex ?? null, id);
const text = () => b.real().evaluate(() => window.hotplot.text());
const button = name => page.getByRole('button', { name, exact: true });
const write = async t => { await b.real().evaluate(t => window.hotplot.write(t), t); };
const put = async (line, column) => { await b.real().evaluate(([l, c]) => window.hotplot.put(l, c), [line, column]); };
const engine = () => page.frames().find(x => /engine\.html$/.test(x.url()));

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
    catch (e) { failed++; console.log(`FAIL ${name}: ${e.message.slice(0, 700)}`); await picture(`failed ${name}`); await page.keyboard.press('Escape'); if (await page.locator('.hotplot-engine').count()) await button('Engine').click(); }
  }
} catch (e) { failed++; console.log(`FAIL at the start: ${e.message}`); await picture('failed start'); }
if (b.log.length) { failed++; console.log(`FAIL errors in the browser:\n${[...new Set(b.log)].join('\n').slice(0, 3000)}`); }
await b.close();
console.log(failed ? `${failed} FAILED` : 'ALL PASSED');
process.exit(failed ? 1 : 0);
