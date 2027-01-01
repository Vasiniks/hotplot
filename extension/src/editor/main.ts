// The editor's window: tabs, breadcrumbs, problems, status bar, and the wiring between Monaco, the compiler and the graph.
import 'monaco-editor/features/register.all';
import type { IRange, Uri } from 'monaco-editor/editor';
import { editor as monaco, KeyCode, KeyMod, MarkerSeverity } from 'monaco-editor/editor';
import type { Program, Told, Words } from '../compiler/client.ts';
import { ask } from '../compiler/client.ts';
import type { FromEditor, Shown, ToEditor } from '../shared/protocol.ts';
import { line } from '../shared/line.ts';
import type { Graph } from '../shared/graph.ts';
import { empty } from '../shared/graph.ts';
import examples from './examples.json' with { type: 'json' };
import { Decorations } from './decorate.ts';
import { registerIntellisense, SHOW } from './intellisense.ts';
import { registerLanguage } from './language.ts';
import { registerSettings } from './settings.ts';
import { FILE, productOf } from '../shared/settings.ts';
import type { Entry } from './menu.ts';
import { openMenu } from './menu.ts';
import type { Block } from './outline.ts';
import { MAIN, Project } from './project.ts';
import type { Settings } from './store.ts';
import { keep, kept, LAST, setSettings, settings } from './store.ts';
import type { Loose, Status } from './sync.ts';
import { Sync } from './sync.ts';
import { defineThemes, loadFont, wear } from './theme.ts';
import { helpTyping } from './typing.ts';
import { zip } from './zip.ts';

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;
const icon = (name: string) => Object.assign(document.createElement('span'), { className: `codicon codicon-${name}` });
self.MonacoEnvironment = { getWorker: () => new Worker('monaco.worker.js', { type: 'module' }) };

interface Problem { level: 'error' | 'warning' | 'info'; text: string; file: string | null; line: number | null; id?: string }

/** a graph without an address of its own: `new`, `geometry/new` */
const isNew = (key: string) => /(^|\/)new$/.test(key);

class Window {
  private readonly project = new Project();
  private readonly view: monaco.IStandaloneCodeEditor;
  private readonly draw: Decorations;
  private readonly sync: Sync;
  private set!: Settings;
  private say: (m: FromEditor) => void = () => {};
  private open: string[] = [MAIN];
  private places = new Map<string, monaco.ICodeEditorViewState | null>();
  private values = new Map<string, Shown>();
  private key = 'new';
  private title = '';
  private product: string | null = null;
  private asked = new Map<number, { done: (g: Graph) => void; failed: (e: Error) => void }>();
  private turn = 0;
  private status: Status = { is: 'working' };
  private loose: Loose[] = [];
  private engine: { on: boolean; stats?: string } = { on: false };
  private due = { watch: 0, tell: 0, slow: 0 };

  constructor(words: Words, set: Settings) {
    this.set = set;
    defineThemes(); registerLanguage(words); registerSettings();
    this.view = monaco.create($('editor'), {
      model: null, automaticLayout: true, fontSize: set.size,
      minimap: { enabled: false }, scrollBeyondLastLine: true, renderLineHighlight: 'line', lineNumbersMinChars: 3, lineDecorationsWidth: 12, padding: { top: 6 },
      'semanticHighlighting.enabled': true, bracketPairColorization: { enabled: true }, guides: { indentation: true, bracketPairs: 'active' }, stickyScroll: { enabled: true, maxLineCount: 3 },
      quickSuggestions: { other: true, strings: true, comments: false }, suggest: { preview: true, showWords: false, showStatusBar: false }, wordBasedSuggestions: 'off', snippetSuggestions: 'inline',
      tabCompletion: 'on', parameterHints: { enabled: true, cycle: true }, inlayHints: { enabled: 'on' }, mouseWheelZoom: true, smoothScrolling: true, cursorSmoothCaretAnimation: 'explicit',
      wordWrap: set.wrap ? 'on' : 'off', placeholder: 'y = sin(x)', fixedOverflowWidgets: true, unicodeHighlight: { ambiguousCharacters: false, nonBasicASCII: false },
      detectIndentation: false, tabSize: 4, insertSpaces: true, linkedEditing: false, dropIntoEditor: { enabled: false }, ariaLabel: 'Hotplot program',
    });
    wear(set.theme, this.view); void loadFont();
    this.draw = new Decorations(this.view, this.project);
    this.draw.tint = set.tint;
    this.sync = new Sync(
      { compile: files => ask('compile', { files }), back: (files, before, after) => ask('back', { files, before, after }), import: async graph => prepared((await ask('import', { graph })).files) },
      { files: () => this.project.files(), open: files => this.show(files), write: files => { this.project.write(files, true); if (FILE in files && !this.open.includes(FILE)) this.open.push(FILE); this.tabs(); } },
      { apply: (graph, changed) => this.apply(graph, changed), compiled: p => this.compiled(p), status: (s, l) => this.tell(s, l), wrote: lines => this.wrote(lines), save: s => void keep(this.key, s, this.title) });
    registerIntellisense(this.project, words, { value: name => { const id = this.idOf(name); return id ? this.values.get(this.sync.live(id)) ?? null : null; } });
    helpTyping(this.view, words, text => this.whisper(text));
    this.wire();
    this.look();
  }

