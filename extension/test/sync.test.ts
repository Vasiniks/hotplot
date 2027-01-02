// The sync against the real compiler (python -m, one process for all questions) and a stand-in for Desmos.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import type { Files, Program, Told, WrittenBack } from '../src/compiler/client.ts';
import type { Loose, Saved, Status } from '../src/editor/sync.ts';
import { Sync } from '../src/editor/sync.ts';
import type { Graph, Item } from '../src/shared/graph.ts';
import { CONSTRUCTION, merged } from '../src/shared/graph.ts';

const python = spawn('python', ['-X', 'utf8', '-u', '-c', 'import sys, json\nfrom hotplot.service import call\nfor q in sys.stdin: print(json.dumps(call(json.loads(q))), flush=True)'], { cwd: fileURLToPath(new URL('../../', import.meta.url)), stdio: ['pipe', 'pipe', 'inherit'] });
const answers = createInterface({ input: python.stdout })[Symbol.asyncIterator]();
after(() => python.kill());
let line: Promise<unknown> = Promise.resolve();
const ask = <T>(q: object): Promise<T> => {
  const next = line.then(async () => { python.stdin.write(JSON.stringify(q) + '\n'); return JSON.parse((await answers.next()).value as string) as T & { error?: string }; }).then(a => { if (a.error) throw new Error(a.error); return a; });
  line = next.catch(() => undefined);
  return next;
};

const EMPTY: Graph = { version: 11, graph: { viewport: { xmin: -10 } }, expressions: { list: [] } };

class Table {
  files: Files = {};
  graph: Graph;
  status: Status = { is: 'working' };
  loose: Loose[] = [];
  saved: Saved | null = null;
  applies: (string[] | 'all')[] = [];
  sync: Sync;
  constructor(graph: Graph = EMPTY) {
    this.graph = structuredClone(graph);
    this.sync = new Sync(
      { compile: files => ask<Program | { mistakes: Told[] }>({ do: 'compile', files }), back: (files, before, after) => ask<WrittenBack>({ do: 'back', files, before, after }), import: async g => (await ask<{ files: Files }>({ do: 'import', graph: g })).files },
      { files: () => this.files, open: files => { this.files = 'main.plot' in files ? files : { 'main.plot': '', ...files }; }, write: files => { this.files = files; } },
      {
        // Desmos gives every drawing a colour of its own when it loads a graph
        apply: async (g, changed) => { this.applies.push(changed); this.graph = structuredClone(merged(this.graph, g, changed === 'all' ? 'all' : new Set(changed))); for (const e of this.graph.expressions.list) if (e.type === 'expression') e.color ??= '#c74440'; return structuredClone(this.graph); },
        compiled() {}, wrote() {}, status: (s, l) => { this.status = s; this.loose = l; }, save: s => { this.saved = structuredClone(s); },
      }, 5);
  }
  get text() { return this.files['main.plot']!; }
  async type(text: string) { this.files = { ...this.files, 'main.plot': text }; this.sync.typed(); await this.sync.rest(); }
  async edit(change: (find: (latex: string) => Item, list: Item[]) => void, selected: string | null = null) {
    change(latex => this.graph.expressions.list.find(e => e.latex?.startsWith(latex))!, this.graph.expressions.list);
    void this.sync.edited(structuredClone(this.graph), selected); await this.sync.rest();
  }
  latex() { return this.graph.expressions.list.map(e => e.latex ?? e.title ?? e.text); }
}
const table = async (text = '', graph?: Graph) => { const t = new Table(graph); void t.sync.opened(t.graph, null); await t.sync.rest(); if (text) await t.type(text); return t; };

test('code into the graph, and only what changed', async () => {
  const t = await table('num a = 3\nnum b = 4\n');
  assert.deepEqual(t.latex(), ['a=3', 'b=4']);
  await t.type('# hello\nnum a = 3\nnum b = 5\nnum c = 1\n');
  assert.deepEqual(t.latex(), ['a=3', 'b=5', 'c=1']);
  assert.deepEqual(t.applies.at(-1), ['src-b', 'src-c']);
  const n = t.applies.length;
  await t.type('# another comment\nnum a = 3\nnum b = 5\nnum c = 1\n');
  assert.equal(t.applies.length, n);
  assert.equal(t.status.is, 'same');
});

