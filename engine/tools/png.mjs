// Pictures as bytes: { width, height, data } with red, green, blue, opacity for each pixel.
import zlib from 'zlib';
import fs from 'fs';

export function readPng(file) {
  const b = fs.readFileSync(file), parts = [];
  let at = 8, width, height, kind;
  while (at < b.length) {
    const n = b.readUInt32BE(at), name = b.toString('latin1', at + 4, at + 8), body = b.subarray(at + 8, at + 8 + n);
    if (name === 'IHDR') { width = body.readUInt32BE(0); height = body.readUInt32BE(4); kind = body[9]; if (body[8] !== 8 || ![2, 6].includes(kind) || body[12]) throw new Error(file + ': only plain pictures of 8 bits'); }
    if (name === 'IDAT') parts.push(body);
    at += 12 + n;
  }
  const raw = zlib.inflateSync(Buffer.concat(parts)), size = kind === 6 ? 4 : 3, row = width * size, rows = Buffer.alloc(row * height), data = Buffer.alloc(width * height * 4, 255);
  for (let y = 0; y < height; y++) {
    const how = raw[y * (row + 1)];
    for (let x = 0; x < row; x++) {
      const left = x >= size ? rows[y * row + x - size] : 0, up = y ? rows[(y - 1) * row + x] : 0, corner = y && x >= size ? rows[(y - 1) * row + x - size] : 0;
      let more = 0;
      if (how === 1) more = left;
      else if (how === 2) more = up;
      else if (how === 3) more = left + up >> 1;
      else if (how === 4) { const p = left + up - corner, a = Math.abs(p - left), c = Math.abs(p - up), d = Math.abs(p - corner); more = a <= c && a <= d ? left : c <= d ? up : corner; }
      rows[y * row + x] = raw[y * (row + 1) + 1 + x] + more;
    }
    for (let x = 0; x < width; x++) for (let k = 0; k < size; k++) data[(y * width + x) * 4 + k] = rows[y * row + x * size + k];
  }
  return { width, height, data };
}

export function writePng(file, { width, height, data }) {
  const raw = Buffer.alloc((width * 4 + 1) * height);
  for (let y = 0; y < height; y++) data.copy(raw, y * (width * 4 + 1) + 1, y * width * 4, (y + 1) * width * 4);
  const part = (name, body) => {
    const b = Buffer.alloc(12 + body.length);
    b.writeUInt32BE(body.length, 0);
    b.write(name, 4, 'latin1');
    body.copy(b, 8);
    b.writeUInt32BE(zlib.crc32(b.subarray(4, 8 + body.length)) >>> 0, 8 + body.length);
    return b;
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width, 0); head.writeUInt32BE(height, 4); head[8] = 8; head[9] = 6;
  fs.writeFileSync(file, Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), part('IHDR', head), part('IDAT', zlib.deflateSync(raw)), part('IEND', Buffer.alloc(0))]));
}
