// The whole calculator of Desmos, worked by the same script as the engine's window: pictures, places and the state to lay beside each other.
//   node window.mjs graph.json script.json out [--size 1200x800] [--scale 1.25]
// Steps as in docs/engine.md ("the window"), and for looking only: {"tree": "css"} writes places and looks of what is there, {"eval": "js"}.
// Every {"picture": "name"} writes out/name.png, every {"state": "name"} out/name.json, {"tree": .., "name": ..} out/name.txt.
import fs from 'fs';
import { start, READ } from './desmos.mjs';

/** what an element looks like, in one line: place, own words, and all that differs from plain */
export const TREE = String.raw`
window.tree = (css, all) => {
  const out = [], r1 = x => Math.round(x * 100) / 100;
  const skip = e => e.matches('svg, canvas, .dcg-mq-root-block');
  const plain = { 'background-color': 'rgba(0, 0, 0, 0)', 'background-image': 'none', 'border-radius': '0px', 'box-shadow': 'none', opacity: '1', transform: 'none', 'text-decoration-line': 'none', 'font-weight': '400', filter: 'none', transition: 'all' };
  const walk = (e, d) => {
    if (!(e instanceof Element)) return;
    const c = getComputedStyle(e), r = e.getBoundingClientRect();
    if (e.matches('.dcg-mq-textarea, script, style') || c.display === 'none' || c.visibility === 'hidden' && !all) return;
    const words = [...e.childNodes].filter(n => n.nodeType === 3).map(n => n.data.trim()).filter(Boolean).join(' ');
    const line = ['  '.repeat(d) + e.tagName.toLowerCase() + '.' + String(e.className.baseVal ?? e.className).replaceAll('dcg-', '').trim().replace(/\s+/g, '.'), [r.x, r.y, r.width, r.height].map(r1).join(',')];
    const name = e.getAttribute('aria-label'); if (name) line.push('<' + name + '>');
    if (words) line.push(JSON.stringify(words));
    if (words || /icon-/.test(e.className) || e.matches('.dcg-mq-math-mode, input, textarea')) line.push(c.fontSize + ' ' + c.color + ' ' + c.fontFamily.slice(0, 18) + ' lh' + c.lineHeight);
    for (const [k, v] of Object.entries(plain)) { const x = c.getPropertyValue(k); if (x !== v && !(k === 'transition' && /^all 0s|^all$|^none/.test(x))) line.push(k.replace('background-', 'bg-') + ':' + x.slice(0, 160)); }
    const edges = ['top', 'right', 'bottom', 'left'].map(s => parseFloat(c.getPropertyValue('border-' + s + '-width')) ? c.getPropertyValue('border-' + s + '-width') + ' ' + c.getPropertyValue('border-' + s + '-color') : '');
    if (new Set(edges).size === 1) edges[0] && line.push('border:' + edges[0]); else edges.forEach((e, i) => e && line.push('b' + 'trbl'[i] + ':' + e));
    for (const p of ['::before', '::after']) { const q = getComputedStyle(e, p); if (q.content !== 'none' && q.content !== 'normal') line.push(p + ' ' + [q.content.length < 4 ? 'U+' + (q.content.charCodeAt(1) || 0).toString(16) : q.content.slice(0, 40), q.left, q.top, q.width, q.height, q.backgroundColor, q.borderTopColor, q.fontSize, q.color].join('/')); }
    if (c.cursor !== 'auto') line.push('cur:' + c.cursor);
    if (e.matches('.dcg-typeset-math, .dcg-mq-container, .dcg-mathquill-wrapper, .dcg-tooltip-hit-area-container') && line.length < 3 + !!name) d--; else
    out.push(line.join(' | ').replaceAll('rgba(0, 0, 0, 0)', 'none').replace(/dcg-icons[-0-9]*/g, 'icons').replaceAll('/auto/auto/auto/auto/none', '').replace('Symbola, "Times Ne', 'Sym').replace('arial, sans-serif', 'ar').replace(/rgb\((\d+), (\d+), (\d+)\)/g, '$1,$2,$3').replace(/rgba\((\d+), (\d+), (\d+), /g, 'a($1,$2,$3,'));
    if (!skip(e)) for (const k of e.children) walk(k, d + 1);
  };
  if (css === 'popover') css = '.dcg-popover-with-anchor__popover, .dcg-popover-interior, .dcg-settings-container';
  [...document.querySelectorAll(css)].filter(e => !e.parentElement.closest(css)).forEach(e => walk(e, 0));
  return out.join('\n');
};
// a place by its name: what a reader of the screen would say, or the words on it
window.named = name => {
  const seen = e => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0 && r; };
  const all = [...document.querySelectorAll('.dcg-container [aria-label], .dcg-container [role], .dcg-container button, .dcg-container input, .dcg-container label, .dcg-container [ontap]')];
  const words = e => (e.innerText || '').trim().replace(/\s+/g, ' ');
  const e = all.find(e => e.getAttribute('aria-label') === name && seen(e)) || all.find(e => words(e) === name && seen(e)) || all.find(e => (e.getAttribute('aria-label') || '').startsWith(name) && seen(e));
  if (!e) return null;
  const r = e.getBoundingClientRect();
  return [r.x + r.width / 2, r.y + r.height / 2];
};`;

