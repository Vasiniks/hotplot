// Keeps code and graph the same. Code that compiles goes into the graph, only what changed; what is changed in the graph goes into the code, and
// only if the code then makes exactly that graph. One thing at a time: everything passes through one queue.
import type { Files, Program, Told, WrittenBack } from '../compiler/client.ts';
import type { Graph } from '../shared/graph.ts';
import { blank, changes, CONSTRUCTION, empty, equal, SETTING, settled } from '../shared/graph.ts';
import { changedSettings, FILE, legible, productOf, rewritten, settingsOf, withSettings } from '../shared/settings.ts';

export interface Loose { id: string; why: string }
export type Status =
  | { is: 'working' }
  | { is: 'same'; items: number }
  | { is: 'mistakes'; mistakes: Told[] }
  | { is: 'apart'; why: string }                              // the code has nothing to do with the graph and leaves it alone
  | { is: 'refused'; why: string };

export interface Compiler {
  compile(files: Files): Promise<Program | { mistakes: Told[] }>;
  back(files: Files, before: Graph, after: Graph): Promise<WrittenBack>;
  import(graph: Graph): Promise<Files>;
}
export interface Code {
  files(): Files;
  open(files: Files): void;
  /** texts the sync wrote itself */
  write(files: Files): void;
}
export interface Saved { files: Files; base: Graph; names: [string, string][] }
export interface Hooks {
  apply(graph: Graph, changed: string[] | 'all'): Promise<Graph>;
  compiled(program: Program): void;
  status(status: Status, loose: Loose[]): void;
  wrote(lines: [string, number][]): void;
  save(saved: Saved): void;
}

export class Sync {
  /** the graph as it read when code and graph were last the same */
  private base: Graph | null = null;
  /** what the program made then */
  private applied: Graph | null = null;
  /** ids of the program that have another name in the graph (typed there first) */
  private names = new Map<string, string>();
  private loose = new Map<string, string>();
  private later: { graph: Graph; selected: string | null } | null = null;
  private apart: string | null = null;
  private queue: Promise<unknown> = Promise.resolve();
  private edits = 0;
  private due: ReturnType<typeof setTimeout> | undefined;
  private readonly compiler: Compiler;
  private readonly code: Code;
  private readonly hooks: Hooks;
  private readonly wait: number;

  constructor(compiler: Compiler, code: Code, hooks: Hooks, wait = 350) { this.compiler = compiler; this.code = code; this.hooks = hooks; this.wait = wait; }

  private then<T>(work: () => Promise<T>): Promise<T> {
    const next = this.queue.then(work);
    this.queue = next.catch(e => this.hooks.status({ is: 'refused', why: String((e as Error)?.message ?? e) }, this.told()));
    return next.catch(() => undefined as T);
  }
  /** everything asked for so far is done */
  async rest() { let q; do { q = this.queue; await q; } while (q !== this.queue || this.due !== undefined && await new Promise(r => setTimeout(r, this.wait, true))); }

  private told = (): Loose[] => [...this.loose].map(([id, why]) => ({ id, why }));
  /** ids of the program -> ids of the graph */
  live(id: string) { return this.names.get(id) ?? id; }
  private toGraph(g: Graph): Graph { return this.names.size ? renamed(g, id => this.live(id)) : g; }
  private toProgram(g: Graph): Graph {
    if (!this.names.size) return g;
    const back = new Map([...this.names].map(([own, there]) => [there, own]));
    return renamed(g, id => back.get(id) ?? id);
  }

  /** the program for the compiler: without its settings, it would be one for another calculator of Desmos */
  private program(): Files {
    const files = this.code.files(), product = this.base && productOf(this.base);
    return FILE in files || !product ? files : { ...files, [FILE]: `product: "${product}"\n` };
  }

  // ---- another graph
  opened(graph: Graph, saved: Saved | null) { return this.then(() => this.open(graph, saved)); }

