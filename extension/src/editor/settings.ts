// graph.settings in Monaco: its colours, what can stand there, and what each line is.
import { languages } from 'monaco-editor/editor';
import { SETTINGS } from '../shared/settings.ts';

export const SETTINGS_ID = 'hotplot-settings';

export function registerSettings() {
  languages.register({ id: SETTINGS_ID });
  languages.setLanguageConfiguration(SETTINGS_ID, { autoClosingPairs: [{ open: '"', close: '"', notIn: ['string'] }], wordPattern: /-?\d+(?:\.\d+)?|[A-Za-z]\w*/ });
  languages.setMonarchTokensProvider(SETTINGS_ID, {
    defaultToken: '', names: Object.keys(SETTINGS),
    tokenizer: { root: [
      [/^(\s*)([A-Za-z]\w*)(?=\s*:)/, ['', { cases: { '@names': 'option', '@default': 'variable' } }]],
      [/"(?:[^"\\]|\\.)*"?/, 'string'], [/\b(?:yes|no|true|false)\b/, 'constant'], [/\b(?:to|x|y)\b/, 'keyword'], [/-?\d+(?:\.\d+)?(?:[eE][-+]?\d+)?/, 'number'], [/[:,]/, 'operator'],
    ] },
  } as languages.IMonarchLanguage);
  languages.registerCompletionItemProvider(SETTINGS_ID, {
    triggerCharacters: [':', ' '],
    provideCompletionItems(model, p) {
      const before = model.getLineContent(p.lineNumber).slice(0, p.column - 1), word = model.getWordUntilPosition(p), named = before.match(/^\s*(\w+)\s*:/)?.[1];
      const range = { startLineNumber: p.lineNumber, endLineNumber: p.lineNumber, startColumn: named ? before.search(/:/) + 2 + (before.match(/:(\s*)/)![1]!.length) : word.startColumn, endColumn: p.column };
      if (named) return { suggestions: (SETTINGS[named]?.values ?? []).map((v, i) => ({ label: v, kind: languages.CompletionItemKind.Value, insertText: v, range, sortText: String(i) })) };
      const there = new Set(model.getLinesContent().filter((_, i) => i !== p.lineNumber - 1).map(l => l.split(':')[0]!.trim()));
      return { suggestions: Object.entries(SETTINGS).filter(([n]) => !there.has(n)).map(([n, s]) => ({ label: n, kind: languages.CompletionItemKind.Property, insertText: `${n}: `, range, documentation: s.says, command: { id: 'editor.action.triggerSuggest', title: '' } })) };
    },
  });
  languages.registerHoverProvider(SETTINGS_ID, {
    provideHover(model, p) {
      const name = model.getLineContent(p.lineNumber).split(':')[0]!.trim(), s = SETTINGS[name];
      return s ? { contents: [{ value: `**${name}**` }, { value: s.says }, { value: `Can be \`${s.values.join('`, `')}\`` }] } : null;
    },
  });
}
