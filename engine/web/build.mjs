// Builds the engine for a web page: dist/engine.js and dist/engine_bg.wasm.
//   node web/build.mjs
// Wants Rust with the target wasm32-unknown-unknown, and wasm-bindgen of the version in Cargo.lock. wasm-opt makes it smaller if it is there.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url)), engine = path.dirname(here), dist = path.join(here, 'dist');
const env = { ...process.env };
const PATH = Object.keys(env).find(k => k.toUpperCase() === 'PATH') || 'PATH';
env[PATH] = [path.join(env.CARGO_HOME || path.join(os.homedir(), '.cargo'), 'bin'), env[PATH]].join(path.delimiter);

/** what a program says, or null if it isn't there */
function ask(program, args) {
  const r = spawnSync(program, args, { env, cwd: engine, encoding: 'utf8' });
  return r.error || r.status ? null : r.stdout.trim();
}
function run(program, args) {
  const r = spawnSync(program, args, { env, cwd: engine, stdio: 'inherit' });
  if (r.error || r.status) fail(`${program} failed${r.error ? `: ${r.error.message}` : ''}`);
}
function fail(why) {
  console.error(`build.mjs: ${why}`);
  process.exit(1);
}

const wanted = fs.readFileSync(path.join(engine, 'Cargo.lock'), 'utf8').match(/name = "wasm-bindgen"\r?\nversion = "([^"]+)"/)?.[1];
const there = ask('wasm-bindgen', ['--version'])?.split(' ')[1];
if (!ask('cargo', ['--version'])) fail('Rust is missing: https://rustup.rs');
if (there !== wanted) fail(`wasm-bindgen ${wanted} is wanted, ${there ? `${there} is` : 'none is'} there: cargo install wasm-bindgen-cli --version ${wanted} --locked`);
if (!ask('rustc', ['--print', 'target-libdir', '--target', 'wasm32-unknown-unknown']) || !fs.existsSync(ask('rustc', ['--print', 'target-libdir', '--target', 'wasm32-unknown-unknown'])))
  fail('the target is missing: rustup target add wasm32-unknown-unknown');

// 16 MB for what calls itself; the browser's own stack is the smaller one (run.rs)
const flags = ['-Clink-arg=-zstack-size=16777216', '-Ctarget-feature=+simd128'];
run('cargo', ['rustc', '--release', '--lib', '--crate-type', 'cdylib', '--target', 'wasm32-unknown-unknown', '--config', `target.wasm32-unknown-unknown.rustflags=${JSON.stringify(flags)}`,
  // the libraries (most of it is wgpu) small, the engine itself fast
  '--config', 'profile.release.package."*".opt-level="s"']);
const target = JSON.parse(ask('cargo', ['metadata', '--no-deps', '--format-version', '1'])).target_directory;
fs.rmSync(dist, { recursive: true, force: true });
run('wasm-bindgen', [path.join(target, 'wasm32-unknown-unknown/release/hotplot_engine.wasm'), '--target', 'web', '--no-typescript', '--out-dir', dist, '--out-name', 'engine', '--remove-name-section', '--remove-producers-section', ...process.argv.slice(2)]);
const wasm = path.join(dist, 'engine_bg.wasm');
if (ask('wasm-opt', ['--version'])) run('wasm-opt', ['-O3', '--all-features', wasm, '-o', wasm]);
for (const f of fs.readdirSync(dist)) console.log(`${path.join(dist, f)}  ${(fs.statSync(path.join(dist, f)).size / 1024).toFixed(0)} KB`);
