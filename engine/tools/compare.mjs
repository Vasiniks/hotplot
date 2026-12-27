// The engine against what Desmos said (reference.mjs), formula by formula.
//   node compare.mjs graph.json reference.json [--size 1000x600] [--all]
//   node compare.mjs graph.json run.json --run      the values at every {"save": name} of a run (record.mjs), after playing the same
// First as it is. Then again with Desmos's values in the definitions that draw random numbers themselves: Desmos doesn't say how it
// draws, but everything computed FROM the draws must be the same again. Ends with an error if anything else differs.
import fs from 'fs';
import path from 'path';
import { execFileSync } from 'child_process';
import { fileURLToPath } from 'url';

const args = process.argv.slice(2);
const at = args.indexOf('--size'), size = at < 0 ? '1000x600' : args.splice(at, 2)[1];
const flag = name => { const i = args.indexOf(name); return i >= 0 && !!args.splice(i, 1); };
const all = flag('--all'), run = flag('--run');
const [graph, reference] = args;
const exe = path.join(path.dirname(fileURLToPath(import.meta.url)), '../target/release/hotplot-engine' + (process.platform === 'win32' ? '.exe' : ''));
// inside, Desmos writes S_core for S_{core}, phi_a for \phi_{a}
const plain = n => n.includes(' ') || n === 'ticker' ? n : n.replace(/^([A-Za-z]+)(?:_([A-Za-z0-9]+))?$/, (_, a, b) => (a.length > 1 ? '\\' : '') + a + (b ? `_{${b}}` : ''));
const renamed = o => Object.fromEntries(Object.entries(o).map(([k, v]) => [plain(k), v]));
let theirs = {};
const read = file => { theirs = renamed(JSON.parse(fs.readFileSync(file, 'utf8'))); for (const t of Object.values(theirs)) if (t.type === 5) t.value = renamed(t.value); };
const NEAR = 1e-9, NOTHING = 1e-12;      // relative; and what is left where two like numbers are subtracted

function engine(set) {
  const out = reference.replace(/\.json$/, '') + '.engine.json', given = out.replace('.engine.', '.given.');
  fs.writeFileSync(given, JSON.stringify(set));
  execFileSync(exe, ['values', graph, '--partly', '--size', size, '--json', out, '--set', given], { stdio: ['ignore', 'ignore', 'pipe'], maxBuffer: 1 << 28 });
  return JSON.parse(fs.readFileSync(out, 'utf8'));
}

