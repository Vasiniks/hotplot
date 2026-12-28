// Reads films again, with other code than what wrote them where there is some: pictures by the browser's own reader, videos by its decoder.
import { readFileSync } from 'node:fs';
import { build } from 'esbuild';

let reader = null;
const video = async () => reader ??= (await build({ stdin: { contents: "import { ALL_FORMATS, BlobSource, CanvasSink, Input } from 'mediabunny'; globalThis.readVideo = { ALL_FORMATS, BlobSource, CanvasSink, Input };", resolveDir: import.meta.dirname }, bundle: true, write: false, format: 'iife', logLevel: 'warning' })).outputFiles[0].text;

/** the files in a zip: names, and where they lie */
export function unzip(b) {
  let at = b.lastIndexOf(Buffer.from('PK\x05\x06', 'latin1')), n = b.readUInt16LE(at + 10);
  const out = {};
  for (at = b.readUInt32LE(at + 16); n--;) {
    const size = b.readUInt32LE(at + 20), name = b.toString('utf8', at + 46, at + 46 + b.readUInt16LE(at + 28)), from = b.readUInt32LE(at + 42);
    const data = from + 30 + b.readUInt16LE(from + 26) + b.readUInt16LE(from + 28);
    out[name] = b.subarray(data, data + size);
    at += 46 + b.readUInt16LE(at + 28) + b.readUInt16LE(at + 30) + b.readUInt16LE(at + 32);
  }
  return out;
}

/** { count, width, height, seconds, places }: for each frame where the middle of what is blue (#2d70b3) lies, in parts of the width and the height; null if there is none */
export async function decode(page, file, type) {
  const isVideo = type.startsWith('video/');
  if (isVideo && !(await page.evaluate(() => !!globalThis.readVideo))) await page.evaluate(await video());
  const got = await page.evaluate(async ({ data, type, isVideo }) => {
    const bytes = Uint8Array.from(atob(data), c => c.charCodeAt(0)), places = [];
    let width, height, seconds = 0;
    const look = image => {
      const w = image.displayWidth ?? image.width, h = image.displayHeight ?? image.height, g = new OffscreenCanvas(w, h).getContext('2d');
      [width, height] = [w, h];
      g.drawImage(image, 0, 0);
      const { data: p } = g.getImageData(0, 0, w, h);
      let n = 0, x = 0, y = 0;
      for (let i = 0; i < p.length; i += 4) if (Math.abs(p[i] - 45) < 30 && Math.abs(p[i + 1] - 112) < 30 && Math.abs(p[i + 2] - 179) < 30) { n++; x += i / 4 % w + 0.5; y += Math.floor(i / 4 / w) + 0.5; }
      places.push(n > 20 ? [x / n / w, y / n / h] : null);
    };
    if (isVideo) {
      const { ALL_FORMATS, BlobSource, CanvasSink, Input } = globalThis.readVideo;
      const input = new Input({ source: new BlobSource(new Blob([bytes])), formats: ALL_FORMATS }), track = await input.getPrimaryVideoTrack();
      seconds = await input.computeDuration();
      for await (const { canvas } of new CanvasSink(track).canvases()) look(canvas);
    } else {
      const d = new ImageDecoder({ data: bytes, type });
      await d.tracks.ready; await d.completed;
      for (let frameIndex = 0; frameIndex < d.tracks.selectedTrack.frameCount; frameIndex++) { const { image } = await d.decode({ frameIndex }); seconds += (image.duration ?? 0) / 1e6; look(image); image.close(); }
    }
    return { count: places.length, width, height, seconds, places };
  }, { data: Buffer.from(typeof file === 'string' ? readFileSync(file) : file).toString('base64'), type, isVideo });
  // the browser cuts the time of each frame of a PNG to whole milliseconds: what the file itself says
  if (type === 'image/png') got.seconds = delays(typeof file === 'string' ? readFileSync(file) : file);
  return got;
}

function delays(png) {
  let seconds = 0;
  for (let at = 8; at < png.length; at += 12 + png.readUInt32BE(at)) if (png.toString('latin1', at + 4, at + 8) === 'fcTL') seconds += png.readUInt16BE(at + 28) / png.readUInt16BE(at + 30);
  return seconds;
}
