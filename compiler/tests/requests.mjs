// The browser build answers requests: one JSON a line in, one a line out (python tests/same.py --web).
import fs from 'node:fs';
import readline from 'node:readline';

const dist = new URL('../web/dist/', import.meta.url);
const m = await import(new URL('hotplot_compiler.js', dist));
await m.default({ module_or_path: fs.readFileSync(new URL('hotplot_compiler_bg.wasm', dist)) });
for await (const row of readline.createInterface({ input: process.stdin })) process.stdout.write(m.call(row) + '\n');
