// Several files as one download: a zip whose files are stored as they are. For programs of more than one file, and for the pictures of a film.
const TABLE = Uint32Array.from({ length: 256 }, (_, n) => { for (let k = 0; k < 8; k++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1; return n >>> 0; });
/** the check sum of all these together */
export const crc = (...all: Uint8Array[]) => { let c = 0xffffffff; for (const data of all) for (let i = 0; i < data.length; i++) c = TABLE[(c ^ data[i]!) & 255]! ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };
const bytes = (name: string, text: string) => name.startsWith('pictures/') ? Uint8Array.from(atob(text.slice(text.indexOf(',') + 1)), c => c.charCodeAt(0)) : new TextEncoder().encode(text);
const DAY = (1 << 5) | 1, UTF8 = 0x0800;                       // 1 January 1980: the zip of a program is always the same

/** numbers of 2 and 4 bytes: [size, value] */
const pack = (...fields: [2 | 4, number][]) => {
  const out = new DataView(new ArrayBuffer(fields.reduce((n, [size]) => n + size, 0)));
  let at = 0;
  for (const [size, v] of fields) { if (size === 2) out.setUint16(at, v, true); else out.setUint32(at, v, true); at += size; }
  return new Uint8Array(out.buffer);
};

export const zip = (files: Record<string, string>): Blob => stored(Object.entries(files).map(([name, text]) => { const data = bytes(name, text) as Uint8Array<ArrayBuffer>; return { name, data, size: data.length, sum: crc(data) }; }));

/** `data` may be a blob, which the browser needn't hold in memory; `sum` is its `crc` */
export function stored(files: { name: string; data: Uint8Array<ArrayBuffer> | Blob; size: number; sum: number }[]): Blob {
  if (files.length > 0xffff || files.reduce((n, f) => n + f.size + 2 * f.name.length + 100, 0) > 0xffffffff) throw new Error('A ZIP holds up to 65535 files and 4 GB.');
  const parts: (Uint8Array<ArrayBuffer> | Blob)[] = [], list: Uint8Array<ArrayBuffer>[] = [];
  let at = 0;
  for (const { name, data, size, sum } of files) {
    const title = new TextEncoder().encode(name) as Uint8Array<ArrayBuffer>;
    const same: [2 | 4, number][] = [[2, 20], [2, UTF8], [2, 0], [2, 0], [2, DAY], [4, sum], [4, size], [4, size], [2, title.length], [2, 0]];
    const head = pack([4, 0x04034b50], ...same);
    parts.push(head, title, data);
    list.push(pack([4, 0x02014b50], [2, 20], ...same, [2, 0], [2, 0], [2, 0], [4, 0], [4, at]), title);
    at += head.length + title.length + size;
  }
  const size = list.reduce((n, p) => n + p.length, 0);
  return new Blob([...parts, ...list, pack([4, 0x06054b50], [2, 0], [2, 0], [2, files.length], [2, files.length], [4, size], [4, at], [2, 0])], { type: 'application/zip' });
}