  async start() {
    this.say = await line<FromEditor, ToEditor>(m => void this.hear(m));
    this.say({ type: 'ready' });
  }

  /** for the tests: the text of the open file, as if typed, and the cursor */
  readonly hands = {
    text: () => this.view.getModel()?.getValue() ?? '',
    write: (text: string) => { this.view.setPosition({ lineNumber: 1, column: 1 }); this.project.write({ [this.project.fileOf(this.view.getModel()!)]: text }, false); },
    put: (lineNumber: number, column: number) => { this.view.setPosition({ lineNumber, column }); this.view.focus(); },
  };

  // ---- the page
  private async hear(m: ToEditor) {
    if (m.type === 'opened') {
      this.engine = { on: m.engine }; this.title = m.title;
      const before = await kept(m.key);
      if (isNew(m.key) && before && empty(m.graph) && Object.entries(before.files).some(([f, t]) => f !== FILE && t.trim())) await keep(LAST + (productOf(m.graph) ?? ''), before, before.title);
      this.key = m.key; this.product = productOf(m.graph);
      await this.sync.opened(m.graph, isNew(m.key) && empty(m.graph) ? null : before);
    } else if (m.type === 'edited') await this.sync.edited(m.graph, m.selected);
    else if (m.type === 'applied') {
      const w = this.asked.get(m.turn);
      this.asked.delete(m.turn);
      if (m.error) w?.failed(new Error(`Desmos refused the graph: ${m.error}`)); else w?.done(m.graph);
    } else if (m.type === 'moved') { this.key = m.key; this.title = m.title; this.sync.typed(); }
    else if (m.type === 'values') {
      const wrong = [...this.values].filter(([, v]) => v.error).map(([id, v]) => id + v.text).join();
      this.values = new Map(Object.entries(m.values));
      this.showValues();
      if ([...this.values].filter(([, v]) => v.error).map(([id, v]) => id + v.text).join() !== wrong) this.problems();
    } else if (m.type === 'selected') this.reveal(m.id);
    else if (m.type === 'engine') { this.engine = m; this.bar(); }
  }

  private apply(graph: Graph, changed: string[] | 'all') {
    return new Promise<Graph>((done, failed) => { this.asked.set(++this.turn, { done, failed }); this.say({ type: 'apply', turn: this.turn, graph, changed }); });
  }

  private compiled(p: Program) {
    this.project.compiled(p);
    clearTimeout(this.due.watch);
    this.due.watch = window.setTimeout(() => this.watch(), 60);
  }

  private idOf(name: string) {
    const found = this.project.find(name);
    return found ? this.project.itemsAt(found.file, found.block.from).find(i => i.alone)?.id ?? null : null;
  }