  private async open(graph: Graph, saved: Saved | null) {
    this.names.clear(); this.loose.clear(); this.later = null; this.apart = null; this.applied = null; this.base = graph;
    clearTimeout(this.due); this.due = undefined;
    this.hooks.status({ is: 'working' }, []);
    // blank lines of the graph are nothing the code would know
    this.base = graph = { ...graph, expressions: { ...graph.expressions, list: graph.expressions.list.filter(e => !blank(e)) } };
    const ids = new Set(graph.expressions.list.map(e => e.id).filter(id => id !== CONSTRUCTION));
    if (saved && (saved.base.expressions.list.some(e => ids.has(e.id)) || !ids.size && empty(saved.base))) {
      this.code.open(FILE in saved.files ? saved.files : { ...saved.files, [FILE]: rewritten('', legible(graph)) });
      this.names = new Map(saved.names); this.base = saved.base;
      const r = await this.compiler.compile(this.program());
      if ('mistakes' in r) { this.hooks.status({ is: 'mistakes', mistakes: r.mistakes }, []); this.later = { graph, selected: null }; return; }
      this.applied = r.graph; this.hooks.compiled(r);
      return this.edit(graph, null);
    }
    if (empty(graph) && !graph.expressions.ticker?.handlerLatex) this.code.open({ [FILE]: rewritten('', legible(graph)) });
    else {
      try { this.code.open(await this.compiler.import(graph)); }
      catch (e) {
        this.code.open({});
        this.apart = `This graph can’t be written as code: ${String((e as Error).message ?? e)}`;
        return this.hooks.status({ is: 'apart', why: this.apart }, []);
      }
    }
    const r = await this.compiler.compile(this.program());
    if ('mistakes' in r) { this.apart = 'The code made from this graph has mistakes'; return this.hooks.status({ is: 'mistakes', mistakes: r.mistakes }, []); }
    this.applied = r.graph; this.hooks.compiled(r);
    this.fine(r);
  }

  private fine(r: Program) { this.hooks.status({ is: 'same', items: r.count }, this.told()); this.save(); }
  private save() { if (this.base && !this.apart) this.hooks.save({ files: this.code.files(), base: this.base, names: [...this.names] }); }

  // ---- code -> graph
  typed() {
    this.edits++;
    clearTimeout(this.due);
    this.due = setTimeout(() => { this.due = undefined; void this.then(() => this.run(false)); }, this.wait);
  }
  /** everything as the code says, from the beginning; also what only the graph had */
  restart() { clearTimeout(this.due); this.due = undefined; this.apart = null; return this.then(() => this.run(true)); }

  private async run(all: boolean) {
    const edits = this.edits, r = await this.compiler.compile(this.program());
    if (edits !== this.edits) return;                         // typed on: the next one is coming
    if ('mistakes' in r) { this.hooks.status({ is: 'mistakes', mistakes: r.mistakes }, this.told()); return this.save(); }
    this.hooks.compiled(r);
    if (this.apart) return this.hooks.status({ is: 'apart', why: this.apart }, []);
    // a program without the file says nothing about them
    if (!(FILE in this.code.files())) r.graph = withSettings(r.graph, settingsOf(this.applied && !all ? this.applied : this.base!));
    const d = this.applied && !all ? changes(this.applied, r.graph) : null, set = d ? changedSettings(this.applied!, r.graph, true) : [];
    const moved = !d || !equal(this.applied!.expressions.list.map(place), r.graph.expressions.list.map(place));
    if (d && !d.changed.length && !d.ticker && !moved && !set.length) { this.applied = r.graph; await this.afterwards(); return this.fine(r); }
    const changed = d ? [...d.changed, ...d.added].map(id => this.live(id)).concat(d.ticker ? 'ticker' : [], set.map(n => SETTING + n)) : 'all' as const;
    for (const id of d?.removed ?? []) this.names.delete(id);
    if (changed === 'all') { this.names.clear(); this.loose.clear(); this.later = null; }
    else for (const id of changed) this.loose.delete(id);
    const old = this.base!, there = await this.hooks.apply(this.toGraph(r.graph), changed);
    this.applied = r.graph;
    // What was changed in the graph meanwhile is still to be written into the code: it counts as new. Also what only the answer tells,
    // because the graph was moved or changed while this was on its way
    const by = this.later?.selected ?? null, seen = changed === 'all' ? this.later?.graph : there, mine = new Set(changed === 'all' ? [] : changed);
    const waits = seen ? changes(old, settled(old, seen, by)) : null;
    const was = new Map(old.expressions.list.map(e => [e.id, e])), still = new Set(waits?.changed.filter(id => !mine.has(id)));
    const fresh = new Set(waits?.added.filter(id => !mine.has(id))), sets = seen ? changedSettings(old, seen).filter(n => !set.includes(n)) : [];
    const paper = sets.length ? withSettings(there, settingsOf(old), sets) : there;
    this.base = { ...paper, expressions: { ...there.expressions, list: there.expressions.list.filter(e => !fresh.has(e.id)).map(e => still.has(e.id) ? was.get(e.id)! : e) } };
    if (this.later || still.size || fresh.size || sets.length) this.later = { graph: there, selected: by };
    await this.afterwards();
    this.fine(r);
  }

