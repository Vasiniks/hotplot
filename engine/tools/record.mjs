// A script played in the real Desmos, step by step, for the engine to play the same (hotplot-engine play graph.json run.json).
//   node record.mjs graph.json script.json run.json [--size 1000x600]
// The script: docs/engine.md. Its formulas ("until", "click") are worked out by Desmos; what is saved has only numbers. `dt` is what Desmos
// measured, whatever the script says. {"save": "name"} writes every value at that point to run.name.json and the graph to run.name.graph.json.
import fs from 'fs';
import path from 'path';
import { execFileSync } from 'child_process';
import { fileURLToPath } from 'url';
import { start, drive } from './desmos.mjs';
import { askAll, countOf, definitions } from './ask.mjs';

const args = process.argv.slice(2);
const option = (name, or) => { const i = args.indexOf(name); return i < 0 ? or : args.splice(i, 2)[1]; };
const [width, height] = option('--size', '1000x600').split('x').map(Number);
const [file, scriptFile, out] = args;
const state = JSON.parse(fs.readFileSync(file, 'utf8')), script = JSON.parse(fs.readFileSync(scriptFile, 'utf8'));
const exe = path.join(path.dirname(fileURLToPath(import.meta.url)), '../target/release/hotplot-engine' + (process.platform === 'win32' ? '.exe' : ''));
const draws = JSON.parse(execFileSync(exe, ['draws', file], { stdio: ['ignore', 'pipe', 'ignore'] }).toString());
const nameOf = e => ((e.latex || '').match(/^(?:\\ |\s)*((?:\\[A-Za-z]+|[A-Za-z])(?:_\{\w+\}|_\w)?)=/) || [])[1];
const drawing = state.expressions.list.filter(e => draws.includes(nameOf(e))).map(e => [nameOf(e), e.id]);
// any picture will do: what is clicked is its frame
const PIXEL = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');

const d = await start({ width, height });
const steps = [], saved = [];
try {
  await d.page.route(/^https?:(?!.*calculator\.js)/, r => r.fulfill({ body: PIXEL, contentType: 'image/png', headers: { 'access-control-allow-origin': '*' } }));
  const h = await drive(d);
  await h.load(state);
  await d.page.waitForTimeout(3000);
  let last = {};
  const drawn = async () => {
    const now = await d.page.evaluate(ids => { const a = Calc.expressionAnalysis; return ids.map(([name, id]) => [name, valueOf_(id, a)]); }, drawing), changed = {};
    for (const [name, v] of now) { const s = JSON.stringify(v); if ('value' in v && s !== last[name]) { last[name] = s; changed[name] = v; } }
    return changed;
  };
  const value = latex => d.page.evaluate(async latex => {
    Calc.setExpression({ id: 'qv', latex: `Q_{valuehere}=${latex}`, hidden: true });
    await settled();
    const v = valueOf_('qv');
    Calc.removeExpression({ id: 'qv' });
    if (!('value' in v)) throw new Error(`${latex}: ${JSON.stringify(v)}`);
    return v.value;
  }, latex);
  const run = { drawn: await drawn(), steps };
  const began = Date.now();
  for (const [at, step] of script.entries()) {
    if (process.env.STEPS) console.log(at, JSON.stringify(step).slice(0, 150), `${((Date.now() - began) / 1000).toFixed(0)} s`);
    if ('tick' in step) {
      const until = step.until && `\\left\\{${step.until}:1,0\\right\\}`, most = step.times ?? step.most ?? (until || step.for ? 10000 : 1);
      let k = 0, passed = 0;
      for (; k < most && !(step.for && passed >= step.for) && !(until && await value(until) === 1); k++) {
        const { dt, writes } = await h.tick();
        passed += dt;
        if (dt == null) break;                                                  // a graph without a ticker
        steps.push({ tick: dt, writes, drawn: await drawn() });
      }
      if (until && k === most && await value(until) !== 1) { console.log(`step ${at}: after ${most} ticks still not ${step.until}: the script ends here`); break; }
    } else if ('click' in step) {
      const p = Array.isArray(step.click) ? step.click : await value(step.click);
      const { at: click, ...rest } = await h.click(...p);
      steps.push({ click, ...rest, drawn: await drawn() });
    } else if ('set' in step) {
      await h.set(step.set);
      steps.push({ set: step.set, drawn: await drawn() });
    } else if ('save' in step) {
      const now = await d.page.evaluate(() => Calc.getState());
      now.expressions.list = now.expressions.list.filter(e => e.id !== 'dtseenhere');
      now.expressions.ticker = state.expressions.ticker;
      saved.push([step.save, now, await definitions(d, now)]);
      steps.push({ save: step.save });
    } else if (!('scene' in step)) throw new Error(`step ${at}: ${JSON.stringify(step)} is no step`);
  }
  fs.writeFileSync(out, JSON.stringify(run));
  // the definitions are as they were in the run; a picture's parts, and what clicks would do, are asked of the graph as it was then
  for (const [save, now, live] of saved) {
    const values = { ...await askAll(d, now), ...live }, name = out.replace(/\.json$/, '') + '.' + save;
    fs.writeFileSync(`${name}.json`, JSON.stringify(values));
    fs.writeFileSync(`${name}.graph.json`, JSON.stringify(now));
    console.log(`${save}: ${countOf(values)}`);
  }
  const n = k => steps.filter(s => k in s).length;
  console.log(`${n('tick')} ticks, ${n('click')} clicks (${steps.filter(s => s.hit).length} landed), ${n('set')} times variables set, ${steps.reduce((n, s) => n + Object.keys(s.writes || {}).length, 0)} values written`);
  if (d.log.length) console.log(d.log.slice(0, 5).join('\n'));
} finally { await d.close(); }
