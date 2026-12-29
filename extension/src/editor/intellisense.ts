// Completing, explaining, going to, renaming: everything the editor knows about the words of a program.
import type { editor, IMarkdownString, IRange } from 'monaco-editor/editor';
import { languages, Range } from 'monaco-editor/editor';
import type { Words } from '../compiler/client.ts';
import { ask } from '../compiler/client.ts';
import type { Shown } from '../shared/protocol.ts';
import { ID } from './language.ts';
import type { Block, Kind, Place } from './outline.ts';
import { callAt, context, opening, uses } from './outline.ts';
import { allowed, kindOf, OPTIONS, optionsOf, values } from './options.ts';
import type { Project } from './project.ts';

type Model = editor.ITextModel;
/** the command behind `show me`: (file, line) */
export const SHOW = 'hotplot.show';
const { CompletionItemKind: Icon, SymbolKind } = languages;
const Snippet = languages.CompletionItemInsertTextRule.InsertAsSnippet;

const ICON: Record<Kind, languages.CompletionItemKind> = {
  value: Icon.Variable, function: Icon.Function, color: Icon.Color, action: Icon.Event, shown: Icon.Value, note: Icon.Text, folder: Icon.Folder, part: Icon.Class, sequence: Icon.Event, include: Icon.File,
};
const SYMBOL: Record<Kind, languages.SymbolKind> = {
  value: SymbolKind.Variable, function: SymbolKind.Function, color: SymbolKind.Constant, action: SymbolKind.Event, shown: SymbolKind.Object, note: SymbolKind.String,
  folder: SymbolKind.Namespace, part: SymbolKind.Class, sequence: SymbolKind.Event, include: SymbolKind.File,
};
const SAYS: Record<Kind, string> = { value: 'value', function: 'function', color: 'colour', action: 'action', shown: 'drawing', note: 'quote', folder: 'folder', part: 'part', sequence: 'sequence', include: 'file' };

/** whole blocks, offered at the start of a line */
const BLOCKS: [string, string, string][] = [
  ['folder', 'folder "${1:Name}"\n    $0', 'Keeps things together'],
  ['action', 'action ${1:name}\n    ${2:value} -> $0', 'Things that happen when it is run or clicked'],
  ['ticker', 'ticker\n    period: ${1:20}\n    ${2:value} -> $0', 'Runs again and again'],
  ['sequence', 'sequence ${1:name}\n    ${2:value} -> ${3:1}\n    wait ${4:300} ms\n    $0', 'Steps one after the other'],
  ['part', 'part ${1:name}(${2:place})\n    $0', 'Written once, used often'],
  ['image', 'image "${1:Name}"\n    picture: "$2"\n    center: (${3:0}, ${4:0})\n    width: ${5:2}\n    height: ${6:2}', 'A picture'],
  ['table', 'table ${1:name}\n    $0', 'Lists that belong together, row by row'],
  ['record', 'record ${1:name}\n    $0', 'Values that belong together'],
  ['enum', 'enum ${1:name}\n    $0', 'Names for numbers'],
  ['quote', 'quote "$0"', 'A text of its own; it may go on in the next line'],
  ['num', 'num ${1:name} = ${0:1}', 'A number'],
  ['point', 'point ${1:name} = (${2:0}, ${3:0})\n    show: yes', 'A point you see'],
  ['list', 'list ${1:name} = [$0]', 'A list'],
  ['matrix', 'matrix ${1:name} = [${2:1}, ${3:0}; ${4:0}, ${5:1}]', 'A matrix: ; stands between its rows'],
  ['color', 'color ${1:name} = rgb(${2:255}, ${3:120}, ${4:0})', 'A colour'],
];
const FORMULAS: [string, string, string][] = [
  ['if … then … else', 'if ${1:a > b} then ${2:1} else ${0:0}', 'A choice'],
  ['for', 'for ${1:k} = [${2:1}...${3:10}]', 'For every entry of a list'],
  ['with', 'with ${1:name} = ${0:value}', 'A name for a value inside the formula'],
  ['sum', 'sum(${1:k} = ${2:1}, ${3:10}, ${0:k})', 'Adds up'],
  ['product', 'product(${1:k} = ${2:1}, ${3:10}, ${0:k})', 'Multiplies'],
  ['integral', 'integral(${1:t} = ${2:0}, ${3:1}, ${0:t})', 'The area under a curve'],
];
const fence = (text: string) => '```hotplot\n' + text + '\n```';
const at = (p: Place, name: string): IRange => new Range(p.line, p.column, p.line, p.column + name.length);