  private watch() {
    if (this.set.values) this.say({ type: 'watch', ids: this.draw.seen().map(([, id]) => this.sync.live(id)) });
    else this.say({ type: 'watch', ids: [] });
    this.showValues();
  }
  private showValues() {
    this.draw.showValues(this.set.values ? this.draw.seen() : [], new Map(this.draw.seen().flatMap(([, id]) => { const v = this.values.get(this.sync.live(id)); return v ? [[id, v] as const] : []; })));
  }

  /** the line that makes an item of the graph */
  private lineOf(id: string): [string, number] | null {
    const at = Object.entries(this.project.program?.ids ?? {}).find(([own]) => this.sync.live(own) === id)?.[1];
    const now = at && this.project.lineNow(at[0], at[1]);
    return now ? [at[0], now] : null;
  }
  private reveal(id: string) {
    const at = this.lineOf(id);
    if (!at || document.hasFocus()) return;
    this.go(at[0], at[1], false);
    this.flash(...at);
  }
  private wrote(lines: [string, number][]) { for (const at of lines) this.flash(...at); }
  private flash(file: string, n: number) {
    const model = this.view.getModel();
    if (!model || this.project.fileOf(model) !== file) return;
    const b = this.project.blocks(model).find(b => b.from === n);
    this.draw.flash(n, b?.to ?? n);
    this.view.revealLineInCenterIfOutsideViewport(n);
  }

  // ---- files
  private show(files: Record<string, string>) {
    this.view.setModel(null); this.places.clear(); this.values.clear();
    this.project.open(files);
    this.open = [MAIN, FILE];
    this.turnTo(MAIN);
  }

  private turnTo(file: string) {
    const model = this.project.model(file), now = this.view.getModel();
    if (!model) return;
    if (now !== model) {
      if (now) this.places.set(this.project.fileOf(now), this.view.saveViewState());
      this.view.setModel(model);
      const place = this.places.get(file);
      if (place) this.view.restoreViewState(place);
    }
    if (!this.open.includes(file)) this.open.push(file);
    this.tabs(); this.crumbs(); this.redraw(); this.watch();
  }

  private go(file: string, n: number, focus = true, column = 1) {
    this.turnTo(file);
    this.view.revealLineInCenterIfOutsideViewport(n);
    this.view.setPosition({ lineNumber: n, column });
    if (focus) this.view.focus();
  }

  private tabs() {
    const now = this.view.getModel(), file = now && this.project.fileOf(now), wrong = new Set(this.list().filter(p => p.level === 'error').map(p => p.file));
    this.open = this.open.filter(f => this.project.model(f));
    $('tabs').replaceChildren(...this.open.map(f => {
      const tab = document.createElement('div'), name = document.createElement('button');
      tab.className = 'tab' + (f === file ? ' on' : '') + (wrong.has(f) ? ' wrong' : '');
      name.type = 'button'; name.textContent = f; name.setAttribute('role', 'tab'); name.setAttribute('aria-selected', String(f === file));
      name.onclick = () => { this.turnTo(f); this.view.focus(); };
      tab.append(name);
      if (this.open.length > 1) {
        const shut = document.createElement('button');
        shut.type = 'button'; shut.className = 'shut'; shut.title = 'Close'; shut.setAttribute('aria-label', `Close ${f}`); shut.append(icon('close'));
        shut.onclick = () => { const i = this.open.indexOf(f); this.open.splice(i, 1); if (f === file) this.turnTo(this.open[Math.max(i - 1, 0)]!); else this.tabs(); };
        tab.append(shut);
      }
      return tab;
    }));
    $('tabs').querySelector('.on')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    const names = this.project.names(), many = names.filter(f => f !== FILE).length > 1, shown = this.set.files && many;
    $('files').hidden = !shown; $('files-button').hidden = !many; $('files-button').setAttribute('aria-pressed', String(shown));
    if (!shown) return;
    const at = $('files').scrollTop;
    $('files').replaceChildren(...[MAIN, ...names.filter(f => f !== MAIN).sort()].map(f => {
      const b = Object.assign(document.createElement('button'), { type: 'button', textContent: f, title: f, className: wrong.has(f) ? 'wrong' : '' });
      if (f === file) b.setAttribute('aria-current', 'true');
      b.onclick = () => { this.turnTo(f); this.view.focus(); };
      return b;
    }));
    $('files').scrollTop = at;
    $('files').querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest' });
  }

