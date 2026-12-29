import assert from 'node:assert/strict';
import { test } from 'node:test';
import { apng, chunks, fileName, lasts, values, webp, zipOf } from '../src/engine/formats.ts';

const sum = (all: number[]) => all.reduce((n, a) => n + a, 0);
const quiet = () => {};

test('frames last as long together as they should', () => {
  assert.deepEqual(lasts(4, 30, 100), [3, 4, 3, 3]);
  assert.equal(sum(lasts(300, 30, 100)), 1000);
  assert.equal(sum(lasts(601, 59.94, 1000)), Math.round(601 / 59.94 * 1000));
  assert.deepEqual(lasts(3, 50, 100), [2, 2, 2]);
});

test('the title of a graph as a file', () => {
  assert.equal(fileName('Untitled Graph'), 'Untitled Graph');
  assert.equal(fileName(' a/b: "c"?\n'), 'a b c');
  assert.equal(fileName('...'), 'graph'); assert.equal(fileName(''), 'graph'); assert.equal(fileName('NUL'), 'NUL graph');
  assert.equal(fileName('Ünï 漢字'), 'Ünï 漢字');
  assert.equal(fileName('x'.repeat(300)).length, 100);
});

test('the values of a slider', () => {
  assert.deepEqual(values(0, 1, 0.25), [0, 0.25, 0.5, 0.75, 1]);
  assert.deepEqual(values(0, 0.3, 0.1), [0, 0.1, 0.2, 0.3]);
  assert.deepEqual(values(0, 1, 0.4), [0, 0.4, 0.8]);
  assert.deepEqual(values(2, 0, 1), [2, 1, 0]);
  assert.deepEqual(values(5, 5, 1), [5]);
  for (const [a, b, c] of [[0, 1, 0], [NaN, 1, 1], [0, Infinity, 1], [0, 1, 1e-9]] as const) assert.deepEqual(values(a, b, c), []);
});

// a PNG of 2 by 2 with two chunks of data, which needn't be real for this
const part = (name: string, ...data: number[]) => [0, 0, 0, data.length, ...[...name].map(c => c.charCodeAt(0)), ...data, 0, 0, 0, 0];
const png = (n: number, width = 2) => new Blob([Uint8Array.from([137, 80, 78, 71, 13, 10, 26, 10, ...part('IHDR', 0, 0, 0, width, 0, 0, 0, 2, 8, 6, 0, 0, 0), ...part('tEXt', 1), ...part('IDAT', n, n), ...part('IDAT', n), ...part('IEND')])]);
const read = async (b: Blob) => new Uint8Array(await b.arrayBuffer());

test('an animated PNG', async () => {
  const done: number[] = [], all = [...chunks(await read(await apng([png(7), png(8), png(9)], 29.97, k => done.push(k))))];
  assert.deepEqual(all.map(c => c[0]), ['IHDR', 'acTL', 'fcTL', 'IDAT', 'IDAT', 'fcTL', 'fdAT', 'fdAT', 'fcTL', 'fdAT', 'fdAT', 'IEND']);
  assert.deepEqual(done, [1, 2, 3]);
  const number = (d: Uint8Array, at = 0) => new DataView(d.buffer, d.byteOffset).getUint32(at);
  assert.equal(number(all[1]![1]), 3);
  assert.deepEqual(all.filter(c => /f.AT|fcTL/.test(c[0])).map(c => number(c[1])), [0, 1, 2, 3, 4, 5, 6], 'numbered through');
  const time = new DataView(all[2]![1].buffer, all[2]![1].byteOffset + 20);
  assert.deepEqual([time.getUint16(0), time.getUint16(2)], [100, 2997]);
  assert.deepEqual([...all[6]![1].subarray(4)], [8, 8]);
  await assert.rejects(apng([png(1), png(1, 3)], 30, quiet), /different/);
});

test('an animated WebP', async () => {
  const one = (n: number) => { const data = [...'VP8 '].map(c => c.charCodeAt(0)).concat([3, 0, 0, 0, n, n, n, 0]); return new Blob([Uint8Array.from([...'RIFF'].map(c => c.charCodeAt(0)).concat([4 + data.length, 0, 0, 0], [...'WEBP'].map(c => c.charCodeAt(0)), data))]); };
  const b = await read(await webp(2, k => Promise.resolve(one(k + 5)), 300, 200, 30, quiet)), v = new DataView(b.buffer), found: [string, number][] = [];
  assert.equal(v.getUint32(4, true), b.length - 8);
  for (let at = 12; at < b.length; at += 8 + v.getUint32(at + 4, true) + v.getUint32(at + 4, true) % 2) found.push([String.fromCharCode(...b.subarray(at, at + 4)), at + 8]);
  assert.deepEqual(found.map(f => f[0]), ['VP8X', 'ANIM', 'ANMF', 'ANMF']);
  const u24 = (at: number) => v.getUint16(at, true) + b[at + 2]! * 65536, frame = found[3]![1];
  assert.deepEqual([u24(found[0]![1] + 4), u24(found[0]![1] + 7)], [299, 199]);
  assert.deepEqual([u24(frame + 6), u24(frame + 9), u24(frame + 12)], [299, 199, 34]);
  assert.deepEqual([...b.subarray(frame + 24, frame + 28)], [6, 6, 6, 0]);
});

test('PNGs in a ZIP, in order', async () => {
  const b = Buffer.from(await read(await zipOf(Array.from({ length: 11 }, (_, k) => png(k)), 'ball', quiet))), text = b.toString('latin1');
  assert.deepEqual([...text.matchAll(/PK\x01\x02.{42}(ball-\d{4}\.png)/gs)].map(m => m[1]), Array.from({ length: 11 }, (_, k) => `ball-${String(k + 1).padStart(4, '0')}.png`));
});