export interface Live { value(name: string): Shown | null }

export function registerIntellisense(project: Project, words: Words, live: Live) {
  const functions = new Set(words.functions), hidden = new Set(words.hidden);
  const mine = (model: Model) => model.uri.scheme === 'hotplot';

  /** the word at a position, if it stands in code */
  const wordAt = (model: Model, p: { lineNumber: number; column: number }) => {
    const w = model.getWordAtPosition(p);
    if (!w || /^-?\d/.test(w.word)) return null;
    const where = context(opening(model.getLinesContent(), p.lineNumber) + model.getLineContent(p.lineNumber).slice(0, w.startColumn - 1));
    return where === 'code' || where === 'hole' ? { name: w.word, range: new Range(p.lineNumber, w.startColumn, p.lineNumber, w.endColumn), before: model.getLineContent(p.lineNumber).slice(0, w.startColumn - 1) } : null;
  };
  /** its definition: a place in a file, and the block it belongs to */
  const definition = (model: Model, line: number, name: string) => {
    const local = project.local(model, line, name);
    if (local) return { model, block: project.blockAt(model, line)!, place: { line: local.line, column: local.column }, local };
    const found = project.find(name, { model, line });
    return found ? { model: project.model(found.file)!, block: found.block, place: { line: found.block.from, column: found.block.column }, local: null } : null;
  };
  /** what a name of the program is, in a few words */
  const about = (name: string, b: Block) => {
    const t = project.type(name);
    if (!t || b.kind === 'part' || b.kind === 'sequence') return SAYS[b.kind];
    const [what, many, params] = t, said = what === 'color' ? 'colour' : what;
    return params ? `function that gives ${many ? 'a list' : said === 'equation' ? 'an equation' : `a ${said}`}` : many ? `list of ${said === 'matrix' ? 'matrice' : said}s` : said;
  };
  const kindText = ([what, many, params]: [string, boolean, ...unknown[]]) => params ? 'function' : many ? 'list' : what === 'color' ? 'colour' : what;
  const signature = (b: Block) => project.card(b.name!)?.text.replace(/^part /, '') ?? b.title;

  // ---- include "file.plot"
  languages.registerLinkProvider(ID, {
    provideLinks(model) {
      if (!mine(model)) return { links: [] };
      return { links: model.getLinesContent().flatMap((text, i) => {
        const m = text.match(/^(\s*include\s+")([^"]+)"/), file = m && project.model(m[2]!);
        return file ? [{ range: new Range(i + 1, m[1]!.length + 1, i + 1, m[1]!.length + m[2]!.length + 1), url: file.uri, tooltip: 'Open the file' }] : [];
      }) };
    },
  });

  // ---- completing
  languages.registerCompletionItemProvider(ID, {
    triggerCharacters: ['.', ':', '\\', '{'],
    provideCompletionItems(model, p) {
      if (!mine(model)) return { suggestions: [] };
      const line = model.getLineContent(p.lineNumber), before = line.slice(0, p.column - 1), where = context(opening(model.getLinesContent(), p.lineNumber) + before);
      if (where === 'comment' || where === 'text') return { suggestions: [] };
      const w = model.getWordUntilPosition(p), range = new Range(p.lineNumber, w.startColumn, p.lineNumber, p.column), lead = before.slice(0, w.startColumn - 1), out: languages.CompletionItem[] = [];
      const add = (label: string, kind: languages.CompletionItemKind, detail: string, sort: string, more: Partial<languages.CompletionItem> = {}) =>
        out.push({ label: more.label ?? label, kind, detail, sortText: sort + label, insertText: label, range, ...more });
      const card = (name: string) => { const c = words.cards[name]; return c ? { documentation: { value: `${fence(c.template)}\n\n${c.text}` } } : {}; };

      const sign = before.match(/\\([A-Za-z]*)$/);
      if (sign) {                                              // \phi -> φ
        const over = new Range(p.lineNumber, p.column - sign[0].length, p.lineNumber, p.column);
        for (const [name, text] of Object.entries(words.signs)) add('\\' + name, Icon.Text, text, '0', { insertText: text, range: over, filterText: '\\' + name });
        return { suggestions: out };
      }
      const owner = lead.match(/((?:[A-Za-z]|[\u0370-\u03ff])\w*)\.$/)?.[1];
      if (owner) {                                             // what a part or a sequence holds; what every list or point has
        const c = project.card(owner), t = project.type(owner);
        if (c?.holds) for (const n of c.holds) add(n, Icon.Field, c.about?.[n] ?? `of ${owner}`, '0');
        else if (t?.[1]) for (const n of ['length', 'total', 'mean', 'min', 'max', 'sort', 'shuffle', 'unique', 'random']) add(n, Icon.Method, 'of a list', '0', card(n));
        else if (t?.[0] === 'matrix') for (const n of ['det', 'trace', 'rank', 'rref', 'transpose', 'rows', 'columns']) add(n, Icon.Method, 'of a matrix', '0', card(n));
        if (!c && (!t || t[0] === 'point')) for (const n of ['x', 'y']) add(n, Icon.Field, 'coordinate', '1');
        return { suggestions: out };
      }
      const option = before.match(/^\s+([A-Za-z]+)\s*:\s*[^\s:]*$/)?.[1];
      if (option) {
        for (const [v, says] of Object.entries(OPTIONS[option]?.values ?? {})) add(v, Icon.EnumMember, says || option, '0', v[0] === '"' ? { filterText: v + v.slice(1), range: new Range(p.lineNumber, before.search(/[^\s:]*$/) + 1, p.lineNumber, p.column) } : {});
        if (/color/i.test(option)) for (const [name, hex] of Object.entries(words.colors)) add(name, Icon.Color, hex, '0', { documentation: hex });
      }
      const block = project.blockAt(model, p.lineNumber), starts = /^\s*$/.test(lead);
      if (starts) {
        const word = block ? model.getLineContent(block.from).match(/^\s*([a-z]+)\b/)?.[1] ?? '' : '';
        const fitting = new Set(block ? optionsOf(kindOf(word) ? word : 'var', block.name ? project.type(block.name) : null) : []);
        if (/^\s/.test(lead) && block && block.from < p.lineNumber || block?.from === p.lineNumber && /^\s/.test(lead))
          for (const o of words.options) if (words.cards[o]?.kind !== 'function') add(o, Icon.Property, 'option', fitting.has(o) ? '0' : '3', { ...card(o), insertText: `${o}: `, command: { id: 'editor.action.triggerSuggest', title: '' } });
        for (const [name, text, says] of BLOCKS) add(name, Icon.Snippet, says, '4', { insertText: text, insertTextRules: Snippet });
      } else for (const [name, text, says] of FORMULAS) add(name, Icon.Snippet, says, '5', { insertText: text, insertTextRules: Snippet });

      const seen = new Set<string>(), parameterHints = { id: 'editor.action.triggerParameterHints', title: '' };
      for (const l of project.locals(model, p.lineNumber)) if (!seen.has(l.name)) { seen.add(l.name); add(l.name, l.what === 'parameter' ? Icon.TypeParameter : Icon.Variable, l.what, '1'); }
      for (const { file, block: b } of project.visible(model, p.lineNumber)) {
        const name = b.name!;
        if (seen.has(name)) continue;
        seen.add(name);
        const calls = b.kind === 'part' || b.params.length > 0;
        add(name, ICON[b.kind], about(name, b), '2', {
          label: { label: name, detail: calls ? `(${b.params.join(', ')})` : '', description: about(name, b) },
          documentation: { value: fence(textOf(project.model(file)!, b)) },
          ...(calls ? { insertText: `${name}($0)`, insertTextRules: Snippet, command: parameterHints } : {}),
        });
      }
      for (const name of [...words.functions, ...words.hidden]) {
        if (seen.has(name)) continue;
        seen.add(name);
        const c = words.cards[name], calls = !c || c.template.includes('(');
        add(name, Icon.Function, hidden.has(name) ? 'hidden Desmos function' : 'Desmos', hidden.has(name) ? '7' : '6', { ...card(name), ...(calls ? { insertText: `${name}($0)`, insertTextRules: Snippet, command: parameterHints } : {}) });
      }
      for (const k of ['and', 'or', 'not', 'in', 'yes', 'no', 'infinity', 'pi', 'dt']) if (!seen.has(k)) add(k, Icon.Keyword, '', '6', card(k));
      return { suggestions: out };
    },
  });

  languages.registerSignatureHelpProvider(ID, {
    signatureHelpTriggerCharacters: ['(', ','], signatureHelpRetriggerCharacters: [')'],
    provideSignatureHelp(model, p) {
      const call = callAt(model.getValueInRange(new Range(Math.max(1, p.lineNumber - 20), 1, p.lineNumber, p.column)).replace(/#.*$/gm, ''));
      if (!call) return null;
      const found = definition(model, p.lineNumber, call.name), c = words.cards[call.name];
      const label = found?.block.params.length && !found.local ? signature(found.block) : c && c.kind !== 'word' ? c.template : null;
      if (!label) return null;
      const inside = label.slice(label.indexOf('(') + 1, label.lastIndexOf(')')), parameters: { label: [number, number] }[] = [];
      let open = 0, from = label.indexOf('(') + 1;
      [...inside + ','].forEach((s, i) => {
        open += +'(['.includes(s) - +')]'.includes(s);
        if (s === ',' && !open) { const end = label.indexOf('(') + 1 + i; parameters.push({ label: [from + (label[from] === ' ' ? 1 : 0), end] }); from = end + 1; }
      });
      return { value: { signatures: [{ label, parameters, documentation: { value: found ? '' : c?.text ?? '' } }], activeSignature: 0, activeParameter: Math.min(call.argument, parameters.length - 1) }, dispose() {} };
    },
  });

  // ---- explaining
  languages.registerHoverProvider(ID, {
    provideHover(model, p) {
      const w = wordAt(model, p);
      if (!w) return null;
      const contents: IMarkdownString[] = [], c = words.cards[w.name], after = model.getLineContent(p.lineNumber).slice(w.range.endColumn - 1);
      // `var a = 1`, not `var(list)`: a kind of thing, with the options it can have
      const kind = /^\s*$/.test(w.before) && /^ +[A-Za-z\u0370-\u03ff"]|^\s*$/.test(after) ? kindOf(w.name) : undefined;
      if (kind) {
        const name = after.match(/^ +((?:[A-Za-z]|[\u0370-\u03ff])\w*)/)?.[1], type = name ? project.type(name) : null, all = optionsOf(w.name, type);
        const now = w.name === 'var' && name && type ? ` \`${name}\` is ${/^[aeiou]/.test(kindText(type)) ? 'an' : 'a'} ${kindText(type)} now.` : '';
        contents.push({ value: `**${w.name}**: ${kind.says}${now}` });
        if (all.length) contents.push({ value: `Options, on lines of their own underneath:\n\n${all.map(o => `- \`${o}\`: ${allowed(o)}`).join('\n')}` });
        else if (w.name === 'var') contents.push({ value: 'Its options are those of its value: a number can have a `slider`, a point a `pointSize`.' });
        return { range: w.range, contents };
      }
      const isOption = /^\s+$/.test(w.before) && /^\s*:(?!:)/.test(after);
      const owner = w.before.match(/((?:[A-Za-z]|[\u0370-\u03ff])\w*)\.$/)?.[1], of = owner ? project.card(owner) : null;
      if (of?.holds?.includes(w.name)) contents.push({ value: `**${w.name}** of ${owner}` }, { value: of.about?.[w.name] ?? '' });
      if (isOption && OPTIONS[w.name]) {
        contents.push({ value: `**${w.name}**: ${OPTIONS[w.name]!.says ?? c?.text ?? ''}` }, { value: values(w.name) });
        return { range: w.range, contents };
      }
      const found = contents.length || isOption ? null : definition(model, p.lineNumber, w.name);
      if (found?.local) contents.push({ value: `**${w.name}**, ${found.local.what} of ${found.block.title}` });
      else if (found) {
        const value = live.value(w.name);
        contents.push({ value: fence(textOf(found.model, found.block)) });
        const file = project.fileOf(found.model)!, here = found.model === model && p.lineNumber === found.block.from;
        const link = here ? '' : ` [show me](command:${SHOW}?${encodeURIComponent(JSON.stringify([file, found.block.from]))} "Go to where it is defined")`;
        contents.push({ value: about(w.name, found.block) + (value ? `, now \`${value.text}\`` : '') + (found.model === model ? '' : `, in ${file}`) + link, isTrusted: { enabledCommands: [SHOW] } });
      } else if (!contents.length && c) contents.push({ value: fence(c.template) }, { value: c.text + (hidden.has(w.name) ? '\n\nA function Desmos’s own editor doesn’t know. Don’t edit this line in Desmos.' : '') });
      else if (!contents.length && functions.has(w.name)) contents.push({ value: `**${w.name}**, a function of Desmos` });
      return contents.length ? { range: w.range, contents } : null;
    },
  });

  // ---- going to and renaming
  const spots = (model: Model, line: number, name: string): { model: Model; place: Place }[] => {
    const found = definition(model, line, name);
    if (!found) return [];
    const inBlock = found.local ? { from: Math.min(found.block.from, scopeStart(found.block, name)), to: found.local.until } : null;
    const models = found.local ? [model] : project.names().map(f => project.model(f)!);
    return models.flatMap(m => uses(m.getValue(), name).filter(u => inBlock ? u.line >= inBlock.from && u.line <= inBlock.to : !project.local(m, u.line, name) && project.find(name, { model: m, line: u.line })?.block === found.block)
      .map(place => ({ model: m, place })));
  };
  const scopeStart = (b: Block, name: string) => { let from = b.from; for (let x: Block | null = b; x; x = x.home) if (x.params.includes(name)) from = x.from; return from; };

  languages.registerDefinitionProvider(ID, {
    provideDefinition(model, p) {
      const w = wordAt(model, p), found = w && definition(model, p.lineNumber, w.name);
      return found ? { uri: found.model.uri, range: at(found.place, w.name) } : null;
    },
  });
  languages.registerReferenceProvider(ID, {
    provideReferences(model, p) { const w = wordAt(model, p); return w ? spots(model, p.lineNumber, w.name).map(s => ({ uri: s.model.uri, range: at(s.place, w.name) })) : []; },
  });
  languages.registerDocumentHighlightProvider(ID, {
    provideDocumentHighlights(model, p) { const w = wordAt(model, p); return w ? spots(model, p.lineNumber, w.name).filter(s => s.model === model).map(s => ({ range: at(s.place, w.name) })) : []; },
  });
  languages.registerRenameProvider(ID, {
    resolveRenameLocation(model, p) {
      const w = wordAt(model, p);
      return w && definition(model, p.lineNumber, w.name) ? { range: w.range, text: w.name } : { range: new Range(1, 1, 1, 1), text: '', rejectReason: 'Only names of your own program can be renamed.' };
    },
    provideRenameEdits(model, p, to) {
      const w = wordAt(model, p);
      if (!w) return null;
      const reject = (rejectReason: string) => ({ edits: [], rejectReason });
      if (!/^(?:[A-Za-z]|[\u0370-\u03ff])[A-Za-z0-9_]*$/.test(to)) return reject('A name is letters and digits, and starts with a letter.');
      if (functions.has(to) && !words.yields.includes(to) || hidden.has(to) || words.keywords.includes(to)) return reject(`${to} already means something in Hotplot.`);
      if (to !== w.name && definition(model, p.lineNumber, to)) return reject(`${to} is already used.`);
      return { edits: spots(model, p.lineNumber, w.name).map(s => ({ resource: s.model.uri, versionId: s.model.getVersionId(), textEdit: { range: at(s.place, w.name), text: to } })) };
    },
  });
  languages.registerDocumentSymbolProvider(ID, {
    provideDocumentSymbols(model) {
      const made = new Map<Block, languages.DocumentSymbol>(), top: languages.DocumentSymbol[] = [];
      for (const b of project.blocks(model)) {
        const range = new Range(b.from, 1, b.to, model.getLineMaxColumn(Math.min(b.to, model.getLineCount())));
        const s: languages.DocumentSymbol = { name: b.title || ' ', detail: '', kind: SYMBOL[b.kind], tags: [], range, selectionRange: new Range(b.from, b.column, b.from, b.column + (b.name?.length ?? 1)), children: [] };
        made.set(b, s);
        (b.home ? made.get(b.home)!.children! : top).push(s);
      }
      return top;
    },
  });

  // ---- colours: what a name is; swatches beside rgb(...)
  const legend = { tokenTypes: ['variable', 'method', 'parameter', 'class', 'property'], tokenModifiers: [] };
  languages.registerDocumentSemanticTokensProvider(ID, {
    getLegend: () => legend, releaseDocumentSemanticTokens() {},
    provideDocumentSemanticTokens(model) {
      const data: number[] = [], lines = model.getLinesContent();
      let line = 0, column = 0;
      const known = new Map<string, number>();
      for (const f of project.names()) for (const b of project.blocks(project.model(f)!)) if (b.name) known.set(b.name, b.kind === 'part' ? 3 : b.kind === 'function' || b.kind === 'action' || b.kind === 'sequence' ? 1 : 0);
      const own = new Map<Block, Map<string, number>>();
      lines.forEach((text, i) => {
        const block = project.blockAt(model, i + 1);
        let names = block && own.get(block);
        if (block && !names) own.set(block, names = new Map(project.locals(model, i + 1).map(l => [l.name, l.what === 'parameter' ? 2 : 0])));
        for (const m of text.matchAll(/#.*$|"(?:[^"\\]|\\.)*"?|(?:[A-Za-z]|[\u0370-\u03ff])[A-Za-z0-9_]*/g)) {
          if (m[0][0] === '#' || m[0][0] === '"') continue;
          const after = text.slice(m.index + m[0].length), option = /^\s*$/.test(text.slice(0, m.index)) && m.index > 0 && /^\s*:(?!:)/.test(after);
          const kind = option ? undefined : text[m.index - 1] === '.' && !functions.has(m[0]) ? 4 : names?.get(m[0]) ?? known.get(m[0]);
          if (kind === undefined) continue;
          data.push(i - line, i === line ? m.index - column : m.index, m[0].length, kind, 0);
          line = i; column = m.index;
        }
      });
      return { data: new Uint32Array(data) };
    },
  });
  const RGB = /\brgb\( *(\d+(?:\.\d+)?) *, *(\d+(?:\.\d+)?) *, *(\d+(?:\.\d+)?) *\)|"#([0-9a-fA-F]{6})"/g;
  languages.registerColorProvider(ID, {
    provideDocumentColors(model) {
      return model.getLinesContent().flatMap((text, i) => [...text.matchAll(RGB)].map(m => {
        const [red, green, blue] = m[4] ? [0, 2, 4].map(k => parseInt(m[4]!.slice(k, k + 2), 16) / 255) : [m[1], m[2], m[3]].map(x => Math.min(Number(x) / 255, 1));
        return { range: new Range(i + 1, m.index + 1, i + 1, m.index + 1 + m[0].length), color: { red: red!, green: green!, blue: blue!, alpha: 1 } };
      }));
    },
    provideColorPresentations(model, { color, range }) {
      const parts = [color.red, color.green, color.blue].map(x => Math.round(x * 255));
      const hex = `"#${parts.map(x => x.toString(16).padStart(2, '0')).join('')}"`, rgb = `rgb(${parts.join(', ')})`;
      return (model.getValueInRange(range).startsWith('"') ? [hex] : [rgb]).map(label => ({ label, textEdit: { range, text: label } }));
    },
  });

  languages.registerDocumentFormattingEditProvider(ID, {
    async provideDocumentFormattingEdits(model) {
      const file = project.fileOf(model), alone = project.names().length === 1;
      const { text } = await ask('tidy', { text: model.getValue(), types: alone ? true : null });
      return text === model.getValue() || file !== project.fileOf(model) ? [] : [{ range: model.getFullModelRange(), text }];
    },
  });
}

/** the text of a block, not more than fits a card */
export function textOf(model: Model, b: Block) {
  const most = 14, lines = model.getLinesContent().slice(b.from - 1, b.to).map(l => l.slice(b.indent));
  return lines.length > most ? [...lines.slice(0, most), `# … ${lines.length - most} more lines`].join('\n') : lines.join('\n');
}