const num = v => v === 'nan' ? NaN : v === 'inf' ? Infinity : v === '-inf' ? -Infinity : v;
let worst = 0, numbers = 0, notExact = 0, noise = 0;
/** where two values differ, or null */
function differs(a, b, where = '') {
  if (Array.isArray(a) || Array.isArray(b)) {
    if (!Array.isArray(a) || !Array.isArray(b)) return `${where}: a list and a single value`;
    if (a.length !== b.length) return `${where}: ${a.length} elements, Desmos ${b.length}`;
    for (let i = 0; i < a.length; i++) { const d = differs(a[i], b[i], `${where}[${i + 1}]`); if (d) return d; }
    return null;
  }
  const x = num(a), y = num(b);
  numbers++;
  if (Object.is(x, y) || x === y) return null;
  const off = Math.abs(x - y) / Math.max(Math.abs(x), Math.abs(y));
  if (off <= NEAR) { worst = Math.max(worst, off); notExact++; return null; }
  if (Math.abs(x) < NOTHING && Math.abs(y) < NOTHING) { noise++; notExact++; return null; }
  return `${where} ${a}, Desmos ${b}`;
}
let drawing = [];
let given = null;
function verdict(name, o, t) {
  if (!o) return 'missing';
  if ('error' in o || 'error' in t) return 'error' in o && 'error' in t ? null : 'error' in o ? `error here (${o.error}), Desmos has ${JSON.stringify(t.value ?? t.none).slice(0, 80)}` : `Desmos has an error (${t.error}), here ${JSON.stringify(o.value).slice(0, 80)}`;
  if (o.type !== t.type) return `kind ${o.type}, Desmos ${t.type}`;
  if (t.type !== 5) return differs(o.value, t.value);
  if (o.random && given) {
    // an action that draws: the same names, each with the same kind of value and as many elements; which ones differ is told
    const names = Object.keys(t.value), other = Object.keys(o.value).filter(k => !(k in t.value)), not = names.filter(k => !(k in o.value));
    if (other.length || not.length) return `sets ${other}, Desmos ${not}`;
    const off = names.filter(k => differs(o.value[k], t.value[k].value));
    const shape = off.find(k => /elements|single/.test(differs(o.value[k], t.value[k].value)));
    if (shape) return `sets ${differs(o.value[shape], t.value[shape].value, shape)}`;
    if (off.length) drawing.push(`${name}: ${off.length} of the ${names.length} names it sets get drawn values: ${off.join(', ')}`);
    return null;
  }
  for (const k of new Set([...Object.keys(o.value), ...Object.keys(t.value)])) {
    if (!(k in o.value)) return `does not set ${k}`;
    if (!(k in t.value)) return `sets ${k}`;
    const d = differs(o.value[k], t.value[k].value, k);
    if (d) return 'sets ' + d;
  }
  return null;
}
function round(title, ours, skip) {
  worst = numbers = notExact = noise = 0;
  const bad = [], count = {};
  let same = 0, errors = 0;
  for (const [name, t] of Object.entries(theirs)) {
    if ('none' in t || skip(name, ours[name] || {})) continue;
    const why = verdict(name, ours[name], t);
    if (!why) { same++; if ('error' in t) errors++; continue; }
    bad.push([name, why, (ours[name] || {}).random || '']);
  }
  console.log(`${title}: ${same} the same (${errors} of them in error in both), ${bad.length} differ; ${numbers} numbers compared, ${numbers - notExact} to the last bit, the rest off by at most ${worst.toExponential(1)}${noise ? `, ${noise} times both below 1e-12` : ''}`);
  return { ours, bad };
}

function tell(wrong) {
  if (drawing.length) console.log(`  among the same, ${drawing.length} actions that draw (they can only agree in what they set, not to which numbers)${all ? ':' : ''}`);
  if (all) for (const x of drawing) console.log(`    ${x}`);
  console.log(wrong.length ? `  WRONG: ${wrong.length}` : '  nothing else differs');
  for (const [name, why] of wrong.slice(0, all ? 1e9 : 40)) console.log(`    ${name}: ${why}`);
  if (wrong.length) process.exitCode = 1;
}
if (run) {
  const base = reference.replace(/\.json$/, ''), out = base + '.engine.json';
  try { console.log(execFileSync(exe, ['play', graph, reference, '--partly', '--size', size, '--json', out], { stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 1 << 28 }).toString().trim()); }
  catch (e) { console.log(String(e.stdout).trim()); process.exitCode = 1; }
  given = {};                                                                // the run gave the engine Desmos's draws already
  for (const { save } of JSON.parse(fs.readFileSync(reference, 'utf8')).steps) {
    if (!save) continue;
    drawing = [];
    read(`${base}.${save}.json`);
    tell(round(save, JSON.parse(fs.readFileSync(`${base}.engine.${save}.json`, 'utf8')), () => false).bad);
  }
} else {
  read(reference);
  const index = { '\\index': { type: 1, value: 1 }, '\\dt': { type: 1, value: 16 } };
  const first = round('as it is', engine(index), () => false);
  const byChance = first.bad.filter(b => b[2]), not = first.bad.filter(b => !b[2]);
  console.log(`  of the differences: ${byChance.filter(b => b[2] === 'draws').length} draw random numbers themselves, ${byChance.filter(b => b[2] === 'below').length} are computed from such, ${not.length} have nothing to do with random`);
  given = { ...index };
  for (const [name, o] of Object.entries(first.ours)) {
    const t = theirs[name];
    if (o.random === 'draws' && !name.includes(' ') && name !== 'ticker' && t && t.type !== 5 && 'value' in t) given[name] = t;
  }
  drawing = [];
  tell(round(`with Desmos's values in the ${Object.keys(given).length - 2} definitions that draw`, engine(given), name => name in given).bad);
}
