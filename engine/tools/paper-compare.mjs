// The second half of paper.mjs: the engine's picture beside the one of Desmos.
import fs from 'fs';
import path from 'path';
import { execFile } from 'child_process';
import { readPng, writePng } from './png.mjs';

export async function compare(cases, folder, exe, stateOf, sizeOf) {
  const out = [], todo = cases.filter(c => fs.existsSync(path.join(folder, c.name + '.png')));
  const one = async c => {
    const at = n => path.join(folder, c.name + n), [w, h] = sizeOf(c);
    fs.writeFileSync(at('.json'), JSON.stringify(stateOf(c)));
    const said = await new Promise(done => execFile(exe, ['shot', at('.json'), at('.engine.png'), '--partly', '--size', `${w}x${h}`, '--scale', String(c.scale || 1), '--options', JSON.stringify(c.options || {}), ...c.mouse ? ['--mouse', JSON.stringify(c.mouse)] : []], (e, _, err) => done(e ? 'FAILED ' + (err.trim() || e.message) : err.trim())));
    if (said.startsWith('FAILED')) return out.push([c.name, NaN, NaN, said]);
    const a = readPng(at('.png')), b = readPng(at('.engine.png'));
    if (a.width !== b.width || a.height !== b.height) return out.push([c.name, NaN, NaN, `${a.width}x${a.height} and ${b.width}x${b.height}`]);
    // side by side with the difference, dark where they differ
    const all = { width: a.width * 3, height: a.height, data: Buffer.alloc(a.width * a.height * 12, 255) };
    let sum = 0, far = 0;
    for (let i = 0; i < a.width * a.height; i++) {
      const y = Math.floor(i / a.width), x = i % a.width, d = [0, 1, 2].map(k => Math.abs(a.data[i * 4 + k] - b.data[i * 4 + k])), most = Math.max(...d);
      sum += d[0] + d[1] + d[2];
      if (most > 48) far++;
      for (let k = 0; k < 3; k++) {
        const row = y * all.width * 4;
        all.data[row + x * 4 + k] = a.data[i * 4 + k];
        all.data[row + (x + a.width) * 4 + k] = b.data[i * 4 + k];
        all.data[row + (x + a.width * 2) * 4 + k] = 255 - most;
      }
    }
    writePng(at('.both.png'), all);
    out.push([c.name, sum / 3 / (a.width * a.height), far / (a.width * a.height) * 100, said]);
  };
  await Promise.all([1, 2, 3, 4].map(async () => { while (todo.length) await one(todo.shift()); }));
  out.sort((a, b) => b[2] - a[2]);
  console.log('mean difference (of 255), pixels that differ by more than 48 (%)');
  for (const [name, mean, far, said] of out) console.log(`${name.padEnd(16)} ${mean.toFixed(3).padStart(7)} ${far.toFixed(3).padStart(7)}  ${(said || '').split('\n').join('; ').slice(0, 160)}`);
}
