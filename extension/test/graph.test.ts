import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Graph, Item } from '../src/shared/graph.ts';
import { changes, defines, merged, own, settled, written } from '../src/shared/graph.ts';

const graph = (list: Partial<Item>[], ticker?: Record<string, unknown>): Graph =>
  ({ version: 11, graph: { zoom: 1 }, expressions: { list: list.map(e => ({ type: 'expression', ...e }) as Item), ...(ticker ? { ticker } : {}) } });

test('what an item defines', () => {
  assert.equal(defines({ id: '1', type: 'expression', latex: 'm_{oney}=4' }), 'm_{oney}');
  assert.equal(defines({ id: '1', type: 'expression', latex: 'f\\left(x\\right)=x' }), 'f');
  assert.equal(defines({ id: '1', type: 'expression', latex: '\\phi=2' }), '\\phi');
  assert.equal(defines({ id: '1', type: 'expression', latex: 'x^2+1' }), null);
});

const base = graph([{ id: 'm', latex: 'm_{oney}=4' }, { id: 's', latex: 's=1', slider: {} }, { id: 'a', latex: 'b=\\left(m_{oney}\\to m_{oney}-1,\\phi\\to 2\\right)' }, { id: 'f', type: 'folder', collapsed: true }]);

test('variables that actions write', () => assert.deepEqual([...written(base)].sort(), ['\\phi', 'm_{oney}']));

test('a running graph is no change of the program', () => {
  const now = structuredClone(base), [m, s, , f] = now.expressions.list as [Item, Item, Item, Item];
  m.latex = 'm_{oney}=1'; s.slider = { isPlaying: true }; s.latex = 's=1.7'; delete f.collapsed;
  assert.deepEqual(changes(base, settled(base, now, null)), { changed: [], added: [], removed: [], ticker: false });
});

test('a value typed by hand is one, also when an action writes it', () => {
  const now = structuredClone(base);
  now.expressions.list[0]!.latex = 'm_{oney}=9'; now.expressions.list[1]!.latex = 's=3';
  assert.deepEqual(changes(base, settled(base, now, 'm')).changed, ['m', 's']);
  assert.deepEqual(changes(base, settled(base, now, null)).changed, ['s']);
});

test('new code leaves the values that run', () => {
  const running = structuredClone(base);
  running.expressions.list[0]!.latex = 'm_{oney}=1';
  const program = graph([{ id: 'm', latex: 'm_{oney}=4', folderId: 'f' }, { id: 's', latex: 's=2' }, { id: 'n', latex: 'n=1' }], { handlerLatex: 'm\\to 1' });
  const out = merged(running, program, new Set(['s', 'n', 'ticker']));
  assert.deepEqual(out.expressions.list.map(e => [e.id, e.latex, e.folderId]), [['m', 'm_{oney}=1', 'f'], ['s', 's=2', undefined], ['n', 'n=1', undefined]]);
  assert.equal(out.expressions.ticker!.handlerLatex, 'm\\to 1');
  assert.deepEqual(merged(running, program, 'all').expressions, program.expressions);
  assert.deepEqual(merged(running, program, 'all').graph, running.graph);
});

test('what DesModder keeps in a graph is no code, and stays', () => {
  const pins = { id: 'dsm-metadata', type: 'text', text: '{"version":2}', secret: true };
  const running = graph([{ id: 'a', latex: 'a=1' }, pins]), program = graph([{ id: 'a', latex: 'a=1' }, { id: 'b', latex: 'b=2' }]);
  assert.deepEqual(own(running).expressions.list.map(e => e.id), ['a']);
  assert.deepEqual(merged(running, program, new Set(['b'])).expressions.list.map(e => e.id), ['a', 'b', 'dsm-metadata']);
  assert.deepEqual(merged(running, program, 'all').expressions.list.at(-1), pins);
});
