// Runs the compiler: the WebAssembly one of the extension, or in development the Python one (dev/compiler.py).
declare const DEV: boolean;

const compile: Promise<(body: string) => string | Promise<string>> = DEV
  ? Promise.resolve(async (body: string) => (await fetch('http://127.0.0.1:8151/', { method: 'POST', body })).text())
  : wasm();

async function wasm() {
  const address = './compiler/hotplot_compiler.js';
  const m = await import(address) as { default(): Promise<unknown>; call(body: string): string };
  await m.default();
  return m.call;
}

onmessage = async e => {
  const { turn, body } = e.data as { turn: number; body: string };
  let answer: string;
  try { answer = await (await compile)(body); } catch (why) { answer = JSON.stringify({ error: `The compiler doesn’t answer: ${String(why)}` }); }
  postMessage({ turn, answer });
};
