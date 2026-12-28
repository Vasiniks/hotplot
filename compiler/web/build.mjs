// Builds the compiler for a web page: dist/hotplot_compiler.js and dist/hotplot_compiler_bg.wasm.
//   node web/build.mjs [--opt 3]        (s, small, if nothing is said)
//   const m = await import('./dist/hotplot_compiler.js'); await m.default(); m.call('{"do": "words"}')
// Wants Rust with the target wasm32-unknown-unknown, and wasm-bindgen of the version in Cargo.lock. wasm-opt makes it smaller if it is there.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url)), compiler = path.dirname(here), dist = path.join(here, 'dist');
const env = { ...process.env };
const PATH = Object.keys(env).find(k => k.toUpperCase() === 'PATH') || 'PATH';
env[PATH] = [path.join(env.CARGO_HOME || path.join(os.homedir(), '.cargo'), 'bin'), env[PATH]].join(path.delimiter);

/** what a program says, or null if it isn't there */
function ask(program, args) {
  const r = spawnSync(program, args, { env, cwd: compiler, encoding: 'utf8' });
  return r.error || r.status ? null : r.stdout.trim();
}
function run(program, args) {
  const r = spawnSync(program, args, { env, cwd: compiler, stdio: 'inherit' });
  if (r.error || r.status) fail(`${program} failed${r.error ? `: ${r.error.message}` : ''}`);
}
function fail(why) {
  console.error(`build.mjs: ${why}`);
  process.exit(1);
}

const wanted = fs.readFileSync(path.join(compiler, 'Cargo.lock'), 'utf8').match(/name = "wasm-bindgen"\r?\nversion = "([^"]+)"/)?.[1];
const there = ask('wasm-bindgen', ['--version'])?.split(' ')[1];
if (!ask('cargo', ['--version'])) fail('Rust is missing: https://rustup.rs');
if (there !== wanted) fail(`wasm-bindgen ${wanted} is wanted, ${there ? `${there} is` : 'none is'} there: cargo install wasm-bindgen-cli --version ${wanted} --locked`);
const libraries = ask('rustc', ['--print', 'target-libdir', '--target', 'wasm32-unknown-unknown']);
if (!libraries || !fs.existsSync(libraries)) fail('the target is missing: rustup target add wasm32-unknown-unknown');

const opt = process.argv.includes('--opt') ? process.argv[process.argv.indexOf('--opt') + 1] : 's';
// 16 MB for what calls itself; the browser's own stack is the smaller one (room.rs)
const flags = ['-Clink-arg=-zstack-size=16777216'];
run('cargo', ['rustc', '--release', '--locked', '--lib', '--crate-type', 'cdylib', '--features', 'web', '--target', 'wasm32-unknown-unknown',
  '--config', `target.wasm32-unknown-unknown.rustflags=${JSON.stringify(flags)}`, '--config', `profile.release.opt-level=${/^\d$/.test(opt) ? opt : `"${opt}"`}`]);
const target = JSON.parse(ask('cargo', ['metadata', '--no-deps', '--format-version', '1'])).target_directory;
fs.rmSync(dist, { recursive: true, force: true });
run('wasm-bindgen', [path.join(target, 'wasm32-unknown-unknown/release/hotplot_compiler.wasm'), '--target', 'web', '--no-typescript', '--out-dir', dist, '--out-name', 'hotplot_compiler', '--remove-name-section', '--remove-producers-section']);
const wasm = path.join(dist, 'hotplot_compiler_bg.wasm'), glue = path.join(dist, 'hotplot_compiler.js');
if (ask('wasm-opt', ['--version'])) run('wasm-opt', [`-O${opt}`, '--all-features', wasm, '-o', wasm]);

// a compiler that breaks off (its own mistake, or the browser's stack is used up) says so, and the next question gets a new one
const code = fs.readFileSync(glue, 'utf8');
if (!code.includes('export function call(') || !/^let wasmModule, wasmInstance, wasm;$/m.test(code)) fail('the glue of wasm-bindgen looks different now: see the end of build.mjs');
fs.writeFileSync(glue, code.replace('export function call(', 'function answer(') + `
export function call(request) {
    try {
        return answer(request);
    } catch (e) {
        const module = wasmModule;
        wasm = undefined;
        initSync({ module });
        return JSON.stringify({ error: \`The compiler itself failed (\${e}). That is a bug in Hotplot, not in your program.\` });
    }
}
`);
for (const f of fs.readdirSync(dist)) console.log(`${path.join(dist, f)}  ${(fs.statSync(path.join(dist, f)).size / 1024).toFixed(0)} KB`);
