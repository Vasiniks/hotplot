// Shows the graph at ?graph=address, or an empty one. ?options={"list":false}: those of `start` (src/web.rs). For tests: window.engine, window.start.
import init, { start } from './dist/engine.js';

const canvas = document.getElementById('graph'), problem = document.getElementById('problem');
const say = text => { problem.textContent = text; problem.hidden = false; canvas.hidden = true; };
const EMPTY = JSON.stringify({ version: 11, graph: { viewport: { xmin: -10, xmax: 10, ymin: -10, ymax: 10 } }, expressions: { list: [{ type: 'expression', id: '1', color: '#c74440' }] } });

try {
  const asked = new URLSearchParams(location.search), from = asked.get('graph');
  const [text] = await Promise.all([from ? fetch(from).then(r => { if (!r.ok) throw new Error(`${from}: ${r.status}`); return r.text(); }) : EMPTY, init()]);
  window.start = start;
  window.engine = await start(canvas, text, asked.get('options') || undefined);
  window.engine.on_error(why => say(`The engine has stopped: ${why}`));
} catch (e) {
  say(e.message || String(e));
}
