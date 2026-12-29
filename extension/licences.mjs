// Writes third-party.txt: whose work is in the extension, and their licences. Run it again when a dependency changes: node licences.mjs
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = fileURLToPath(new URL('.', import.meta.url)), read = f => readFileSync(f, 'utf8').replaceAll('\r\n', '\n').trim();
const parts = new Map();                                       // licence text -> who uses it
const add = (name, text) => parts.set(text, [...(parts.get(text) ?? []), name]);
const files = folder => readdirSync(folder).filter(f => /^(licen[cs]e|copying|unlicense|notice)/i.test(f) && !/\.(html|rtf)$/i.test(f)).sort();

for (const n of ['monaco-editor', '@fontsource/ibm-plex-mono', 'mediabunny', 'gifenc']) {
  const folder = join(here, 'node_modules', n), { version } = JSON.parse(read(join(folder, 'package.json')));
  for (const f of [...files(folder), ...(existsSync(join(folder, 'ThirdPartyNotices.txt')) ? ['ThirdPartyNotices.txt'] : [])]) add(`${n} ${version}`, read(join(folder, f)));
}
add('mediabunny: where its source is', 'It is used unchanged (MPL-2.0, below or above); its source: https://github.com/Vanilagy/mediabunny and https://www.npmjs.com/package/mediabunny');
add('Codicons (the signs of the editor)', 'Copyright (c) Microsoft Corporation. Licensed under CC BY 4.0: https://creativecommons.org/licenses/by/4.0/');
add('Symbola (signs in formulas)', 'By George Douros. "Fonts in this site are free for any use." Cut to the signs of formulas by the MathQuill project.');

const without = [];
for (const [folder, more] of [['compiler', ['--features', 'web']], ['engine', []]]) {
  const at = join(here, '..', folder), cargo = (...a) => execFileSync('cargo', a, { cwd: at, encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'ignore'] });
  const used = new Set(cargo('tree', '--locked', '--target', 'wasm32-unknown-unknown', '-e', 'normal', '--prefix', 'none', '--format', '{p}', ...more).split('\n').map(l => l.match(/^(\S+) v(\S+)/)?.slice(1).join(' ')).filter(Boolean));
  for (const p of JSON.parse(cargo('metadata', '--locked', '--format-version', '1', ...more)).packages) {
    const name = `${p.name} ${p.version}`;
    if (!p.source || !used.has(name)) continue;
    const texts = files(dirname(p.manifest_path)).filter(f => /apache/i.test(f) ? !files(dirname(p.manifest_path)).some(g => /mit/i.test(g)) : true);
    if (!texts.length) without.push(`${name}: ${p.license}${p.authors.length ? `, by ${p.authors.map(a => a.replace(/ *<.*>/, '')).join(', ')}` : ''}, ${p.repository ?? ''}`);
    for (const f of texts) add(name, read(join(dirname(p.manifest_path), f)));
  }
}
if (without.length) add([...new Set(without)].sort().join('\n'), 'These carry no licence file of their own; what they say about it stands above.');
const line = '-'.repeat(80);
writeFileSync(join(here, 'third-party.txt'), `Hotplot for Desmos contains work of others. Thank you.\n\n${[...parts].map(([text, names]) => `${line}\n${[...new Set(names)].join('\n')}\n${line}\n\n${text}\n`).join('\n')}`);
console.log(`${parts.size} licences for ${new Set([...parts.values()].flat()).size} parts; without a file: ${new Set(without).size}`);