  private fileEntries(file: string): Entry[] {
    return [{ label: 'New file…', run: () => this.newFile() }, ...(file === MAIN || file === FILE ? [] : [{ label: `Delete ${file}`, run: () => this.deleteFile(file) }])];
  }

  private crumbs() {
    const model = this.view.getModel();
    if (!model) return;
    const file = this.project.fileOf(model), path: Block[] = [];
    for (let b = this.project.blockAt(model, this.view.getPosition()?.lineNumber ?? 1); b; b = b.home) path.unshift(b);
    const crumb = (text: string, title: string, press: (b: HTMLElement) => void) => { const b = Object.assign(document.createElement('button'), { type: 'button', textContent: text, title }); b.onclick = () => press(b); return b; };
    const files = crumb(file, 'Files', b => openMenu(b, [...this.project.names().sort().map(f => ({ label: f, on: f === file, run: () => { this.turnTo(f); this.view.focus(); } })), 'line', ...this.fileEntries(file)]));
    const beside = (b: Block) => this.project.blocks(model).filter(x => x.home === b.home).map(x => ({ label: x.title || 'Untitled', on: x === b, run: () => this.go(file, x.from, true, x.column) }));
    $('crumbs').replaceChildren(files, ...path.flatMap(b => [icon('chevron-right'), crumb(b.title || 'Untitled', b.title, at => openMenu(at, beside(b)))]));
  }

  private newFile() {
    let n = 2;
    while (this.project.model(`part${n}.plot`)) n++;
    const name = `part${n}.plot`, main = this.project.model(MAIN)!;
    this.project.add(name, '');
    this.project.write({ [MAIN]: `${main.getValue().trimEnd()}\n\ninclude "${name}"\n`.trimStart() }, false);
    this.turnTo(name); this.view.focus();
  }
  private deleteFile(file: string) {
    const main = this.project.model(MAIN)!, uses = main.getValue().split('\n');
    this.turnTo(MAIN);
    this.project.delete(file);
    this.project.write({ [MAIN]: uses.filter(l => !new RegExp(`^include +"${file.replace('.', '\\.')}"`).test(l)).join('\n') }, false);
    this.tabs(); this.crumbs();
  }

  // ---- what is wrong
  private list(): Problem[] {
    const out: Problem[] = [], told = (level: Problem['level'], xs: Told[]) => out.push(...xs.map(t => ({ level, ...t }))), p = this.project.program;
    if (this.status.is === 'mistakes') told('error', this.status.mistakes);
    else if (p) {
      for (const [id, v] of this.values) if (v.error) { const at = this.lineOf(id); out.push({ level: 'warning', text: `Desmos: ${v.text}`, file: at?.[0] ?? null, line: at?.[1] ?? null }); }
      told('warning', p.warnings); told('info', p.notes);
    }
    if (this.status.is === 'refused' || this.status.is === 'apart') out.unshift({ level: 'warning', text: this.status.why, file: null, line: null });
    for (const { id, why } of this.loose) { const at = this.lineOf(id); out.push({ level: 'warning', text: `Changed in the graph, but not in the code: ${why}`, file: at?.[0] ?? null, line: at?.[1] ?? null, id }); }
    return out;
  }

