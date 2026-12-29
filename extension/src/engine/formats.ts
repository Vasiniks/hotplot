// Files made of the pictures of a film without encoding them again: an animated PNG, an animated WebP, a ZIP. And how long each picture is shown.
import { crc, stored } from '../editor/zip.ts';

type Bytes = Uint8Array<ArrayBuffer>;
type Told = (done: number) => void;
const bytes = async (b: Blob): Promise<Bytes> => new Uint8Array(await b.arrayBuffer());

/** How long each picture lasts in whole units, so many of them to a second: rounded so that all together are as long as they should be */
export function lasts(count: number, fps: number, units: number): number[] {
  const at = (k: number) => Math.round(k * units / fps);
  return Array.from({ length: count }, (_, k) => at(k + 1) - at(k));
}

/** the title of a graph as the name of a file */
export function fileName(title: string): string {
  const name = title.replace(/[\u0000-\u001f\\/:*?"<>|]+/g, ' ').replace(/\s+/g, ' ').trim().replace(/^\.+|[. ]+$/g, '').slice(0, 100).trim();
  return !name || name === 'Desmos' ? 'graph' : /^(con|prn|aux|nul|com\d|lpt\d)$/i.test(name) ? `${name} graph` : name;
}

/** The values of a slider from one end to the other, the last one too if a step ends there. (engine/src/reel.rs does the same) */
export function values(from: number, to: number, by: number): number[] {
  const count = Math.abs((to - from) / by);
  if (!by || !Number.isFinite(count) || count > 1e6) return [];
  return Array.from({ length: Math.floor(count + 1e-9) + 1 }, (_, k) => Number((from + Math.sign(to - from) * Math.abs(by) * k).toFixed(12)));
}

export async function zipOf(pngs: Blob[], name: string, told: Told): Promise<Blob> {
  const files = [], wide = Math.max(4, String(pngs.length).length);
  for (const [k, data] of pngs.entries()) {
    files.push({ name: `${name}-${String(k + 1).padStart(wide, '0')}.png`, data, size: data.size, sum: crc(await bytes(data)) });
    told(k + 1);
  }
  return stored(files);
}

// ---- PNG: chunks of length (4 bytes, large end first), name, data, check sum

const u32 = (...all: number[]): Bytes => { const v = new DataView(new ArrayBuffer(4 * all.length)); all.forEach((n, i) => v.setUint32(4 * i, n)); return new Uint8Array(v.buffer); };
const text = (t: string) => Uint8Array.from(t, c => c.charCodeAt(0));
const joined = (...all: Uint8Array[]): Bytes => { const out = new Uint8Array(all.reduce((n, a) => n + a.length, 0)); let at = 0; for (const a of all) { out.set(a, at); at += a.length; } return out; };
const chunk = (name: string, ...data: Uint8Array[]) => { const type = text(name); return joined(u32(data.reduce((n, d) => n + d.length, 0)), type, ...data, u32(crc(type, ...data))); };

export function* chunks(png: Uint8Array): Generator<[string, Uint8Array]> {
  const v = new DataView(png.buffer, png.byteOffset, png.length);
  for (let at = 8; at + 12 <= png.length;) {
    const size = v.getUint32(at);
    yield [String.fromCharCode(...png.subarray(at + 4, at + 8)), png.subarray(at + 8, at + 8 + size)];
    at += 12 + size;
  }
}

/** the compressed pixels of each picture go into the file as they are */
export async function apng(pngs: Blob[], fps: number, told: Told): Promise<Blob> {
  const out: Blob[] = [];
  let head: Uint8Array | null = null, turn = 0;
  for (const [k, png] of pngs.entries()) {
    const all = [...chunks(await bytes(png))], first = all.find(c => c[0] === 'IHDR')![1], data = all.filter(c => c[0] === 'IDAT').map(c => c[1]);
    if (!head) { head = first; out.push(new Blob([Uint8Array.of(137, 80, 78, 71, 13, 10, 26, 10), chunk('IHDR', head), chunk('acTL', u32(pngs.length, 0))])); }
    if (first.some((b, i) => b !== head![i])) throw new Error('The pictures are of different kinds.');
    // no offset; so many hundredths of a frame to a second; it takes the place of all before it
    const v = new DataView(new ArrayBuffer(6));
    v.setUint16(0, 100); v.setUint16(2, Math.round(fps * 100));
    const parts = [chunk('fcTL', u32(turn++), head.subarray(0, 8), u32(0, 0), new Uint8Array(v.buffer))];
    for (const d of data) parts.push(k ? chunk('fdAT', u32(turn++), d) : chunk('IDAT', d));
    out.push(new Blob(parts));
    told(k + 1);
  }
  return new Blob([...out, chunk('IEND')], { type: 'image/apng' });
}

// ---- WebP: chunks of name, length (small end first), data, filled up to an even length

const small = (size: number, n: number) => Uint8Array.from({ length: size }, (_, i) => Math.floor(n / 256 ** i) & 255);
const riff = (name: string, ...data: Uint8Array[]) => { const size = data.reduce((n, d) => n + d.length, 0); return joined(text(name), small(4, size), ...data, new Uint8Array(size % 2)); };

/** the picture inside a WebP that holds one: its chunks "ALPH", "VP8 ", "VP8L" */
function inside(webp: Uint8Array): Uint8Array[] {
  const v = new DataView(webp.buffer, webp.byteOffset, webp.length), out = [];
  for (let at = 12; at + 8 <= webp.length;) {
    const name = String.fromCharCode(...webp.subarray(at, at + 4)), size = v.getUint32(at + 4, true), end = at + 8 + size;
    if (['ALPH', 'VP8 ', 'VP8L'].includes(name)) out.push(riff(name, webp.subarray(at + 8, end)));
    at = end + size % 2;
  }
  return out;
}

/** `picture(k)`: the k-th as a WebP of its own */
export async function webp(count: number, picture: (k: number) => Promise<Blob>, width: number, height: number, fps: number, told: Told): Promise<Blob> {
  const size = [small(3, width - 1), small(3, height - 1)], times = lasts(count, fps, 1000), out: Blob[] = [];
  let length = 4;
  const add = (b: Bytes) => { out.push(new Blob([b])); length += b.length; };
  add(riff('VP8X', Uint8Array.of(2, 0, 0, 0), ...size));
  add(riff('ANIM', new Uint8Array(6)));
  for (let k = 0; k < count; k++) {
    // no offset; not mixed with what was there
    add(riff('ANMF', new Uint8Array(6), ...size, small(3, times[k]!), Uint8Array.of(2), ...inside(await bytes(await picture(k)))));
    told(k + 1);
  }
  return new Blob([text('RIFF'), small(4, length), text('WEBP'), ...out], { type: 'image/webp' });
}
