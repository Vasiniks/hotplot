/** in the page: every canvas call, a path written out as it was filled or stroked */
export function LISTEN() {
  const P = CanvasRenderingContext2D.prototype, paths = new WeakMap(), own = new WeakMap(), r = x => typeof x === 'number' ? Math.round(x * 1000) / 1000 : x;
  window.calls = [];
  const of = c => { if (!paths.has(c)) paths.set(c, []); return paths.get(c); };
  const parts = ['moveTo', 'lineTo', 'arc', 'closePath', 'rect', 'bezierCurveTo', 'quadraticCurveTo', 'ellipse', 'arcTo'];
  const short = { moveTo: 'M', lineTo: 'L', closePath: 'Z', arc: 'arc', rect: 'rect', bezierCurveTo: 'C', quadraticCurveTo: 'Q', ellipse: 'ell', arcTo: 'arcTo' };
  const over = (proto, name, f) => { const real = proto[name]; proto[name] = function (...a) { f(this, a); return real.apply(this, a); }; };
  over(P, 'beginPath', c => { paths.set(c, []); });
  for (const n of parts) {
    over(P, n, (c, a) => of(c).push(short[n] + a.map(r).join(',')));
    if (Path2D.prototype[n]) over(Path2D.prototype, n, (p, a) => { if (!own.has(p)) own.set(p, []); own.get(p).push(short[n] + a.map(r).join(',')); });
  }
  over(Path2D.prototype, 'addPath', (p, a) => { if (!own.has(p)) own.set(p, []); own.get(p).push('+(' + (own.get(a[0]) || []).join(' ') + ')' + (a[1] ? [a[1].a, a[1].b, a[1].c, a[1].d, a[1].e, a[1].f].map(r) : '')); });
  const note = (name, more) => over(P, name, (c, a) => {
    const m = c.getTransform(), at = [m.a, m.b, m.c, m.d, m.e, m.f].map(r).join(',');
    calls.push([name, more(c, a), `alpha=${r(c.globalAlpha)}`, at === '1,0,0,1,0,0' ? '' : `at=${at}`, c.globalCompositeOperation === 'source-over' ? '' : c.globalCompositeOperation, c.canvas.isConnected ? '' : 'elsewhere'].filter(x => x !== '').join(' | '));
  });
  const written = (c, a) => (a[0] instanceof Path2D ? 'P2D ' + (own.get(a[0]) || []).join(' ') : of(c).join(' '));
  const line = c => `${c.strokeStyle} w=${r(c.lineWidth)} ${c.lineJoin}/${c.lineCap} dash=[${c.getLineDash().map(r)}]${c.lineDashOffset ? '+' + r(c.lineDashOffset) : ''}`;
  note('fill', (c, a) => `${c.fillStyle} ${typeof a.at(-1) === 'string' ? a.at(-1) : ''} | ${written(c, a)}`);
  note('stroke', (c, a) => `${line(c)} | ${written(c, a)}`);
  note('clip', written);
  note('fillRect', (c, a) => `${c.fillStyle} ${a.map(r)}`);
  note('strokeRect', (c, a) => `${line(c)} ${a.map(r)}`);
  note('clearRect', (c, a) => a.map(r).join(','));
  note('fillText', (c, a) => `${JSON.stringify(a[0])} ${a.slice(1).map(r)} ${c.fillStyle} ${c.font} ${c.textAlign}/${c.textBaseline}`);
  note('strokeText', (c, a) => `${JSON.stringify(a[0])} ${a.slice(1).map(r)} ${line(c)} ${c.font}`);
  note('drawImage', (c, a) => [a[0].tagName, a[0].width, a[0].height, ...a.slice(1).map(r)].join(','));
  for (const n of ['save', 'restore']) over(P, n, () => calls.push(n));
}
