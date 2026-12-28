// The keypad of Desmos on the screen: writes tests/keypad.json. Run: node keypad.mjs [folder for pictures]
// For the pages main, ABC, ABC with shift, and the list of functions: every button's box (beside the upper left corner of the keys, or of the list),
// its look, what stands on it, and what the field (as in keys.mjs) holds after it was pressed at `ab▌c` and with `b` chosen.
// Two buttons are called alike twice (cdf as pdf, sech as csch): what they type was taken by hand.
import { start } from './desmos.mjs';
import { helpers } from './field.mjs';
import fs from 'fs';

const d = await start({ width: 1280, height: 800, options: { keypad: true, expressions: true, settingsMenu: true, zoomButtons: true } });
await d.page.evaluate(helpers);
await d.page.evaluate(() => {
  const all = () => [...document.querySelectorAll('.dcg-keypad-btn')].filter(e => e.getBoundingClientRect().width);
  window.spot = async label => {
    const e = [...all(), ...document.querySelectorAll('.dcg-show-keypad, .dcg-hide-keypad')].find(e => e.getAttribute('aria-label') === label);
    if (!e) return null;
    e.scrollIntoView({ block: 'nearest' });
    await new Promise(r => requestAnimationFrame(() => setTimeout(r, 0)));
    const r = e.getBoundingClientRect();
    return [r.left + r.width / 2, r.top + r.height / 2];
  };
  const shown = e => {
    let o = '';
    for (const n of e.childNodes) {
      if (n.nodeType === 3) o += n.data;
      else if (!/mathspeak/.test(n.className?.baseVal ?? n.className)) o += /dcg-icon-/.test(n.className) ? n.className.match(/dcg-icon-([a-z-]+)/)[0] : shown(n);
    }
    return o.replace(/\u200b/g, '').trim();
  };
  window.page = list => {
    const from = document.querySelector(list ? '.dcg-functions-popover' : '.dcg-basic-keypad').getBoundingClientRect(), box = e => { const r = e.getBoundingClientRect(); return [r.left - from.left, r.top - from.top, r.width, r.height].map(v => +v.toFixed(2)); };
    const inside = e => !!e.closest('.dcg-functions-popover') === list;
    return {
      size: [from.width, from.height],
      heads: list ? [...document.querySelectorAll('.dcg-functions-popover .dcg-section-heading')].map(e => [box(e), e.textContent]) : [],
      buttons: all().filter(inside).map(e => { const c = e.querySelector('.dcg-keypad-btn-content') || e, m = e.querySelector('.dcg-mq-math-mode'), s = getComputedStyle(m || e.querySelector('i') || c); return { box: box(e), look: (e.className.match(/dcg-btn-[a-z-]+/) || [''])[0].slice(8), name: e.getAttribute('aria-label'), shown: shown(c), size: parseFloat(s.fontSize), maths: !!m, words: m ? box(m) : box(c) }; }),
    };
  };
});
while (!await d.page.evaluate(() => begin('')));
const press = async label => { const p = await d.page.evaluate(l => spot(l), label); if (!p) return false; await d.page.mouse.click(...p); await d.page.waitForTimeout(30); return true; };
const settle = () => d.page.waitForTimeout(400);
const folder = process.argv[2], look = async name => { await d.page.mouse.move(700, 300); await settle(); if (folder) await d.page.screenshot({ path: `${folder}/${name}.png` }); };
await look('closed'); await press('Show Keypad'); await settle();

const open = { main: [], letters: ['Toggle Letters'], capitals: ['Toggle Letters', 'Shift'], functions: ['Functions'] }, out = {};
// back to the first page
const back = async () => { if (await d.page.evaluate(() => !!document.querySelector('.dcg-functions-popover'))) { await press('Functions'); await settle(); } if (!await d.page.evaluate(() => spot('Pi'))) await press('Toggle Numbers'); };
const go = async name => { await back(); for (const l of open[name]) { if (!await press(l)) throw new Error(`no ${l}`); } if (name === 'functions') await settle(); };
for (const name of Object.keys(open)) {
  await go(name);
  await look(name);
  const p = out[name] = await d.page.evaluate(l => page(l), name === 'functions');
  for (const b of p.buttons) {
    if (/Toggle|Functions|^Shift/.test(b.name)) continue;
    b.gives = [];
    for (const keys of [['ArrowLeft'], ['ArrowLeft', 'Shift+ArrowLeft']]) {
      await d.page.evaluate(() => begin('abc'));
      if (name !== 'main' && await d.page.evaluate(n => n === 'functions' ? !document.querySelector('.dcg-functions-popover') : !!document.querySelector('.dcg-keypad-btn[aria-label=Pi]') || (n === 'capitals') !== !!document.querySelector('.dcg-keypad-btn[aria-label=A]'), name)) await go(name);
      for (const k of keys) await d.page.keyboard.press(k);
      if (!await press(b.name)) { b.gives.push('no button'); continue; }
      const r = await d.page.evaluate(() => { const at = document.activeElement?.closest('[expr-id]')?.getAttribute('expr-id'); return at === '2' ? canon(field()) : 'away ' + at; });
      b.gives.push(r);
    }
    // where it leaves the keypad
    b.then = await d.page.evaluate(() => document.querySelector('.dcg-functions-popover') ? 'functions' : document.querySelector('.dcg-keypad-btn[aria-label=Pi]') ? 'main' : document.querySelector('.dcg-keypad-btn[aria-label=A]') ? 'capitals' : 'letters');
    if (b.then !== name) await go(name);
  }
}
await d.close();
fs.writeFileSync(new URL('../tests/keypad.json', import.meta.url), '{\n' + Object.entries(out).map(([n, p]) => `${JSON.stringify(n)}: { "size": ${JSON.stringify(p.size)}, "heads": ${JSON.stringify(p.heads)}, "buttons": [\n${p.buttons.map(b => JSON.stringify(b)).join(',\n')}\n] }`).join(',\n') + '\n}\n');
