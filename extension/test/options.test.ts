import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { allowed, KINDS, OPTIONS, optionsOf, values } from '../src/editor/options.ts';

test('every option a kind offers is explained, and the compiler knows it', () => {
  const cards = new Set(readFileSync('../compiler/src/about/words.txt', 'utf8').split('\n').map(l => l.split(' | ')[0]!)), known = readFileSync('../compiler/src/check.rs', 'utf8') + readFileSync('../compiler/src/graphs.rs', 'utf8');
  for (const o of new Set([...Object.values(KINDS).flatMap(k => k.options), ...Object.keys(OPTIONS)])) {
    assert.ok(OPTIONS[o] && allowed(o), o);
    assert.ok(OPTIONS[o]!.says || cards.has(o), `${o} says nothing`);
    assert.ok(known.includes(`"${o}"`), `the compiler doesn't know ${o}`);
  }
});

test('var has the options of what it is', () => {
  assert.deepEqual(optionsOf('var', ['number', false, null]), KINDS.num!.options);
  assert.deepEqual(optionsOf('var', ['point', true, null]), KINDS.list!.options);
  assert.deepEqual(optionsOf('points', null), KINDS.list!.options);
  assert.deepEqual(optionsOf('var', null), []);
});

test('what an option can be', () => {
  assert.match(values('loopMode'), /- `"PLAY_ONCE"`: to the end/);
  assert.equal(allowed('open'), '`yes` `no`');
  assert.match(values('labelOrientation'), /^Choose from/);
});