test('the graph into the code', async () => {
  const t = await table('num a = 3   # mine\nnum b = a + 1\n');
  await t.edit(find => { find('a=').latex = 'a=7'; });
  assert.equal(t.text, 'num a = 7   # mine\nnum b = a + 1\n');
  assert.equal(t.status.is, 'same');
  await t.type(t.text + 'num c = 1\n');
  assert.deepEqual(t.latex(), ['a=7', 'b=a+1', 'c=1']);
});

test('a formula typed in the graph stays the same item afterwards', async () => {
  const t = await table('num a = 3\n');
  await t.edit((_, list) => { list.push({ id: '17', type: 'expression', latex: '', color: '#2d70b3' }); });
  assert.equal(t.text, 'num a = 3\n');
  assert.deepEqual(t.loose, []);
  await t.edit(find => { find('').id; t.graph.expressions.list[1]!.latex = 'k=5'; });
  assert.equal(t.text, 'num a = 3\nnum k = 5\n');
  await t.edit(find => { find('k=').latex = 'k=6'; });
  assert.equal(t.text, 'num a = 3\nnum k = 6\n');
  await t.type('num a = 3\nnum k = 8\n');
  assert.deepEqual(t.graph.expressions.list.map(e => [e.id, e.latex]), [['src-a', 'a=3'], ['17', 'k=8']]);
  await t.type('num a = 3\n');
  assert.deepEqual(t.latex(), ['a=3']);
});

test('what a running game writes stays out of the code, and new code leaves it', async () => {
  const text = 'num money = 4\nnum price = 2\naction buy\n    money -> money - price\n', t = await table(text);
  await t.edit(find => { find('m_{oney}').latex = 'm_{oney}=1'; });
  assert.equal(t.text, text);
  await t.type(text.replace('price = 2', 'price = 3'));
  assert.deepEqual(t.latex().slice(0, 2), ['m_{oney}=1', 'p_{rice}=3']);
  void t.sync.restart(); await t.sync.rest();
  assert.equal(t.latex()[0], 'm_{oney}=4');
});

test('changes in the graph while the code has a mistake come in when it is fixed', async () => {
  const t = await table('num a = 3\nnum b = 4\n');
  await t.type('num a = 3\nnum b = 4 +\n');
  assert.equal(t.status.is, 'mistakes');
  assert.deepEqual(t.latex(), ['a=3', 'b=4']);
  await t.edit(find => { find('a=').latex = 'a=9'; });
  assert.equal(t.text, 'num a = 3\nnum b = 4 +\n');
  await t.type('num a = 3\nnum b = 5\n');
  assert.equal(t.text, 'num a = 9\nnum b = 5\n');
  assert.deepEqual(t.latex(), ['a=9', 'b=5']);
});

test('what the code can’t say is told, and Restart puts the code’s version back', async () => {
  const t = await table('part pair(p)\n    p\n    p + (1, 1)\n\npair((1, 2))\n');
  await t.edit((_, list) => { list[0]!.latex = '\\left(5,5\\right)'; });
  assert.equal(t.loose.length, 1);
  assert.match(t.loose[0]!.why, /line 5|together/);
  void t.sync.restart(); await t.sync.rest();
  assert.deepEqual(t.loose, []);
  assert.equal(t.graph.expressions.list[0]!.latex, '\\left(1,2\\right)');
});