  private problems() {
    const all = this.list();
    for (const f of this.project.names()) {
      const model = this.project.model(f)!;
      monaco.setModelMarkers(model, 'hotplot', all.filter(p => p.file === f && p.line && p.line <= model.getLineCount()).map(p => ({
        severity: { error: MarkerSeverity.Error, warning: MarkerSeverity.Warning, info: MarkerSeverity.Info }[p.level], message: p.text, startLineNumber: p.line!, endLineNumber: p.line!,
        startColumn: model.getLineFirstNonWhitespaceColumn(p.line!) || 1, endColumn: model.getLineMaxColumn(p.line!),
      })));
    }
    $('problems-list').replaceChildren(...all.map(p => {
      const li = document.createElement('li');
      li.tabIndex = 0;
      li.append(icon(p.level), Object.assign(document.createElement('span'), { textContent: p.text }));
      if (p.line) li.append(Object.assign(document.createElement('span'), { className: 'where', textContent: `${this.project.names().length > 1 ? p.file + ' ' : ''}[Ln ${p.line}]` }));
      if (p.id || this.status.is === 'apart' && !p.file) {
        const b = Object.assign(document.createElement('button'), { type: 'button', textContent: 'Use the code', title: 'Puts the graph back to what the code says' });
        b.onclick = e => { e.stopPropagation(); void this.sync.restart(); };
        li.append(b);
      }
      li.onclick = () => { if (p.file && p.line) this.go(p.file, p.line); };
      li.onkeydown = e => { if (e.key === 'Enter') li.click(); };
      return li;
    }));
    if (!all.length) $('problems-list').append(Object.assign(document.createElement('li'), { textContent: 'No problems.' }));
    this.tabs(); this.bar();
  }

  private tell(status: Status, loose: Loose[]) {
    const was = this.status.is, had = this.loose.length;
    this.status = status; this.loose = loose;
    clearTimeout(this.due.slow);
    if (status.is === 'working') { this.due.slow = window.setTimeout(() => { $('progress').hidden = false; $('sync').textContent = 'Reading the graph'; }, 400); return this.bar(); }
    $('progress').hidden = true;
    if ((status.is === 'apart' || status.is === 'refused') && was !== status.is || loose.length > had) $('problems').hidden = false;
    this.problems();
  }

  private bar() {
    const all = this.list(), n = (level: string) => all.filter(p => p.level === level).length, s = this.status, where = this.engine.on ? 'the engine' : 'Desmos';
    $('counts').replaceChildren(icon('error'), String(n('error')), icon('warning'), String(n('warning')));
    $('counts').setAttribute('aria-label', `${n('error')} errors, ${n('warning')} warnings`);
    $('sync').textContent = s.is === 'same' ? (this.loose.length ? `${this.loose.length} ${this.loose.length === 1 ? 'change' : 'changes'} only in the graph` : `${s.items} ${s.items === 1 ? 'item' : 'items'} in ${where}`)
      : s.is === 'mistakes' ? 'The graph waits until the code is right' : s.is === 'working' ? '' : 'Not connected to the graph';
    if (this.engine.on && this.engine.stats && s.is === 'same') $('sync').textContent += `, ${this.engine.stats}`;
    const p = this.view.getPosition();
    $('position').textContent = p ? `Ln ${p.lineNumber}, Col ${p.column}` : '';
  }
  private whisper(text: string) { clearTimeout(this.due.tell); $('sync').textContent = text; this.due.tell = window.setTimeout(() => this.bar(), 3500); }

  // ---- what you do
  private redraw() { this.draw.showKinds(); this.draw.shortenLists(this.set.lists); }
  private look() { $('look').textContent = this.set.theme === 'dark' ? 'Dark' : 'Light'; }
  private change(s: Partial<Settings>) {
    this.set = { ...this.set, ...s }; void setSettings(this.set);
    wear(this.set.theme, this.view); this.look();
    this.draw.tint = this.set.tint;
    this.view.updateOptions({ wordWrap: this.set.wrap ? 'on' : 'off' });
    this.redraw(); this.watch();
  }

