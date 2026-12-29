// what the real Desmos plays: every oscillator and gain of the browser's audio is written down from outside
// node engine/tools/tones.mjs [picture.png]
import { start } from './desmos.mjs';
const d = await start({ width: 1000, height: 600, options: { expressions: true, settingsMenu: true, zoomButtons: true, keypad: true } }), { page } = d;
await page.evaluate(() => {
  window.heard = [];
  const say = (...a) => heard.push([Math.round(performance.now()), ...a]), n = new Map(), of = o => { if (!n.has(o)) n.set(o, n.size); return n.get(o); };
  const P = AudioParam.prototype;
  for (const k of ['setValueAtTime', 'linearRampToValueAtTime', 'exponentialRampToValueAtTime', 'setTargetAtTime', 'cancelScheduledValues', 'cancelAndHoldAtTime', 'setValueCurveAtTime']) { const f = P[k]; P[k] = function (...a) { say('param' + of(this), k, ...a.map(x => +(+x).toFixed(4))); return f.apply(this, a); }; }
  const v = Object.getOwnPropertyDescriptor(P, 'value'); Object.defineProperty(P, 'value', { ...v, set(x) { say('param' + of(this), 'value', x); v.set.call(this, x); } });
  for (const k of ['createOscillator', 'createGain', 'createDynamicsCompressor', 'createWaveShaper', 'createBiquadFilter', 'createConstantSource', 'createPeriodicWave', 'createBufferSource']) { const f = BaseAudioContext.prototype[k]; BaseAudioContext.prototype[k] = function (...a) { const o = f.apply(this, a); const ps = {}; for (const q of ['frequency', 'gain', 'detune', 'offset']) if (o[q]) ps[q] = 'param' + of(o[q]); say(k, 'node' + of(o), JSON.stringify(ps)); return o; }; }
  for (const k of ['start', 'stop']) { const f = AudioScheduledSourceNode.prototype[k]; AudioScheduledSourceNode.prototype[k] = function (...a) { say('node' + of(this), k, this.type, ...a); return f.apply(this, a); }; const g = OscillatorNode.prototype; }
  const c = AudioNode.prototype.connect; AudioNode.prototype.connect = function (...a) { say('node' + of(this), 'connect', a[0] === this.context.destination ? 'out' : 'node' + of(a[0])); return c.apply(this, a); };
  const dd = AudioNode.prototype.disconnect; AudioNode.prototype.disconnect = function (...a) { say('node' + of(this), 'disconnect'); return dd.apply(this, a); };
  for (const k of ['resume', 'suspend', 'close']) { const f = AudioContext.prototype[k]; AudioContext.prototype[k] = function (...a) { say('context', k); return f.apply(this, a); }; }
});
const heard = async what => { await page.waitForTimeout(500); const l = await page.evaluate(() => heard.splice(0)); console.log('##', what); for (const [, ...x] of l.slice(0, 40)) console.log('   ', x.join(' ')); };
const set = async (what, list) => { await page.evaluate(l => Calc.setExpressions(l), list); await heard(what); };
await set('shown tone 440', [{ id: 'g', latex: 'g=440' }, { id: 'v', latex: 'v=0.5' }, { id: 't', latex: '\\operatorname{tone}\\left(g,v\\right)' }]);
if (process.argv[2]) await page.screenshot({ path: process.argv[2] });
const mute = page.locator('.dcg-global-mute-button');
await mute.click(); await heard('the button');
console.log(await page.evaluate(() => [...document.querySelectorAll('.dcg-global-mute-button, .dcg-expressionitem .dcg-circular-icon-container')].map(e => e.className + ' | ' + e.getAttribute('aria-label') + ' | ' + JSON.stringify(e.getBoundingClientRect())).join('\n')));
if (process.argv[2]) await page.screenshot({ path: process.argv[2].replace('.png', '2.png') });
await set('g=550', [{ id: 'g', latex: 'g=550' }]);
await set('v=0.2', [{ id: 'v', latex: 'v=0.2' }]);
await set('v=3', [{ id: 'v', latex: 'v=3' }]);
await set('v=-1', [{ id: 'v', latex: 'v=-1' }]);
await set('v=0', [{ id: 'v', latex: 'v=0' }]);
await set('v=0.5, g=0', [{ id: 'v', latex: 'v=0.5' }, { id: 'g', latex: 'g=0' }]);
await set('g=-300', [{ id: 'g', latex: 'g=-300' }]);
await set('g=30000', [{ id: 'g', latex: 'g=30000' }]);
await set('g=440, hidden', [{ id: 'g', latex: 'g=440' }, { id: 't', hidden: true }]);
await set('a definition T', [{ id: 'T', latex: 'T=\\operatorname{tone}\\left(300\\right)' }]);
await set('T shown again', [{ id: 'T2', latex: 'T' }]);
await set('T2 undefined', [{ id: 'T2', latex: '\\left\\{g=1:T\\right\\}' }]);
await set('a list of three', [{ id: 'T2', latex: '\\operatorname{tone}\\left(\\left[200,300,400\\right]\\right)' }]);
await set('a list of two', [{ id: 'T2', latex: '\\operatorname{tone}\\left(\\left[200,350\\right]\\right)' }]);
await set('100 tones', [{ id: 'T2', latex: '\\operatorname{tone}\\left(\\left[101...200\\right]\\right)' }]);
await mute.click(); await heard('the button again');
await d.close?.(); process.exit(0);
