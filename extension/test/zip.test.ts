import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { test } from 'node:test';
import { zip } from '../src/editor/zip.ts';

test('other programs can read the zip', async () => {
  const data = Buffer.from(await zip({ 'main.plot': 'number φ = 1\n', 'pictures/a.png': 'data:image/png;base64,AAEC/w==' }).arrayBuffer());
  const said = execFileSync('python', ['-c', 'import io,sys,zipfile; z=zipfile.ZipFile(io.BytesIO(sys.stdin.buffer.read())); print(z.testzip(), [(n, z.read(n).hex()) for n in z.namelist()])'], { input: data }).toString().trim();
  assert.equal(said, `None [('main.plot', '${Buffer.from('number φ = 1\n').toString('hex')}'), ('pictures/a.png', '000102ff')]`);
});
