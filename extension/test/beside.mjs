// Beside DesModder, on the real desmos.com: ALSO=<folder of DesModder, unpacked> node test/beside.mjs
import assert from 'node:assert/strict';
import { sleep, start } from './browser.mjs';

if (!process.env.ALSO) { console.log('ALSO is not set: nothing tested'); process.exit(0); }
const b = await start({ width: 1440, height: 760 }), { page } = b;
let failed = 0;
const until = async (look, want, what) => {
  let now;
  for (let n = 0; n < 60; n++) { now = await look(); if (want instanceof RegExp ? want.test(now) : now === want) return; await sleep(100); }
  assert.fail(`${what}: ${JSON.stringify(now)}`);
};
const test = async (name, run) => { try { await run(); console.log('ok  ', name); } catch (e) { failed++; console.log('FAIL', name, '\n    ', e.message.split('\n')[0]); } };
const text = () => b.real().evaluate(() => window.hotplot.text());
const write = t => b.real().evaluate(t => window.hotplot.write(t), t);
const list = () => page.evaluate(() => JSON.stringify(Calc.getState().expressions.list.map(e => e.latex ?? e.text ?? '')));
const pins = () => page.evaluate(() => Calc.getState().expressions.list.find(e => e.id === 'dsm-metadata')?.text ?? 'none');
const PROGRAM = 'num size = 2\n    slider: 0 to 5\n\nnum twice = 2 * size\n';

await b.open('/calculator?lang=en');
await page.waitForFunction(() => window.DSM?.enabledPlugins);
const editor = await b.editor();
await write(PROGRAM); await until(list, /t_\{wice\}/, 'the program in the graph');
await page.evaluate(() => Calc.updateSettings({ expressionsCollapsed: false }));

await test('pins stay when the code changes, and are no code', async () => {
  await page.evaluate(() => DSM.enabledPlugins['pin-expressions'].pinExpression(Calc.getState().expressions.list[0].id));
  await until(pins, /"pinned":true/, 'the pin');
  await sleep(1000); assert.equal(await text(), PROGRAM);
  await write(`${PROGRAM}\nnum third = 3\n`); await until(list, /t_\{hird\}=3/, 'the new line');
  assert.match(await pins(), /"pinned":true/);
  await editor.locator('body').press('Control+Enter'); await sleep(1500); assert.match(await pins(), /"pinned":true/);
});

await test('pins stay through the engine', async () => {
  const engine = page.getByRole('button', { name: 'Engine', exact: true });
  await engine.click(); await until(() => editor.locator('#sync').textContent(), /in the engine/, 'the engine');
  await engine.click(); await until(() => engine.getAttribute('aria-pressed'), 'false', 'back'); await sleep(500);
  assert.match(await pins(), /"pinned":true/);
});

await test('replace all goes into the code', async () => {
  await write(PROGRAM); await until(async () => /t_\{hird\}/.test(await list()), false, 'the old program');
  await page.locator('.dcg-expressionitem .dcg-math-field').first().click(); await page.keyboard.press('Control+f'); await page.locator('.dsm-find-replace-expression-replace-bar').waitFor({ timeout: 5000 });
  const [find, put] = [page.locator('.dcg-expression-search-bar .dcg-math-field, .dsm-find-replace-search-bar-container .dcg-math-field').first(), page.locator('.dsm-find-replace-expression-replace-bar .dcg-math-field').first()];
  await find.click(); await page.keyboard.type('s_ize'); await page.keyboard.press('ArrowRight');
  await put.click(); await page.keyboard.type('b_ig'); await sleep(300);
  await page.locator('.dsm-find-replace-replace-all').click();
  await until(list, /b_\{ig\}=2.*2b_\{ig\}/, 'replaced in Desmos'); await until(text, /num big = 2[^]*twice = 2 \* big/, 'replaced in the code');
  await page.keyboard.press('Escape');
});

await test('one text mode at a time', async () => {
  await page.evaluate(() => DSM.isPluginEnabled('text-mode') || DSM.enablePlugin('text-mode'));
  const theirs = page.locator('.dsm-text-mode-toggle').first(), open = () => page.evaluate(() => [!!document.querySelector('.hotplot-code'), !!document.querySelector('.dsm-in-text-mode')].join());
  await page.evaluate(() => Calc.updateSettings({ expressionsCollapsed: false }));
  await theirs.click(); await until(open, 'false,true', 'theirs opened');
  assert.match(await page.locator('.hotplot-note').first().textContent(), /DesModder/);
  await page.getByRole('button', { name: 'Code', exact: true }).click(); await until(open, 'true,false', 'ours opened');
});

if (b.log.length) { failed++; console.log('FAIL', b.log.slice(0, 5)); }
await page.screenshot({ path: process.env.PICTURE ?? 'pictures/beside.png' }).catch(() => {});
await b.close();
console.log(failed ? `${failed} FAILED` : 'ALL PASSED');
process.exit(failed ? 1 : 0);