  private wire() {
    const run = (id: string) => this.view.getAction(id)?.run(), both = KeyMod.CtrlCmd | KeyMod.Shift;
    const act = (id: string, label: string, keys: number[], work: () => void) => this.view.addAction({ id: `hotplot.${id}`, label, keybindings: keys, run: work });
    const problems = () => { $('problems').hidden = !$('problems').hidden; };
    act('restart', 'Restart: everything as the code says', [KeyMod.CtrlCmd | KeyCode.Enter], () => void this.sync.restart());
    act('problems', 'Show or hide problems', [both | KeyCode.KeyM], problems);
    const files = () => { this.change({ files: !this.set.files }); this.tabs(); };
    act('files', 'Show or hide the files', [KeyMod.CtrlCmd | KeyCode.KeyB], files);
    $('files-button').onclick = files;
    act('save', 'Save the graph', [KeyMod.CtrlCmd | KeyCode.KeyS], () => this.say({ type: 'save' }));
    act('engine', 'Switch the engine on or off', [KeyMod.CtrlCmd | KeyCode.KeyE], () => this.say({ type: 'engine' }));
    act('select', 'Show this line in the graph’s list', [KeyMod.Alt | KeyCode.Enter], () => {
      const model = this.view.getModel()!, b = this.project.blockAt(model, this.view.getPosition()!.lineNumber), item = b && this.project.itemsAt(this.project.fileOf(model), b.from)[0];
      if (item) this.say({ type: 'select', id: this.sync.live(item.id) }); else this.whisper('This line makes nothing in the graph');
    });
    $('restart').onclick = () => void this.sync.restart();
    $('format').onclick = async () => { try { await run('editor.action.formatDocument'); } catch (e) { this.whisper(String((e as Error).message ?? e)); } this.view.focus(); };
    $('counts').onclick = problems; $('problems-shut').onclick = problems;
    $('position').onclick = () => { this.view.focus(); void run('editor.action.gotoLine'); };
    $('look').onclick = () => this.change({ theme: this.set.theme === 'dark' ? 'light' : 'dark' });
    $('more').onclick = () => void this.more();
    addEventListener('dragover', e => { if (e.dataTransfer?.types.includes('Files')) e.preventDefault(); });
    addEventListener('drop', e => {
      const files = [...e.dataTransfer?.files ?? []];
      if (!files.length) return;
      e.preventDefault(); e.stopPropagation();
      void (async () => { for (const f of files) await this.drop(f); })();
    }, true);

    this.project.onEdit(() => { this.sync.typed(); this.redraw(); this.crumbs(); this.showValues(); });
    this.view.onDidChangeCursorPosition(() => { this.crumbs(); if (this.set.lists) this.draw.shortenLists(true); const p = this.view.getPosition(); if (p) $('position').textContent = `Ln ${p.lineNumber}, Col ${p.column}`; });
    this.view.onDidChangeModelContent(() => this.redraw());
    this.view.onDidScrollChange(() => { clearTimeout(this.due.watch); this.due.watch = window.setTimeout(() => this.watch(), 120); });
    this.view.onDidChangeConfiguration(() => { const size = this.view.getOption(monaco.EditorOption.fontInfo).fontSize; if (size !== this.set.size) { this.set.size = size; void setSettings(this.set); } });
    monaco.registerLinkOpener({ open: (at: Uri) => { if (at.scheme !== 'hotplot') return false; this.go(at.path.slice(1), 1); return true; } });
    monaco.registerCommand(SHOW, (_accessor, file: string, n: number) => { this.go(file, n); this.flash(file, n); });
    monaco.registerEditorOpener({
      openCodeEditor: (_source, resource: Uri, at?: IRange | { lineNumber: number; column: number }) => {
        if (resource.scheme !== 'hotplot') return false;
        const [n, column] = at ? 'lineNumber' in at ? [at.lineNumber, at.column] : [at.startLineNumber, at.startColumn] : [1, 1];
        this.go(resource.path.slice(1), n, true, column);
        return true;
      },
    });
  }

