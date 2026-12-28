// What is drawn over the text: values beside the lines, the mark of each block's kind (dark: a line along it, light: a dot at its start), long lists shortened, a flash where something changed.
import type { editor } from 'monaco-editor/editor';
import { editor as monaco, Range } from 'monaco-editor/editor';
import type { Shown } from '../shared/protocol.ts';
import { longLists } from './outline.ts';
import type { Project } from './project.ts';

type Editor = editor.IStandaloneCodeEditor;
const FAR = monaco.TrackedRangeStickiness.NeverGrowsWhenTypingAtEdges;

export class Decorations {
  private values: editor.IEditorDecorationsCollection;
  private kinds: editor.IEditorDecorationsCollection;
  private lists: editor.IEditorDecorationsCollection;
  private readonly view: Editor;
  private readonly project: Project;
  tint = false;

  constructor(view: Editor, project: Project) {
    this.view = view; this.project = project;
    [this.values, this.kinds, this.lists] = [view.createDecorationsCollection(), view.createDecorationsCollection(), view.createDecorationsCollection()];
    view.onMouseDown(e => {
      if (e.target.element?.classList.contains('hp-more') && e.target.position) view.setPosition(e.target.position);
    });
  }

  /** lines you see that make exactly one item: [line, id] */
  seen(): [number, string][] {
    const model = this.view.getModel();
    if (!model || !this.project.program) return [];
    const file = this.project.fileOf(model), at = new Map<number, string>();
    for (const [id, [f, line, shared]] of Object.entries(this.project.program.ids)) if (f === file && !shared) { const now = this.project.lineNow(f, line); if (now) at.set(now, id); }
    return this.view.getVisibleRanges().flatMap(r => Array.from({ length: r.endLineNumber - r.startLineNumber + 1 }, (_, i) => r.startLineNumber + i)).filter(n => at.has(n)).map(n => [n, at.get(n)!]);
  }

  showValues(at: [number, string][], values: Map<string, Shown>) {
    const model = this.view.getModel();
    if (!model) return;
    this.values.set(at.flatMap(([line, id]) => {
      const v = values.get(id);
      if (!v || line > model.getLineCount()) return [];
      const text = model.getLineContent(line), said = text.replace(/#.*$/, '').split('=').at(-1)!.trim();
      if (!v.error && (said === v.text || said === `(${v.text})`)) return [];
      const end = model.getLineMaxColumn(line);
      return [{ range: new Range(line, end, line, end), options: { showIfCollapsed: true, after: { content: (v.error ? '' : '= ') + v.text, inlineClassName: v.error ? 'hp-value-wrong' : 'hp-value', cursorStops: monaco.InjectedTextCursorStops.None } } }];
    }));
  }

  showKinds() {
    const model = this.view.getModel();
    if (!model) return;
    this.kinds.set(this.project.blocks(model).filter(b => b.kind !== 'folder' && b.kind !== 'part').flatMap(b => [{
      range: new Range(b.from, 1, b.to, 1),
      options: { isWholeLine: true, linesDecorationsClassName: `hp-kind hp-${b.kind}-kind`, ...(this.tint ? { className: `hp-tint hp-${b.kind}-kind` } : {}) },
    }, { range: new Range(b.from, 1, b.from, 1), options: { linesDecorationsClassName: `hp-dot hp-${b.kind}-kind` } }]));
  }

  /** lists of more than ten entries show three, except where the cursor is */
  shortenLists(on: boolean) {
    const model = this.view.getModel();
    if (!model) return;
    const here = new Set((this.view.getSelections() ?? []).flatMap(s => Array.from({ length: Math.min(s.endLineNumber - s.startLineNumber, 500) + 1 }, (_, i) => s.startLineNumber + i)));
    this.lists.set(!on ? [] : model.getLinesContent().flatMap((text, i) => text.length < 25 || here.has(i + 1) ? [] : longLists(text).map(([from, to, n]) => ({
      range: new Range(i + 1, from, i + 1, to),
      options: { stickiness: FAR, inlineClassName: 'hp-gone', inlineClassNameAffectsLetterSpacing: true, before: { content: ` … ${n - 3} more`, inlineClassName: 'hp-more', inlineClassNameAffectsLetterSpacing: true } },
    }))));
  }

  flash(from: number, to: number) {
    const c = this.view.createDecorationsCollection([{ range: new Range(from, 1, to, 1), options: { isWholeLine: true, className: 'hp-flash' } }]);
    setTimeout(() => c.clear(), 1500);
  }
}
