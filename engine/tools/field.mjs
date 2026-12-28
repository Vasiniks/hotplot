// What keys.mjs and presses.mjs both need of the page: the middle one of three expressions, its field, and the field's tree as text.
export function helpers() {
  window.canon = m => {
    const M = m.debugGetModel(), { head: h, anchor: a } = M.selection;
    const node = n => {
      switch (n.type) {
        case 'char': return n.latex.length > 1 && /[a-zA-Z]$/.test(n.latex) ? n.latex + ' ' : n.latex;
        case 'supsub': return (n.sub ? `_{${row(n.sub)}}` : '') + (n.sup ? `^{${row(n.sup)}}` : '');
        case 'frac': return `\\frac{${row(n.num)}}{${row(n.den)}}`;
        case 'binom': return `\\binom{${row(n.num)}}{${row(n.den)}}`;
        case 'sqrt': return '\\sqrt' + (n.index ? `[${row(n.index)}]` : '') + `{${row(n.radicand)}}`;
        case 'summation': return `${n.kind}_{${row(n.sub)}}^{${row(n.sup)}}`;
        case 'percentof': return '%of ';
        case 'brackets': return (n.ghostSide === 'left' ? '°' : '') + n.leftSymbol + row(n.middle) + n.rightSymbol + (n.ghostSide === 'right' ? '°' : '');
        case 'matrix': return `#${n.numCols}[${n.children.map(row).join('&')}]`;
        case 'style-cmd': return `${n.val}{${row(n.arg)}}`;
        default: return '?' + n.type;
      }
    };
    const row = g => {
      let o = '';
      for (let i = 0; i <= g.children.length; i++) {
        if (h.group === g && h.index === i) o += '▌';
        else if (a.group === g && a.index === i) o += '▐';
        if (i < g.children.length) o += node(g.children[i]);
      }
      return o;
    };
    return row(M.root);
  };
  window.field = () => document.querySelector('[expr-id="2"] .dcg-mq-editable-field')?._mqMathFieldInstance;
  window.begin = async latex => {
    Calc.setState({ version: 11, graph: { viewport: { xmin: -10, xmax: 10, ymin: -10, ymax: 10 } }, expressions: { list: [{ type: 'expression', id: '1', latex: 'p' }, { type: 'expression', id: '2', latex }, { type: 'expression', id: '3', latex: 'q' }] } });
    Calc.controller.dispatch?.({ type: 'set-focus-location', location: { type: 'expression', id: '2' } });
    await new Promise(r => requestAnimationFrame(() => setTimeout(r, 0)));
    return field() ? canon(field()) : null;
  };
}