  private async more() {
    const set = this.set, last = await kept(LAST + (this.product ?? '')), run = (id: string) => { this.view.focus(); void this.view.getAction(id)?.run(); };
    const entries: Entry[] = [
      { label: 'Commands', key: 'F1', run: () => run('editor.action.quickCommand') },
      { label: 'Go to name', key: 'Ctrl+Shift+O', run: () => run('editor.action.quickOutline') },
      { label: 'Find', key: 'Ctrl+F', run: () => run('actions.find') },
      'line', ...this.fileEntries(this.project.fileOf(this.view.getModel()!)),
      'line', { head: 'Show' },
      { label: 'Values beside the lines', on: set.values, run: () => this.change({ values: !set.values }) },
      { label: 'Long lists shortened', on: set.lists, run: () => this.change({ lists: !set.lists }) },
      { label: 'Blocks tinted by kind', on: set.tint, run: () => this.change({ tint: !set.tint }) },
      { label: 'Long lines wrapped', on: set.wrap, run: () => this.change({ wrap: !set.wrap }) },
      'line', { head: 'Look' },
      { label: 'Light, like Desmos', on: set.theme === 'light', run: () => this.change({ theme: 'light' }) },
      { label: 'Dark, like VS Code', on: set.theme === 'dark', run: () => this.change({ theme: 'dark' }) },
      'line', { head: 'Open an example' },
      ...examples.filter(e => e.product === (this.product ?? '')).map(e => ({ label: e.name, run: () => this.replace(e.files as Record<string, string>) })),
      ...(last ? ['line' as const, { label: 'Open the last unsaved program', run: () => { this.show(last.files); void this.sync.restart(); } }] : []),
      'line', { label: 'Download the code', run: () => this.download() },
      { label: 'Language manual', run: () => window.open('manual.html') },
    ];
    openMenu($('more'), entries);
  }

  /** another text in the same file, so that Ctrl+Z brings the old one back */
  private replace(files: Record<string, string>) {
    this.turnTo(MAIN);
    this.project.write(files, true);
    this.redraw(); this.crumbs();
    void this.sync.restart(); this.view.setPosition({ lineNumber: 1, column: 1 }); this.view.revealLine(1); this.view.focus();
  }

  /** a picture dropped on the text: a file of the program, and the lines that show it */
  private async drop(file: File) {
    const url = await new Promise<string>((done, failed) => { const r = new FileReader(); r.onload = () => done(r.result as string); r.onerror = () => failed(r.error); r.readAsDataURL(file); });
    const size = await createImageBitmap(file).catch(() => null);
    if (!size) return this.whisper(`${file.name} is no picture that Desmos can show`);
    const [, stem, end] = file.name.toLowerCase().match(/^(.*?)\.?(\w*)$/)!, base = stem!.replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'picture', has = this.project.files();
    let name = `pictures/${base}.${end}`;
    for (let n = 2; has[name] && has[name] !== url; n++) name = `pictures/${base}-${n}.${end}`;
    const model = this.view.getModel()!, at = this.view.getPosition()!.lineNumber, block = this.project.blockAt(model, at), below = block ? block.to : at, last = model.getLineMaxColumn(below);
    const pad = ' '.repeat(block?.home ? block.indent : 0), lines = [`image "${base}"`, `    picture: "${name}"`, '    center: (0, 0)', `    width: ${+(4 * Math.min(1, size.width / size.height)).toFixed(2)}`, `    height: ${+(4 * Math.min(1, size.height / size.width)).toFixed(2)}`];
    this.project.write({ [name]: url }, true);
    this.view.pushUndoStop();
    this.view.executeEdits('picture', [{ range: { startLineNumber: below, startColumn: last, endLineNumber: below, endColumn: last }, text: (model.getLineContent(below).trim() ? '\n\n' : '') + lines.map(l => pad + l).join('\n') + '\n' }]);
    this.view.pushUndoStop(); this.view.focus();
  }

  private download() {
    const files = this.project.files(), own = Object.entries(files), title = this.title.replace(/[^\w -]+/g, '').trim() || 'graph';
    const blob = own.length > 1 ? zip(files) : new Blob([files[MAIN]!], { type: 'text/plain' }), a = document.createElement('a'), u = URL.createObjectURL(blob);
    a.href = u; a.download = own.length > 1 ? `${title}.zip` : `${title}.plot`; a.click();
    setTimeout(() => URL.revokeObjectURL(u), 9000);
  }
}

/** a program made from a graph, without the importer's own remark on top */
function prepared(files: Record<string, string>) {
  return { ...files, [MAIN]: (files[MAIN] ?? '').replace(/^# `hotplot build`[^\n]*\n\n?/, '') };
}

const w = new Window(await ask('words', {}), await settings());
Object.assign(window, { hotplot: w.hands });
void w.start();
