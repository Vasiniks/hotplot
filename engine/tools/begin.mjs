// how long the engine takes to begin in a page: node engine/tools/begin.mjs [graph.json]
import fs from 'node:fs'; import http from 'node:http'; import path from 'node:path'; import { fileURLToPath } from 'node:url';
import { mayRun, playwright, turn } from './desmos.mjs';
const web = path.join(path.dirname(fileURLToPath(import.meta.url)), '../web'), kinds = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm' };
const graph = process.argv[2] ? fs.readFileSync(process.argv[2], 'utf8') : JSON.stringify({ version: 11, graph: { viewport: { xmin: -10, xmax: 10, ymin: -10, ymax: 10 } }, expressions: { list: [{ type: 'expression', id: '1', color: '#c74440', latex: 'y=x^2' }] } });
const server = http.createServer((q, a) => { const p = new URL(q.url, 'http://x').pathname;
  if (p === '/') return a.writeHead(200, { 'content-type': 'text/html' }).end('<style>html,body{margin:0;height:100%}canvas{width:100%;height:100%;display:block}</style><canvas id="graph"></canvas>');
  const f = path.join(web, p); if (!fs.existsSync(f)) return a.writeHead(404).end(); a.writeHead(200, { 'content-type': kinds[path.extname(f)] || 'application/octet-stream' }); fs.createReadStream(f).pipe(a); }).listen(0);
await new Promise(r => server.once('listening', r)); mayRun(); const free = await turn();
const browser = await playwright().chromium.launch({ headless: true, channel: 'chromium' });
for (let k = 0; k < 4; k++) {
  const page = await browser.newPage({ viewport: { width: 1000, height: 600 } }); const said = [];
  page.on('console', m => said.push(m.text().slice(0, 160)));
  await page.goto(`http://localhost:${server.address().port}/`);
  console.log(await page.evaluate(async graph => {
    const t = [performance.now()], note = {}, tick = k => { const n = performance.now(); note[k] = Math.round(n - t[0]); t[0] = n; };
    const wrap = (o, k, n) => { const f = o[k]; o[k] = async function (...a) { const s = performance.now(), r = await f.apply(this, a); note[n] = Math.round((note[n] || 0) + performance.now() - s); return r; }; };
    wrap(GPU.prototype, 'requestAdapter', '(adapter)'); wrap(GPUAdapter.prototype, 'requestDevice', '(device)');
    for (const k of ['createRenderPipeline', 'createShaderModule']) { const f = GPUDevice.prototype[k]; GPUDevice.prototype[k] = function (...a) { const s = performance.now(), r = f.apply(this, a); note[`(${k})`] = +((note[`(${k})`] || 0) + performance.now() - s).toFixed(1); return r; }; }
    const m = await import('/dist/engine.js'); tick('script'); await m.default(); tick('wasm');
    const e = await m.start(document.getElementById('graph'), graph, undefined); tick('start');
    while (!(e.stats().frame > 0)) await new Promise(requestAnimationFrame); tick('first picture'); note.itself = Math.round(e.stats().frame);
    return JSON.stringify(note);
  }, graph), said.join(' | ')); await page.close();
}
await browser.close(); server.close(); free(); process.exit(0);
