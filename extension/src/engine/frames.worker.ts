// Packs pictures of a film as they are taken: a PNG, and a small one for the strip.
export interface Taken { id: number; png?: Blob; small?: Blob; why?: string }
const SMALL = 560;
let sheet: OffscreenCanvas | null = null, note: OffscreenCanvas | null = null;

addEventListener('message', async (e: MessageEvent<{ id: number; bitmap: ImageBitmap }>) => {
  const { id, bitmap } = e.data, { width, height } = bitmap;
  try {
    if (sheet?.width !== width || sheet.height !== height) {
      sheet = new OffscreenCanvas(width, height);
      const k = Math.min(1, SMALL / width);
      note = new OffscreenCanvas(Math.max(1, Math.round(width * k)), Math.max(1, Math.round(height * k)));
    }
    sheet.getContext('2d', { alpha: false })!.drawImage(bitmap, 0, 0);
    const g = note!.getContext('2d', { alpha: false })!;
    g.imageSmoothingQuality = 'high';
    g.drawImage(bitmap, 0, 0, note!.width, note!.height);
    bitmap.close();
    const [png, small] = await Promise.all([sheet.convertToBlob({ type: 'image/png' }), note!.convertToBlob({ type: 'image/webp', quality: 0.85 })]);
    postMessage({ id, png, small } satisfies Taken);
  } catch (why) { postMessage({ id, why: String((why as Error)?.message ?? why) } satisfies Taken); }
});