test('a graph becomes code and comes back the next time', async () => {
  const graph: Graph = { ...EMPTY, expressions: { list: [{ id: '1', type: 'expression', latex: 'a=3', color: '#c74440', slider: { hardMin: true, min: '0' } }, { id: '2', type: 'expression', latex: 'y=ax^{2}', color: '#2d70b3' }] } };
  const t = await table('', graph);
  assert.match(t.text, /a = 3/);
  assert.equal(t.applies.length, 0);
  await t.type(t.text.replace('a = 3', 'a = 4   # better'));
  assert.deepEqual(t.latex(), ['a=4', 'y=ax^{2}']);
  assert.deepEqual(t.applies, [['1']]);
  // closed, changed without the code, opened again
  const again = new Table(t.graph);
  again.graph.expressions.list[0]!.latex = 'a=5';
  void again.sync.opened(again.graph, t.saved); await again.sync.rest();
  assert.match(again.text, /a = 5   # better/);
  assert.equal(again.applies.length, 0);
});

test('a graph that can’t become code is left alone', async () => {
  const t = new Table({ ...EMPTY, expressions: { list: [{ id: '1', type: 'expression', latex: 'a=3' }] } });
  (t.sync as unknown as { compiler: { import(): Promise<Files> } }).compiler.import = async () => { throw new Error('no'); };
  void t.sync.opened(t.graph, null); await t.sync.rest();
  assert.equal(t.status.is, 'apart');
  await t.type('num b = 1\n');
  assert.deepEqual(t.latex(), ['a=3']);
  assert.equal(t.saved, null);
  void t.sync.restart(); await t.sync.rest();
  assert.deepEqual(t.latex(), ['b=1']);
});

const SETTINGS = 'graph.settings', seen = { xmin: -2, ymin: -1, xmax: 2, ymax: 1 };
const PAPER: Graph = { version: 11, randomSeed: 'abc', graph: { viewport: seen, showGrid: false }, expressions: { list: [{ type: 'expression', id: '1', latex: 'a=1', color: '#c74440' }] } };
test('the settings are a file beside the code, and both ways the same', async () => {
  const t = await table('', PAPER);
  assert.equal(t.files[SETTINGS], 'viewport: x -2 to 2, y -1 to 1\nshowGrid: no\nrandomSeed: "abc"\n');
  // in the file
  const set = async (text: string) => { t.files = { ...t.files, [SETTINGS]: text }; t.sync.typed(); await t.sync.rest(); };
  await set('viewport: x -2 to 2, y -1 to 1\nxAxisLabel: "time"\nrandomSeed: "new"\n');
  assert.deepEqual(t.graph.graph, { viewport: seen, xAxisLabel: 'time' }); assert.equal(t.graph.randomSeed, 'new');
  assert.deepEqual(t.applies.at(-1), ['setting showGrid', 'setting xAxisLabel', 'setting randomSeed']);
  // in the graph: moved, and a switch; nothing is put into the graph for that
  const n = t.applies.length;
  t.graph.graph = { ...t.graph.graph, viewport: { xmin: 0.12345678901, ymin: -1, xmax: 4.12345678901, ymax: 1 }, degreeMode: true }; await t.edit(() => {});
  assert.equal(t.files[SETTINGS], 'viewport: x 0.123457 to 4.123457, y -1 to 1\nxAxisLabel: "time"\nrandomSeed: "new"\ndegreeMode: yes\n');
  await t.type('num a = 2\n');
  assert.deepEqual(t.applies.slice(n), [['1']]); assert.deepEqual(t.graph.graph.viewport, { xmin: 0.12345678901, ymin: -1, xmax: 4.12345678901, ymax: 1 });
  // together with an item
  t.graph.graph = { ...t.graph.graph, degreeMode: undefined }; delete t.graph.graph.degreeMode; await t.edit(find => { find('a').latex = 'a=5'; });
  assert.ok(!String(t.files[SETTINGS]).includes('degreeMode') && t.text.includes('a = 5'), t.files[SETTINGS] + t.text);
  // another height of the window is no other view
  const was: string = t.files[SETTINGS]!; t.graph.graph.viewport = { xmin: 0.12345678901, ymin: -2, xmax: 4.12345678901, ymax: 2 }; await t.edit(() => {});
  assert.equal(t.files[SETTINGS], was);
});
test('a mistake in the settings has its line, and the graph waits', async () => {
  const t = await table('', PAPER), before = structuredClone(t.graph);
  t.files = { ...t.files, [SETTINGS]: 'showGrid: maybe\n' }; t.sync.typed(); await t.sync.rest();
  assert.deepEqual(t.status, { is: 'mistakes', mistakes: [{ file: SETTINGS, line: 1, text: 'showGrid wants yes or no' }] });
  assert.deepEqual(t.graph, before);
});
test('without the file the graph keeps its settings', async () => {
  const t = await table('', PAPER), { [SETTINGS]: _, ...rest } = t.files;
  t.files = rest; t.sync.typed(); await t.sync.rest(); await t.sync.restart(); await t.sync.rest();
  assert.deepEqual([t.graph.graph, t.graph.randomSeed], [PAPER.graph, 'abc']);
});
test('the paper moves while the file is being changed: both stay', async () => {
  const t = await table('', PAPER);
  t.files = { ...t.files, [SETTINGS]: t.files[SETTINGS]!.replace('showGrid: no', 'showGrid: yes') }; t.sync.typed();
  t.graph.graph = { ...t.graph.graph, viewport: { xmin: 5, ymin: -1, xmax: 9, ymax: 1 } };
  void t.sync.edited(structuredClone(t.graph), null); await t.sync.rest();
  assert.equal(t.files[SETTINGS], 'viewport: x 5 to 9, y -1 to 1\nshowGrid: yes\nrandomSeed: "abc"\n');
  assert.equal(t.graph.graph.showGrid, true); assert.deepEqual(t.graph.graph.viewport, { xmin: 5, ymin: -1, xmax: 9, ymax: 1 });
});
test('a deleted settings file comes back whole, and nothing is lost', async () => {
  const t = await table('', PAPER), { [SETTINGS]: _, ...rest } = t.files;
  t.files = rest; t.sync.typed(); await t.sync.rest();
  t.graph.graph = { ...t.graph.graph, viewport: { xmin: 5, ymin: -1, xmax: 9, ymax: 1 } }; await t.edit(() => {});
  assert.equal(t.files[SETTINGS], 'viewport: x 5 to 9, y -1 to 1\nshowGrid: no\nrandomSeed: "abc"\n');
  await t.type('num a = 4\n'); assert.equal(t.graph.graph.showGrid, false);
});
test('moved by hand while a change of the code is on its way: the answer brings it, and it is written', async () => {
  const t = await table('', PAPER), hooks = (t.sync as unknown as { hooks: { apply(g: Graph, c: string[] | 'all'): Promise<Graph> } }).hooks, put = hooks.apply;
  hooks.apply = (g, c) => { t.graph.graph = { ...t.graph.graph, viewport: { xmin: 5, ymin: -1, xmax: 9, ymax: 1 } }; t.graph.expressions = { list: [{ ...t.graph.expressions.list[0]!, latex: 'a=3' }] }; hooks.apply = put; return put(g, c); };
  t.files = { ...t.files, [SETTINGS]: t.files[SETTINGS]!.replace('showGrid: no', 'showGrid: yes'), 'main.plot': t.text + 'num b = 2\n' }; t.sync.typed(); await t.sync.rest();
  // the graph tells of it when it rests
  await t.edit(() => {});
  assert.equal(t.files[SETTINGS], 'viewport: x 5 to 9, y -1 to 1\nshowGrid: yes\nrandomSeed: "abc"\n');
  assert.equal(t.text, 'num a = 3\nnum b = 2\n'); assert.equal(t.graph.graph.showGrid, true);
  assert.deepEqual(t.latex(), ['a=3', 'b=2']);
});

// ---- the other calculators of Desmos: graphs made with the real tools (tests/graphs)
const recorded = (name: string): Graph => JSON.parse(readFileSync(new URL(`../../tests/graphs/${name}.json`, import.meta.url), 'utf8'));
const CONSTRUCTING = { viewport: { xmin: -10, xmax: 10, ymin: -8, ymax: 8 }, showGrid: false, showXAxis: false, showYAxis: false, degreeMode: true, product: 'geometry-calculator', measureAnglesInDegrees: true };
const paperOnly = (): Graph => ({ version: 11, graph: structuredClone(CONSTRUCTING), expressions: { list: [{ type: 'folder', id: CONSTRUCTION, title: 'geometry', secret: true }, { type: 'expression', id: '1', color: '#c74440' }] } });

for (const name of ['geometry-tools', 'geometry-moves', 'space']) test(`a graph of another calculator becomes code and stays as it is: ${name}`, async () => {
  const t = new Table(recorded(name)), was = structuredClone(t.graph);
  void t.sync.opened(t.graph, null); await t.sync.rest();
  assert.equal(t.status.is, 'same');
  assert.match(t.files['graph.settings']!, new RegExp(`^product: "${was.graph.product}"\n`));
  assert.equal(t.applies.length, 0);
  await t.type(t.text + '\nquote "one more"\n');
  assert.equal(t.applies.length, 1);
  assert.deepEqual(t.graph.expressions.list.filter(e => e.text !== 'one more').map(e => [e.id, e.latex]), was.expressions.list.filter(e => e.latex || e.type !== 'expression').map(e => [e.id, e.latex]));
});

test('an empty page of Desmos Geometry: code, and what the tools make', async () => {
  const t = await table('', paperOnly());
  assert.equal(t.text, ''); assert.match(t.files['graph.settings']!, /^product: "geometry-calculator"\nviewport: /);
  await t.type('construction\n    point A = (0, 0)\n    point B = (3, 0)\n    var side = segment(A, B)\n');
  assert.equal(t.status.is, 'same');
  const drawn = t.graph.expressions.list.filter(e => e.folderId === CONSTRUCTION);
  assert.equal(drawn.length, 3);
  // a point set with the tool
  await t.edit((_, list) => list.push({ type: 'expression', id: '77', latex: '\\token{77}=\\left(1,2\\right)', color: '#6042a6', folderId: CONSTRUCTION }));
  assert.match(t.text, /\n {4}point point77 = \(1, 2\)\n/);
  assert.deepEqual(t.loose, []);
  // and taken away
  await t.edit((_, list) => list.splice(list.findIndex(e => e.id === '77'), 1));
  assert.doesNotMatch(t.text, /point77/);
  assert.equal(t.graph.graph.product, 'geometry-calculator');
});

test('a deleted settings file doesn’t make another calculator’s program of it', async () => {
  const t = await table('', paperOnly());
  t.files = { 'main.plot': '' };
  await t.type('construction\n    point A = (0, 0)\n    var ring = circle(A, 2)\n');
  assert.equal(t.status.is, 'same');
  assert.equal(t.graph.graph.product, 'geometry-calculator');
});

test('a program for another calculator is refused', async () => {
  const t = await table('point A = (1, 2)\n', paperOnly()), was = structuredClone(t.graph);
  t.files = { ...t.files, 'graph.settings': 'showGrid: yes\n' };
  await t.type('point A = (1, 3)\n');
  assert.equal(t.status.is, 'refused'); assert.match((t.status as { why: string }).why, /product: "geometry-calculator"/);
  assert.deepEqual(t.graph, was);
});

test('turning a graph in space is a line of its settings', async () => {
  const t = await table('z = x * y\n', { version: 11, graph: { viewport: { xmin: -5, xmax: 5, ymin: -5, ymax: 5, zmin: -5, zmax: 5 }, product: 'graphing-3d', threeDMode: true }, expressions: { list: [] } });
  assert.equal(t.status.is, 'same'); assert.deepEqual(t.latex(), ['z=x\\cdot y']);
  assert.match(t.files['graph.settings']!, /^viewport: x -5 to 5, y -5 to 5, z -5 to 5$/m);
  await t.edit(() => { t.graph.graph.worldRotation3D = [1, 0, 0, 0, 0.70710678118, -0.70710678118, 0, 0.70710678118, 0.70710678118]; });
  assert.match(t.files['graph.settings']!, /^worldRotation3D: 1, 0, 0, 0, 0.707107, -0.707107, 0, 0.707107, 0.707107$/m);
  const n = t.applies.length;
  await t.edit(() => {}); assert.equal(t.applies.length, n);
  await t.type('z = x * y + 1\n');
  assert.equal(t.graph.graph.worldRotation3D![4 as never], 0.70710678118);
});
