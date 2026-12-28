// Small helps while typing: \phi becomes φ, Enter after "= sum" lays out its lines, formulas copied from Desmos become Hotplot.
import type { editor } from 'monaco-editor/editor';
import { KeyCode, Range } from 'monaco-editor/editor';
import { ask, type Words } from '../compiler/client.ts';
import { context, opening } from './outline.ts';

interface Snippets { insert(text: string): void }

export function helpTyping(view: editor.IStandaloneCodeEditor, words: Words, tell: (text: string) => void) {
  const signs = words.signs, names = Object.keys(signs), snippet = (text: string) => (view.getContribution('snippetController2') as unknown as Snippets).insert(text);
  const before = () => { const p = view.getPosition()!; return view.getModel()!.getLineContent(p.lineNumber).slice(0, p.column - 1); };

  const inText = () => opening(view.getModel()!.getLinesContent(), view.getPosition()!.lineNumber);

  /** `over`: the word has ended, so \sin can no longer become \sinh */
  const sign = (over: boolean, text: string, line: number) => {
    const m = text.match(/\\([A-Za-z]+)$/);
    if (!m || !Object.hasOwn(signs, m[1]!) || context(inText() + text) !== 'code' || !over && names.some(n => n !== m[1] && n.startsWith(m[1]!))) return;
    view.executeEdits('sign', [{ range: new Range(line, text.length - m[0].length + 1, line, text.length + 1), text: signs[m[1]!]! }]);
  };
  view.onDidChangeModelContent(e => {
    const c = e.changes[0];
    if (e.isUndoing || e.isRedoing || e.isFlush || e.changes.length !== 1 || !c || c.rangeLength || !/^(?:[^\n]|\(\)|\[\])$/.test(c.text)) return;
    const { lineNumber, startColumn } = { ...c.range, lineNumber: c.range.startLineNumber }, text = view.getModel()!.getLineContent(lineNumber);
    if (!text.includes('\\')) return;
    // not inside of the change that is being told
    queueMicrotask(() => { if (/[A-Za-z]/.test(c.text)) sign(false, text.slice(0, startColumn), lineNumber); else sign(true, text.slice(0, startColumn - 1), lineNumber); });
  });

  view.onKeyDown(e => {
    if (e.keyCode !== KeyCode.Enter || e.ctrlKey || e.metaKey || e.altKey || e.shiftKey || !view.getSelection()?.isEmpty()) return;
    if (document.querySelector('.suggest-widget.visible')) return;
    const p = view.getPosition()!, text = before(), whole = view.getModel()!.getLineContent(p.lineNumber);
    if (whole.slice(p.column - 1).trim()) return;
    const next = p.lineNumber < view.getModel()!.getLineCount() ? view.getModel()!.getLineContent(p.lineNumber + 1) : '';
    const under = next.search(/\S/) > text.search(/\S/), sum = text.match(/= *(sum|product|integral) *$/);
    if (under) return;
    const lay = (t: string) => { e.preventDefault(); e.stopPropagation(); snippet(t); };
    if (sum) lay(`\n    lower: ${sum[1] === 'integral' ? '${1:t} = ${2:0}' : '${1:k} = ${2:1}'}\n    upper: \${3:10}\n    of: $0`);
    else if (/^ *ticker *$/.test(text)) lay('\n    period: ${1:20}\n    $0');
  });

  view.getContainerDomNode().addEventListener('paste', e => {
    const text = e.clipboardData?.getData('text/plain') ?? '', model = view.getModel(), s = view.getSelection();
    if (!model || !s || !/\\left|\\frac|\\operatorname|\\cdot|\\right|_\{\w+\}|\\to\b/.test(text) || context(inText() + before()) !== 'code') return;
    e.preventDefault(); e.stopPropagation();
    const version = model.getVersionId(), put = (t: string) => { view.pushUndoStop(); view.executeEdits('paste', [{ range: s, text: t }]); view.pushUndoStop(); };
    ask('from_desmos', { text }).then(r => {
      if (model.getVersionId() !== version) return;
      put(r.text.trimEnd().split('\n').join('\n' + (before().match(/^ *$/)?.[0] ?? '')));
      tell(r.left ? `Pasted from Desmos; ${r.left} ${r.left === 1 ? 'line' : 'lines'} kept as latex` : 'Pasted from Desmos as Hotplot');
    }, () => put(text));
  }, true);
}
