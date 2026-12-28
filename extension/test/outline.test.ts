import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import { bare, blockAt, callAt, context, difference, inTexts, locals, longLists, outline, uses } from '../src/editor/outline.ts';

const PROGRAM = `# comment
num money = 4
    slider: 0 to 10

"Things that move"
    point ball = (money, 2)
        show: yes
    color sky = rgb(1, 2, 3)
    var both = sky
    area(r, h) =
        half = r / 2
        half * h

part button(text, place = (0, 0))
    point spot = place
        label: text

button("Buy", (1, 2))
sequence pay
    money -> money + 1
    wait 300 ms

action buy
    money -> money - 1
y = sin(x)
"ring": x^2 + y^2 = 9
"a note"
ticker
    money -> money + 1
flowers = [(k, k^2) for k = [1...9], j = [1...2]]
`;

test('blocks, their kinds and homes', () => {
  const got = outline(PROGRAM).map(b => [b.from, b.to, b.kind, b.name ?? b.title, b.home?.title ?? '']);
  assert.deepEqual(got, [
    [2, 3, 'value', 'money', ''], [5, 12, 'folder', 'Things that move', ''], [6, 7, 'shown', 'ball', 'Things that move'],
    [8, 8, 'color', 'sky', 'Things that move'], [9, 9, 'color', 'both', 'Things that move'], [10, 12, 'function', 'area', 'Things that move'],
    [14, 16, 'part', 'button', ''], [15, 16, 'value', 'spot', 'button(text, place)'], [18, 18, 'shown', 'button("Buy", (1, 2))', ''],
    [19, 21, 'sequence', 'pay', ''], [23, 24, 'action', 'buy', ''], [25, 25, 'shown', 'y = sin(x)', ''], [26, 26, 'shown', 'ring', ''],
    [27, 27, 'note', 'a note', ''], [28, 29, 'action', 'ticker', ''], [30, 30, 'value', 'flowers', '']]);
});

test('the column of every name is where the name stands', () => {
  const lines = PROGRAM.split('\n');
  for (const b of outline(PROGRAM)) if (b.name) assert.equal(lines[b.from - 1]!.substr(b.column - 1, b.name.length), b.name);
});

test('names that hold only inside a block', () => {
  const blocks = outline(PROGRAM), at = (line: number) => locals(PROGRAM, blockAt(blocks, line)).map(l => `${l.name}:${l.what}:${l.line}:${l.column}`);
  assert.deepEqual(at(12), ['r:parameter:10:10', 'h:parameter:10:13', 'half:local variable:11:9']);
  assert.deepEqual(at(16), ['text:parameter:14:13', 'place:parameter:14:19']);
  assert.deepEqual(at(30).map(x => x.split(':').slice(0, 2).join()), ['k,loop variable', 'j,loop variable']);
});

test('uses, not in comments or texts, but in the holes of texts', () => {
  assert.deepEqual(uses('a = 1 # a\nb = "a ${a}" + ab + a', 'a'), [{ line: 1, column: 1 }, { line: 2, column: 10 }, { line: 2, column: 21 }]);
});

test('calls and contexts', () => {
  assert.deepEqual(callAt('x = button("a, b", (1, 2), '), { name: 'button', argument: 2 });
  assert.deepEqual(callAt('x = f([1, 2'), null);
  assert.equal(callAt('x = f(1)'), null);
  assert.equal(context('a = 3 # no'), 'comment');
  assert.equal(context('label: "money: '), 'text');
  assert.equal(context('label: "money: ${mo'), 'hole');
  assert.equal(context('label: "money" + '), 'code');
  assert.equal(context('label: "money"'), 'code');
  assert.equal(bare('a = "x # y" # z').length, 'a = "x # y" # z'.length);
});

test('texts over several lines', () => {
  const text = 'quote\n    "START a = 1\n\n    end"\nvar a = 1\npoint p = (a, 0)\n    label: "x ${a}\n        b = ${a}"\n    show: yes\nquote "one\n    a -> 2"\nnum b = a\n';
  assert.deepEqual(outline(text).map(b => [b.from, b.to, b.kind, b.title]),
    [[1, 4, 'note', 'START a = 1'], [5, 5, 'value', 'a'], [6, 9, 'shown', 'p'], [10, 11, 'note', 'one'], [12, 12, 'value', 'b']]);
  assert.deepEqual(uses(text, 'a'), [{ line: 5, column: 5 }, { line: 6, column: 12 }, { line: 7, column: 17 }, { line: 8, column: 15 }, { line: 12, column: 9 }]);
  assert.deepEqual(locals(text, outline(text)[2]!), []);
  // half typed: it ends where a line stands too far left
  assert.deepEqual(outline('p = (1, 0)\n    label: "no end\n    color: red\nb = 2\n').map(b => [b.from, b.to, b.name]), [[1, 3, 'p'], [4, 4, 'b']]);
  assert.deepEqual(inTexts(['quote "a', 'b = 1']), [false, false]);
  assert.deepEqual(inTexts(['"a', '    b', '', '    c"', 'x = "y" # "']), [false, true, true, true, false]);
  assert.deepEqual(outline('folder "f"\n    quote\n        "a\n        b"\n    c = 1\n').map(b => b.kind), ['folder', 'note', 'value']);
});

test('long lists', () => {
  const line = 'a = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]', [from, to, n] = longLists(line)[0]!;
  assert.equal(line.slice(from - 1, to - 1), ' 4, 5, 6, 7, 8, 9, 10, 11');
  assert.equal(n, 11);
  assert.deepEqual(longLists('a = [1, 2, 3]'), []);
});

test('the smallest change', () => {
  assert.equal(difference('abc', 'abc'), null);
  assert.deepEqual(difference('money = 4', 'money = 5'), [8, 9, '5']);
  assert.deepEqual(difference('aa', 'aaa'), [2, 2, 'a']);
});

test('every example is read without gaps', () => {
  const folder = new URL('../../hotplot/playground/examples/', import.meta.url);
  for (const f of readdirSync(folder)) if (f.endsWith('.plot')) {
    const text = readFileSync(new URL(f, folder), 'utf8'), blocks = outline(text), lines = text.split(/\r?\n/);
    lines.forEach((line, i) => { if (/\S/.test(line) && !/^\s*#(?!#)/.test(line)) assert.ok(blockAt(blocks, i + 1), `${f}:${i + 1}: ${line}`); });
    for (const b of blocks) if (b.name) assert.equal(lines[b.from - 1]!.substr(b.column - 1, b.name.length), b.name, `${f}:${b.from}`);
  }
});
