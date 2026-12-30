// The files of the open program, and what is known about their names: from the text at once, from the compiler as soon as it has answered.
import { editor, Emitter, Uri } from 'monaco-editor/editor';
import type { Card, Files, Program } from '../compiler/client.ts';
import { FILE } from '../shared/settings.ts';
import { ID } from './language.ts';
import { SETTINGS_ID } from './settings.ts';
import type { Block, Local } from './outline.ts';
import { blockAt, difference, locals, outline } from './outline.ts';

export const MAIN = 'main.plot';
const shown = (file: string) => file.endsWith('.plot') || file === FILE;
type Model = editor.ITextModel;

export interface Found { file: string; block: Block }

export class Project {
  /** what isn't edited here: graph.json, memory.json ... of a program that was made from a graph */
  private rest: Files = {};
  private models = new Map<string, Model>();
  private read = new WeakMap<Model, { version: number; blocks: Block[] }>();
  private readonly changed_ = new Emitter<string>();
  private quiet = 0;
  readonly onEdit = this.changed_.event;
  /** the last program without mistakes, and the text it came from */
  program: Program | null = null;
  private source = new Map<string, string>();
  private moved = new WeakMap<Model, { version: number; from: number; to: number; by: number }>();

  compiled(program: Program) {
    this.program = program;
    this.source = new Map([...this.models].map(([f, m]) => [f, m.getValue()]));
    this.moved = new WeakMap();
  }

  /** where a line of the compiled text is now; null if it was changed since */
  lineNow(file: string, line: number): number | null {
    const model = this.models.get(file), was = this.source.get(file);
    if (!model || was === undefined) return null;
    let m = this.moved.get(model);
    if (m?.version !== model.getVersionId()) {
      const d = difference(was, model.getValue()), at = (n: number) => was.slice(0, n).split('\n').length;
      const [from, to] = d ? [at(d[0]), at(d[1])] : [Infinity, Infinity];
      this.moved.set(model, m = { version: model.getVersionId(), from, to, by: model.getLineCount() - was.split('\n').length });
    }
    return line < m.from ? line : line > m.to ? line + m.by : m.by ? null : line;
  }

  names() { return [...this.models.keys()]; }
  model(file: string) { return this.models.get(file) ?? null; }
  fileOf(model: Model) { return model.uri.path.slice(1); }

  files(): Files { return { ...this.rest, ...Object.fromEntries([...this.models].map(([f, m]) => [f, m.getValue()])) }; }

  /** another program takes the place of this one */
  open(files: Files) {
    for (const m of this.models.values()) m.dispose();
    this.models.clear(); this.rest = {}; this.program = null; this.source.clear();
    if (!(MAIN in files)) files = { [MAIN]: '', ...files };
    for (const [f, text] of Object.entries(files)) if (shown(f)) this.add(f, text); else this.rest[f] = text;
  }

  add(file: string, text: string) {
    const model = editor.createModel(text, file === FILE ? SETTINGS_ID : ID, Uri.from({ scheme: 'hotplot', path: '/' + file }));
    model.updateOptions({ tabSize: 4, insertSpaces: true });
    model.setEOL(editor.EndOfLineSequence.LF);
    model.onDidChangeContent(() => { if (!this.quiet) this.changed_.fire(file); });
    this.models.set(file, model);
    return model;
  }

  delete(file: string) { this.models.get(file)?.dispose(); this.models.delete(file); this.changed_.fire(file); }

  /** new texts, as small edits that Ctrl+Z takes back; not told as an edit when `quiet` */
  write(files: Files, quiet: boolean) {
    if (quiet) this.quiet++;
    try {
      for (const [f, text] of Object.entries(files)) {
        const model = this.models.get(f);
        if (!model) { if (shown(f)) this.add(f, text); else this.rest[f] = text; continue; }
        const d = difference(model.getValue(), text);
        if (!d) continue;
        const [from, to] = [model.getPositionAt(d[0]), model.getPositionAt(d[1])];
        model.pushStackElement();
        model.pushEditOperations(null, [{ range: { startLineNumber: from.lineNumber, startColumn: from.column, endLineNumber: to.lineNumber, endColumn: to.column }, text: d[2] }], () => null);
        model.pushStackElement();
      }
    } finally { if (quiet) this.quiet--; }
  }

  // ---- what stands where
  blocks(model: Model): Block[] {
    const known = this.read.get(model), version = model.getVersionId();
    if (known?.version === version) return known.blocks;
    const blocks = this.fileOf(model) === FILE ? [] : outline(model.getValue());
    this.read.set(model, { version, blocks });
    return blocks;
  }

  blockAt(model: Model, line: number) { return blockAt(this.blocks(model), line); }

  local(model: Model, line: number, name: string): Local | null {
    return this.locals(model, line).find(l => l.name === name) ?? null;
  }
  locals(model: Model, line: number) { return locals(model.getValue(), this.blockAt(model, line)); }

  /** where a name of the program is defined; inside a part, its own names come first */
  find(name: string, near?: { model: Model; line: number }): Found | null {
    let part = near ? this.blockAt(near.model, near.line) : null;
    while (part && part.kind !== 'part') part = part.home;
    let best: Found | null = null;
    for (const [file, model] of this.models) for (const block of this.blocks(model)) {
      if (block.name !== name) continue;
      const home = partOf(block);
      if (home && home === part) return { file, block };
      if (!home || home === block) best ??= { file, block };
    }
    return best;
  }

  /** every name that can be used at a place */
  *visible(model: Model, line: number): Generator<Found> {
    let part = this.blockAt(model, line);
    while (part && part.kind !== 'part') part = part.home;
    for (const [file, m] of this.models) for (const block of this.blocks(m)) {
      if (!block.name) continue;
      const home = partOf(block);
      if (!home || home === block || home === part) yield { file, block };
    }
  }

  type(name: string) { return this.program?.types[name] ?? null; }
  card(name: string): Card | null {
    for (const cards of Object.values(this.program?.parts ?? {})) if (cards[name]) return cards[name];
    return null;
  }
  /** the items a line makes */
  itemsAt(file: string, line: number) { return Object.entries(this.program?.ids ?? {}).filter(([, at]) => at[0] === file && this.lineNow(file, at[1]) === line).map(([id, at]) => ({ id, alone: !at[2] })); }
}

/** the part a block stands in, or is */
function partOf(block: Block) {
  let b: Block | null = block;
  while (b && b.kind !== 'part') b = b.home;
  return b;
}
