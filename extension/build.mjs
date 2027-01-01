// Builds the extension into dist/.   --dev: into dist-dev/, with the Python compiler (dev/compiler.py)   --zip: also hotplot-extension.zip, for the Chrome Web Store
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';
import { marked } from 'marked';

const here = fileURLToPath(new URL('.', import.meta.url)), dev = process.argv.includes('--dev'), zip = process.argv.includes('--zip'), out = join(here, dev ? 'dist-dev' : 'dist'), top = join(here, '..');
const version = JSON.parse(readFileSync(join(here, 'package.json'), 'utf8')).version;

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

const folder = join(top, 'hotplot/playground/examples');
// the ones for the other calculators stand in the manual
const others = [['geometry', 'geometry-calculator'], ['space', 'graphing-3d']].flatMap(([file, product]) =>
  [...readFileSync(join(top, `plugin/skills/hotplot/manual/${file}.md`), 'utf8').replaceAll('\r\n', '\n').matchAll(new RegExp('```' + file + '\n([^]*?)```', 'g'))].map((m, i, all) => ({ name: all.length > 1 ? `From the manual, ${i + 1}` : 'From the manual', product, files: { 'main.plot': m[1] } })));
writeFileSync(join(here, 'src/editor/examples.json'), JSON.stringify([...readdirSync(folder).filter(f => f.endsWith('.plot')).sort().map(f => {
  const text = readFileSync(join(folder, f), 'utf8').replaceAll('\r\n', '\n');
  return { name: f.replace(/^\d+ |\.plot$/g, ''), product: '', files: { 'main.plot': text, ...Object.fromEntries([...text.matchAll(/"(pictures\/[^"]+\.(png|gif))"/g)].map(m => [m[1], `data:image/${m[2]};base64,${readFileSync(join(folder, m[1])).toString('base64')}`])) } };
}), ...others], null, 1) + '\n');

const common = { bundle: true, minify: !dev, sourcemap: dev ? 'inline' : false, target: 'chrome120', define: { DEV: String(dev) }, legalComments: 'none', logLevel: 'warning', loader: { '.ttf': 'file', '.woff2': 'file', '.svg': 'dataurl' }, assetNames: '[name]' };
await Promise.all([
  build({ ...common, entryPoints: { page: join(here, 'src/page/page.ts'), bridge: join(here, 'src/page/bridge.ts') }, outdir: out, format: 'iife' }),
  build({ ...common, entryPoints: { editor: join(here, 'src/editor/main.ts'), engine: join(here, 'src/engine/main.ts'), compiler: join(here, 'src/compiler/worker.ts'), 'frames.worker': join(here, 'src/engine/frames.worker.ts'), 'files.worker': join(here, 'src/engine/files.worker.ts'), 'monaco.worker': join(here, 'node_modules/monaco-editor/esm/vs/editor/editor.worker.js') }, outdir: out, format: 'esm' }),
  build({ ...common, entryPoints: { page: join(here, 'src/page/page.css'), window: join(here, 'src/editor/editor.css'), panels: join(here, 'src/engine/panels.css') }, outdir: out }),
]);
cpSync(join(here, 'src/editor/index.html'), join(out, 'editor.html'));
cpSync(join(here, 'src/engine/index.html'), join(out, 'engine.html'));
const pages = join(top, 'plugin/skills/hotplot');
const manual = [['start', 'SKILL.md'], ...['language', 'see', 'happen', 'data', 'functions', 'testing', 'projects', 'geometry', 'space'].map(n => [n, `manual/${n}.md`])].map(([n, file]) =>
  `<a id="${n}"></a>\n\n` + readFileSync(join(pages, file), 'utf8').replaceAll('\r\n', '\n').replace(/^---\n[^]*?\n---\n/, '').replace(/`manual\/(\w+)\.md`/g, '[$1](#$1)').replace(/\]\((\w+)\.md\)/g, '](#$1)')).join('\n\n');
writeFileSync(join(out, 'manual.html'), readFileSync(join(here, 'src/editor/manual.html'), 'utf8').replace('<!-- manual -->', () => marked.parse(manual).replace(/<h([23])>(.*?)<\/h\1>/g, (_, n, t) => `<h${n} id="${t.replace(/<[^>]+>|&\w+;/g, '').toLowerCase().replace(/[^\w]+/g, '-')}">${t}</h${n}>`)));
cpSync(join(here, 'third-party.txt'), join(out, 'third-party.txt'));
cpSync(join(here, 'icons'), join(out, 'icons'), { recursive: true });
for (const [from, to] of [['compiler/web/dist', 'compiler'], ['engine/web/dist', 'engine']]) {
  if (existsSync(join(top, from))) cpSync(join(top, from), join(out, to), { recursive: true });
  else if (!dev) throw new Error(`${from} is missing: build it first (docs/extension.md)`);
}

const manifest = JSON.parse(readFileSync(join(here, 'manifest.json'), 'utf8'));
writeFileSync(join(out, 'manifest.json'), JSON.stringify({ ...manifest, version, ...(dev ? { name: `${manifest.name} (development)`, host_permissions: ['http://127.0.0.1:8151/*'] } : {}) }, null, 2) + '\n');
if (zip) {
  const file = join(here, 'hotplot-extension.zip');
  rmSync(file, { force: true });
  if (process.platform === 'win32') execFileSync('powershell', ['-NoProfile', '-Command', `Compress-Archive -Path '${out}\\*' -DestinationPath '${file}'`]);
  else execFileSync('zip', ['-qr', file, '.'], { cwd: out });
}
console.log(`hotplot ${version} -> ${zip ? 'hotplot-extension.zip' : dev ? 'dist-dev' : 'dist'}`);
