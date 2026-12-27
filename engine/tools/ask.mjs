// The value of every formula of a graph, as the real Desmos has it now. The parts of an item (a picture's center ...) and what a click
// or a tick would set are asked as definitions of their own; there `index` is 1 and `dt` is 16.
const PARTS = { image: ['center', 'width', 'height', 'angle', 'opacity', 'mask'], expression: ['colorLatex', 'fillOpacity', 'lineOpacity', 'pointOpacity', 'pointSize', 'labelSize', 'labelAngle'] };
const plain = l => l.replaceAll('\\operatorname{index}', 'I_{qprobe}').replaceAll('\\operatorname{dt}', 'D_{qprobe}');

/** [[name, latex], ...] of everything that is no definition */
export function probesOf(state) {
  const probes = [], ask = (name, latex) => { if (typeof latex === 'string' && latex !== '') probes.push([name, plain(latex)]); };
  for (const e of state.expressions.list) {
    for (const p of PARTS[e.type] || []) ask(`item ${e.id} ${p}`, e[p]);
    if (e.clickableInfo && e.clickableInfo.enabled) ask(`item ${e.id} click`, e.clickableInfo.latex);
  }
  const ticker = state.expressions.ticker || {};
  ask('ticker', ticker.handlerLatex);
  if (ticker.handlerLatex) ask("ticker's minimum step", ticker.minStepLatex || '0');
  return probes;
}

const known = state => state.expressions.list.filter(e => e.type === 'expression' && e.latex).map(({ id, latex }) => ({ id, latex }));

/** the definitions of the graph that is loaded, as they are now */
export async function definitions(d, state) {
  const values = await d.page.evaluate(list => {
    const out = {}, analysis = Calc.expressionAnalysis;                        // (each look at it builds it anew)
    for (const e of list) {
      const m = Calc.controller.getItemModel(e.id);
      // a function that doesn't use its parameters has a value too: not here
      if (/^(?:\\ |\s)*(?:\\[A-Za-z]+|[A-Za-z])(?:_\{\w+\}|_\w)?\\left\(/.test(e.latex) && /^[^=]*\\right\)=/.test(e.latex)) { out[`function ${e.id}`] = { none: 'a function' }; continue; }
      const name = m.formula && m.formula.assignment || (e.latex.match(/^(?:\\ |\s)*((?:\\[A-Za-z]+|[A-Za-z])(?:_\{\w+\}|_\w)?)=/) || [])[1] || `item ${e.id}`;
      out[name] = valueOf_(e.id, analysis);
    }
    return out;
  }, known(state));
  return actionsOf(values);
}
function actionsOf(values) {
  for (const v of Object.values(values)) if (v.type === 5) v.value = Object.fromEntries(Object.values(v.value.updateRules).flatMap(r => Object.entries(r)));
  return values;
}

/** Loads the graph `state`, the ticker standing still, and asks everything (READ is in d's page): {name: {type, value} | {error} | {none}} */
export async function askAll(d, state) {
  const probes = probesOf(state);
  const asked = JSON.parse(JSON.stringify(state));
  if (asked.expressions.ticker) asked.expressions.ticker.playing = false;
  asked.expressions.list.push({ type: 'expression', id: 'qi', latex: 'I_{qprobe}=1' }, { type: 'expression', id: 'qd', latex: 'D_{qprobe}=16' },
    ...probes.map(([, latex], i) => ({ type: 'expression', id: 'q' + i, latex: `Q_{probe${i}}=${latex}`, hidden: true })));
  await d.page.evaluate(async asked => {
    Calc.setState(asked);
    const ids = asked.expressions.list.filter(e => e.type === 'expression' && e.latex).map(e => e.id);
    // until every item has an answer
    for (let k = 0, before = -1, same = 0; k < 600 && same < 5; k++) {
      await settled();
      const a = Calc.expressionAnalysis, n = ids.filter(id => a[id]).length;
      if (n === ids.length) break;
      same = n === before ? same + 1 : 0;                                     // some never get one
      before = n;
      await new Promise(r => setTimeout(r, 100));
    }
    await settled();
  }, asked);
  const parts = await d.page.evaluate(probes => { const a = Calc.expressionAnalysis; return Object.fromEntries(probes.map(([name], i) => [name, valueOf_('q' + i, a)])); }, probes);
  return { ...await definitions(d, state), ...actionsOf(parts) };
}

export function countOf(values) {
  const n = Object.values(values), count = f => n.filter(f).length;
  return `${n.length} formulas: ${count(v => 'value' in v)} with a value, ${count(v => 'error' in v)} in error, ${count(v => 'none' in v)} without (functions, curves)`;
}
