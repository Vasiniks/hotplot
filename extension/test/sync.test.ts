// The sync against the real compiler (python -m, one process for all questions) and a stand-in for Desmos.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import type { Files, Program, Told, WrittenBack } from '../src/compiler/client.ts';
import type { Loose, Saved, Status } from '../src/editor/sync.ts';
import { Sync } from '../src/editor/sync.ts';
import type { Graph, Item } from '../src/shared/graph.ts';
import { merged } from '../src/shared/graph.ts';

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
  const t = await table('number a = 3\nnumber b = 4\n');
  assert.deepEqual(t.latex(), ['a=3', 'b=4']);
  await t.type('# hello\nnumber a = 3\nnumber b = 5\nnumber c = 1\n');
  assert.deepEqual(t.latex(), ['a=3', 'b=5', 'c=1']);
  assert.deepEqual(t.applies.at(-1), ['src-b', 'src-c']);
  const n = t.applies.length;
  await t.type('# another comment\nnumber a = 3\nnumber b = 5\nnumber c = 1\n');
  assert.equal(t.applies.length, n);
  assert.equal(t.status.is, 'same');
});

test('the graph into the code', async () => {
  const t = await table('number a = 3   # mine\nnumber b = a + 1\n');
  await t.edit(find => { find('a=').latex = 'a=7'; });
  assert.equal(t.text, 'number a = 7   # mine\nnumber b = a + 1\n');
  assert.equal(t.status.is, 'same');
  await t.type(t.text + 'number c = 1\n');
  assert.deepEqual(t.latex(), ['a=7', 'b=a+1', 'c=1']);
});

test('a formula typed in the graph stays the same item afterwards', async () => {
  const t = await table('number a = 3\n');
  await t.edit((_, list) => { list.push({ id: '17', type: 'expression', latex: '', color: '#2d70b3' }); });
  assert.equal(t.text, 'number a = 3\n');
  assert.deepEqual(t.loose, []);
  await t.edit(find => { find('').id; t.graph.expressions.list[1]!.latex = 'k=5'; });
  assert.equal(t.text, 'number a = 3\nnumber k = 5\n');
  await t.edit(find => { find('k=').latex = 'k=6'; });
  assert.equal(t.text, 'number a = 3\nnumber k = 6\n');
  await t.type('number a = 3\nnumber k = 8\n');
  assert.deepEqual(t.graph.expressions.list.map(e => [e.id, e.latex]), [['src-a', 'a=3'], ['17', 'k=8']]);
  await t.type('number a = 3\n');
  assert.deepEqual(t.latex(), ['a=3']);
});

test('what a running game writes stays out of the code, and new code leaves it', async () => {
  const text = 'number money = 4\nnumber price = 2\naction buy\n    money -> money - price\n', t = await table(text);
  await t.edit(find => { find('m_{oney}').latex = 'm_{oney}=1'; });
  assert.equal(t.text, text);
  await t.type(text.replace('price = 2', 'price = 3'));
  assert.deepEqual(t.latex().slice(0, 2), ['m_{oney}=1', 'p_{rice}=3']);
  void t.sync.restart(); await t.sync.rest();
  assert.equal(t.latex()[0], 'm_{oney}=4');
});

test('changes in the graph while the code has a mistake come in when it is fixed', async () => {
  const t = await table('number a = 3\nnumber b = 4\n');
  await t.type('number a = 3\nnumber b = 4 +\n');
  assert.equal(t.status.is, 'mistakes');
  assert.deepEqual(t.latex(), ['a=3', 'b=4']);
  await t.edit(find => { find('a=').latex = 'a=9'; });
  assert.equal(t.text, 'number a = 3\nnumber b = 4 +\n');
  await t.type('number a = 3\nnumber b = 5\n');
  assert.equal(t.text, 'number a = 9\nnumber b = 5\n');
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
  await t.type('number b = 1\n');
  assert.deepEqual(t.latex(), ['a=3']);
  assert.equal(t.saved, null);
  void t.sync.restart(); await t.sync.rest();
  assert.deepEqual(t.latex(), ['b=1']);
});
