// Writes a film into a file, away from the page: it is started for one file and ended when that is there, or not wanted any more.
import { applyPalette, GIFEncoder, quantize } from 'gifenc';
import { BufferTarget, canEncodeVideo, Mp4OutputFormat, Output, Quality, VideoSample, VideoSampleSource, WebMOutputFormat, type VideoCodec } from 'mediabunny';
import { apng, lasts, webp, zipOf } from './formats.ts';

export type Kind = 'mp4' | 'webm' | 'gif' | 'apng' | 'webp' | 'zip';
export type Order = { type: 'can'; width: number; height: number; fps: number } | { type: 'write'; kind: Kind; pngs: Blob[]; fps: number; width: number; height: number; name: string };
export type Said = { type: 'can'; mp4: boolean; webm: boolean } | { type: 'progress'; done: number } | { type: 'done'; file: Blob } | { type: 'failed'; why: string };

// (H.264 alone: other codecs in an MP4 leave many programs in the dark)
const CODECS: Record<'mp4' | 'webm', VideoCodec[]> = { mp4: ['avc'], webm: ['vp9', 'av1', 'vp8'] };
const quality = () => new Quality('very-high');
const say = (m: Said) => postMessage(m);
let told = 0;
const progress = (done: number) => { if (performance.now() - told > 80) { told = performance.now(); say({ type: 'progress', done }); } };

async function codec(kind: 'mp4' | 'webm', width: number, height: number, fps: number) {
  for (const c of CODECS[kind]) if (await canEncodeVideo(c, { width, height, frameRate: fps, quality: quality() })) return c;
  return null;
}

async function video(kind: 'mp4' | 'webm', { pngs, fps, width, height }: Order & { type: 'write' }) {
  const c = await codec(kind, width, height, fps);
  if (!c) throw new Error(`This browser can’t write ${kind === 'mp4' ? 'H.264' : 'WebM'} at ${width} × ${height}. Choose another format.`);
  const target = new BufferTarget(), output = new Output({ format: kind === 'mp4' ? new Mp4OutputFormat({ fastStart: 'in-memory' }) : new WebMOutputFormat(), target });
  const source = new VideoSampleSource({ codec: c, quality: quality(), keyFrameInterval: 2 });
  output.addVideoTrack(source, { frameRate: fps });
  await output.start();
  for (const [k, png] of pngs.entries()) {
    const bitmap = await createImageBitmap(png), sample = new VideoSample(bitmap, { timestamp: k / fps, duration: 1 / fps });
    // waits when the encoder has enough to do
    await source.add(sample);
    sample.close(); bitmap.close();
    progress(k + 1);
  }
  await output.finalize();
  return new Blob([target.buffer!], { type: `video/${kind}` });
}

async function gif({ pngs, fps, width, height }: Order & { type: 'write' }) {
  const out: Blob[] = [], to = GIFEncoder({ auto: false }), paper = new OffscreenCanvas(width, height).getContext('2d', { alpha: false, willReadFrequently: true })!;
  // what a picture has in common with the one before is left out: this place in the colours stands for it
  const SAME = 255, times = lasts(pngs.length, fps, 100);
  let before: Uint32Array | null = null;
  to.writeHeader();
  for (const [k, png] of pngs.entries()) {
    const bitmap = await createImageBitmap(png);
    paper.drawImage(bitmap, 0, 0); bitmap.close();
    const { data } = paper.getImageData(0, 0, width, height), now = new Uint32Array(data.buffer);
    let fresh = data;
    if (before) {
      // the colours are those of what is new
      const all = new Uint32Array(now.length);
      let n = 0;
      for (let i = 0; i < now.length; i++) if (now[i] !== before[i]) all[n++] = now[i]!;
      fresh = new Uint8ClampedArray(all.buffer, 0, Math.max(n, 1) * 4);
    }
    const colours = quantize(fresh, SAME, { format: 'rgb565' }), index = applyPalette(data, colours, 'rgb565');
    if (before) for (let i = 0; i < now.length; i++) if (now[i] === before[i]) index[i] = SAME;
    while (colours.length <= SAME) colours.push([0, 0, 0]);
    to.writeFrame(index, width, height, { palette: colours, first: k === 0, delay: times[k]! * 10, repeat: 0, dispose: 1, transparent: !!before, transparentIndex: SAME });
    out.push(new Blob([to.bytes()])); to.reset();
    before = now;
    progress(k + 1);
  }
  to.finish();
  return new Blob([...out, to.bytes()], { type: 'image/gif' });
}

async function asWebp(png: Blob) {
  const bitmap = await createImageBitmap(png), sheet = new OffscreenCanvas(bitmap.width, bitmap.height);
  sheet.getContext('2d', { alpha: false })!.drawImage(bitmap, 0, 0); bitmap.close();
  // 1: without loss
  const file = await sheet.convertToBlob({ type: 'image/webp', quality: 1 });
  if (file.type !== 'image/webp') throw new Error('This browser can’t write WebP. Choose another format.');
  return file;
}

addEventListener('message', async (e: MessageEvent<Order>) => {
  const m = e.data;
  try {
    if (m.type === 'can') {
      const [mp4, webm] = await Promise.all((['mp4', 'webm'] as const).map(k => codec(k, m.width, m.height, m.fps)));
      return say({ type: 'can', mp4: !!mp4, webm: !!webm });
    }
    const { kind, pngs, fps, width, height, name } = m;
    say({ type: 'done', file: kind === 'gif' ? await gif(m) : kind === 'apng' ? await apng(pngs, fps, progress) : kind === 'webp' ? await webp(pngs.length, k => asWebp(pngs[k]!), width, height, fps, progress) : kind === 'zip' ? await zipOf(pngs, name, progress) : await video(kind, m) });
  } catch (why) { say({ type: 'failed', why: String((why as Error)?.message ?? why) }); }
});