  private async afterwards() { const l = this.later; this.later = null; if (l) await this.edit(l.graph, l.selected); }

  // ---- graph -> code
  edited(graph: Graph, selected: string | null) { return this.then(() => this.edit(graph, selected)); }

  /** the file with these settings as the graph has them; one that was deleted comes back whole */
  private settingsFile(text: string | undefined, graph: Graph, set: string[]) { return text === undefined ? rewritten('', legible(graph)) : rewritten(text, legible(graph), set); }

  /** the paper was moved, or a setting changed: a line of the file */
  private setInGraph(now: Graph, set: string[]) {
    const files = this.code.files(), own = settingsOf(legible(now));
    this.base = withSettings(this.base!, settingsOf(now));
    this.applied = withSettings(this.applied!, own, set);
    this.code.write({ ...files, [FILE]: this.settingsFile(files[FILE], now, set) });
    this.save();
  }

  private async edit(graph: Graph, selected: string | null): Promise<void> {
    if (this.apart || !this.base) return;
    const now = settled(this.base, graph, selected), d = changes(this.base, now), empty = new Set(now.expressions.list.filter(blank).map(e => e.id));
    const added = d.added.filter(id => !empty.has(id)), set = changedSettings(this.base, now), items = d.changed.length || added.length || d.removed.length || d.ticker;
    if (!items && !set.length) { if (this.applied) this.hooks.status({ is: 'same', items: this.applied.expressions.list.length }, this.told()); return this.save(); }
    if (this.due !== undefined || !this.applied) { this.later = { graph, selected }; return; }
    if (!items) return this.setInGraph(now, set);
    const files = this.program(), check = await this.compiler.compile(files);
    if ('mistakes' in check) { this.later = { graph, selected }; return this.hooks.status({ is: 'mistakes', mistakes: check.mistakes }, this.told()); }
    this.hooks.status({ is: 'working' }, this.told());
    const edits = this.edits, after = { ...now, expressions: { ...now.expressions, list: now.expressions.list.filter(e => !empty.has(e.id)) } };
    const r = await this.compiler.back(files, this.toProgram(this.base), this.toProgram(after));
    if (edits !== this.edits) { this.later = { graph, selected }; return; }
    const back = new Map([...this.names].map(([own, there]) => [there, own]));
    for (const id of [...d.changed, ...added]) this.loose.delete(id);
    for (const id of d.removed) { this.loose.delete(id); this.names.delete(back.get(id) ?? id); }
    for (const [was, own] of Object.entries(r.ids)) {
      const there = this.names.get(was) ?? was;
      this.names.delete(was);
      if (own !== there) this.names.set(own, there);
    }
    for (const { id, why } of r.left) this.loose.set(this.live(id), why);
    this.base = after;
    if (set.length) r.files = { ...r.files, [FILE]: this.settingsFile(r.files[FILE], after, set) };
    if (!equal(r.files, files)) this.code.write(r.files);
    const program = await this.compiler.compile(this.program());
    if ('mistakes' in program) return this.hooks.status({ is: 'mistakes', mistakes: program.mistakes }, this.told());
    this.applied = program.graph;
    this.hooks.compiled(program);
    if (r.lines.length) this.hooks.wrote(r.lines);
    this.fine(program);
  }
}

const place = (e: { id: string; folderId?: string }) => [e.id, e.folderId ?? null];
const renamed = (g: Graph, f: (id: string) => string): Graph =>
  ({ ...g, expressions: { ...g.expressions, list: g.expressions.list.map(e => ({ ...e, id: f(e.id), ...(e.folderId ? { folderId: f(e.folderId) } : {}) })) } });
