// Makes a notebook on the real page with its own keys and menus and writes what it is made of: node tools/notebook.mjs tests/notebook.json [picture folder]
import fs from 'fs';
import { open, sleep } from './pages.mjs';

const [file, pictures] = process.argv.slice(2), p = await open('notebook'), { page } = p, keys = page.keyboard, out = {};
page.setDefaultTimeout(5000);
const state = () => page.evaluate(() => Notebook.getState());
const empty = async () => {
  await page.evaluate(() => Notebook.setState({ version: 1, cells: {}, doc: { type: 'doc', content: [{ type: 'row', content: [{ type: 'column', content: [{ type: 'paragraph', attrs: { alignment: 'left', format: 'p' } }] }] }] } }));
  await sleep(300); await page.mouse.click(700, 151); await sleep(200);
};
const insert = async what => { await keys.type('\\' + what); await sleep(500); await keys.press('Enter'); await sleep(1200); };
const keep = async name => { out[name] = await state(); if (pictures) await page.screenshot({ path: `${pictures}/nb2-${name}.png` }); };
const tip = async name => page.evaluate(n => { const b = [...document.querySelectorAll('button, [role=button]')].find(b => (b.getAttribute('aria-label') || b.title || '').toLowerCase().includes(n)); if (b) b.click(); return !!b; }, name);
try {
  console.log(await page.evaluate(() => [...document.querySelectorAll('button, [role=button]')].filter(b => b.offsetParent).map(b => b.getAttribute('aria-label') || b.title || b.innerText).join(' | ')));
  console.log(await page.evaluate(() => Object.keys(Notebook).concat(Object.getOwnPropertyNames(Object.getPrototypeOf(Notebook))).join(' ')));
  await empty(); await keys.type('plain '); await keys.press('Control+b'); await keys.type('bold '); await keys.press('Control+i'); await keys.type('both'); await keys.press('Control+b'); await keys.press('Control+i'); await keys.press('Enter');
  await keys.type('- one'); await keys.press('Enter'); await keys.type('two'); await keep('text');
  await empty(); await keys.type('# big'); await keys.press('Enter'); await keys.type('formula `x^2` here'); await keep('formula');
  // an expression that a graph below reads
  await empty(); await insert('expression'); await keys.type('a=3'); await sleep(500); await keep('expression');
  await keys.press('Escape'); await keys.press('ArrowDown'); await keys.press('Enter'); await insert('graph'); await sleep(1500); await keep('graph');
  await keys.type('y=ax'); await sleep(800); await keep('graphReads');
  for (const what of ['3d', 'geometry']) { await empty(); await insert(what); await sleep(1500); await keys.type('z=x'); await sleep(500); await keep(what); }
} finally {
  fs.writeFileSync(file, JSON.stringify(out, null, 1) + '\n'); console.log(p.log.slice(0, 3)); await p.close();
}