export async function open({ width, height, scale, real }) {
  const d = await start({ width, height, scale, real, options: { keypad: true, expressions: true, settingsMenu: true, zoomButtons: true, authorFeatures: false, border: false } });
  await d.page.evaluate(READ + TREE);
  await d.page.evaluate(() => { window.copied = ''; });
  return d;
}
const KEYS = { ctrl: 'Control', esc: 'Escape', left: 'ArrowLeft', right: 'ArrowRight', up: 'ArrowUp', down: 'ArrowDown', back: 'Backspace', space: 'Space', pageup: 'PageUp', pagedown: 'PageDown' };
const key = k => k.split('+').map((p, i, a) => KEYS[p.toLowerCase()] || (p.length > 1 ? p[0].toUpperCase() + p.slice(1) : p)).join('+');

export async function steps(d, script, out) {
  const p = d.page, m = p.mouse, answers = [];
  const place = async t => { if (Array.isArray(t)) return t; const at = await p.evaluate(n => named(n), t); if (!at) throw new Error(`nothing is called ${t}`); return at; };
  for (const s of script) {
    if (s.press !== undefined) { const [x, y] = await place(s.press); await m.move(x, y); if (s.shift) await p.keyboard.down('Shift'); await m.click(x, y, { clickCount: s.times || 1, button: s.button || 'left' }); if (s.shift) await p.keyboard.up('Shift'); }
    else if (s.hold !== undefined) { const [x, y] = await place(s.hold); await m.move(x, y); await m.down(); await p.waitForTimeout(s.for || 1000); await m.up(); }
    else if (s.move !== undefined) { const [x, y] = await place(s.move); await m.move(x, y); }
    else if (s.mouse) { const from = await place(s.mouse[0]); await m.move(...from); await m.down(); for (const q of s.mouse.slice(1)) { await m.move(...await place(q), { steps: s.steps || 4 }); if (s.slow) await p.waitForTimeout(s.slow); } if (!s.held) await m.up(); }
    else if (s.up) await m.up();
    else if (s.key) for (let i = 0; i < (s.times || 1); i++) await p.keyboard.press(key(s.key));
    else if (s.type !== undefined) await p.keyboard.type(s.type);
    else if (s.paste !== undefined) await p.evaluate(t => { const e = new ClipboardEvent('paste', { clipboardData: new DataTransfer(), bubbles: true, cancelable: true }); e.clipboardData.setData('text/plain', t); document.activeElement.dispatchEvent(e); }, s.paste);
    else if (s.wheel) { await m.move(s.wheel[0], s.wheel[1]); await m.wheel(0, -100 * (s.wheel[2] ?? 1)); }
    else if (s.size) await p.setViewportSize({ width: s.size[0], height: s.size[1] });
    else if (s.wait) await p.waitForTimeout(s.wait);
    else if (s.picture) { await p.waitForTimeout(s.after ?? 400); await p.screenshot({ path: `${out}/${s.picture}.png`, ...(s.clip ? { clip: { x: s.clip[0], y: s.clip[1], width: s.clip[2], height: s.clip[3] } } : {}) }); }
    else if (s.state) { await p.evaluate(() => settled()); fs.writeFileSync(`${out}/${s.state}.json`, JSON.stringify(await p.evaluate(() => Calc.getState()), null, 1)); }
    else if (s.tree) { const t = await p.evaluate(([c, a]) => tree(c, a), [s.tree, !!s.all]); s.name ? fs.writeFileSync(`${out}/${s.name}.txt`, t) : console.log(t); }
    else if (s.eval) { const r = await p.evaluate(s.eval); answers.push(r); if (!s.quiet) console.log(typeof r === 'string' ? r : JSON.stringify(r)); }
    if (!s.wait) await p.waitForTimeout(s.after ?? 60);
  }
  return answers;
}

if (process.argv[1] && import.meta.url.endsWith(process.argv[1].replaceAll('\\', '/').split('/').pop())) {
  const args = process.argv.slice(2), option = (n, or) => { const i = args.indexOf(n); return i < 0 ? or : args.splice(i, 2)[1]; };
  const [width, height] = option('--size', '1200x800').split('x').map(Number), scale = Number(option('--scale', 1));
  const [file, script, out] = args;
  fs.mkdirSync(out, { recursive: true });
  const d = await open({ width, height, scale });
  try {
    if (file !== '-') await d.page.evaluate(async s => { Calc.setState(s); await settled(); }, JSON.parse(fs.readFileSync(file, 'utf8')));
    await d.page.waitForTimeout(500);
    await steps(d, JSON.parse(fs.readFileSync(script, 'utf8')), out);
    if (d.log.length) console.log('page errors:', d.log.slice(0, 5));
  } finally { await d.close(); }
}
