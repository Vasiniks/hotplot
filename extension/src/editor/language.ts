// Hotplot as Monaco sees it: signs, brackets, colours. What a name is (variable, function, parameter) comes from the outline, on top of this.
import { languages } from 'monaco-editor/editor';
import type { Words } from '../compiler/client.ts';

export const ID = 'hotplot';

export function registerLanguage(words: Words) {
  languages.register({ id: ID, extensions: ['.plot'], aliases: ['Hotplot'] });
  languages.setLanguageConfiguration(ID, {
    comments: { lineComment: '#' },
    brackets: [['(', ')'], ['[', ']']],
    autoClosingPairs: [{ open: '(', close: ')' }, { open: '[', close: ']' }, { open: '"', close: '"', notIn: ['string', 'comment'] }],
    surroundingPairs: [{ open: '(', close: ')' }, { open: '[', close: ']' }, { open: '"', close: '"' }],
    wordPattern: /-?\d+(?:\.\d+)?|(?:[A-Za-z]|[\u0370-\u03ff])[A-Za-z0-9_]*/,
    folding: { offSide: true },
    onEnterRules: [
      { beforeText: /^\s*(folder|action|every|ticker|if|else|when|match|table|enum|record|image|for|with)\b(?!.*(->|=|\bthen\b))[^#]*$/, action: { indentAction: languages.IndentAction.Indent } },
      { beforeText: /^\s*(sequence +\w+|part +\w+ *\(.*\))\s*$/, action: { indentAction: languages.IndentAction.Indent } },
      { beforeText: /^\s*quote\s*$/, action: { indentAction: languages.IndentAction.Indent } },
      // a text goes on one step further in
      { beforeText: /^\s*[^"\s#](?:[^"#]|"(?:[^"\\]|\\.)*")*"(?:[^"\\]|\\.)*$/, action: { indentAction: languages.IndentAction.Indent } },
      { beforeText: /=\s*$/, action: { indentAction: languages.IndentAction.Indent } },
      { beforeText: /^\s*\w+ *:\s*$/, action: { indentAction: languages.IndentAction.Indent } },
    ],
  });
  languages.setMonarchTokensProvider(ID, {
    defaultToken: '', unicode: true,
    keywords: [...words.keywords, 'ticker', 'tick', 'sum', 'product', 'integral', 'part', 'sequence', 'wait', 'repeat'],
    types: [...words.types.filter(t => t !== 'action'), 'var', 'fcn'], values: [...words.values, 'yes', 'no'], functions: words.functions, hidden: words.hidden,
    reserved: words.functions.filter(f => !words.yields.includes(f)),          // score alone is a name of the program
    options: words.options, colors: Object.keys(words.colors),
    tokenizer: {
      root: [
        [/#.*$/, 'comment'],
        [/^(\s*)(quote)(?=\s*(?:"|$))/, ['', 'type']],
        [/^\s*"(?:[^"\\]|\\.)*"\s*$/, 'title'],
        [/^(\s*)([A-Za-z]+(?:3D[a-z]+)?)(?=\s*:(?!:))/, ['', { cases: { '@options': 'option', '@default': 'option' } }]],
        [/"/, 'string', '@text'],
        // `var a`, `num a`: a type; `var(list)`: a function
        [/^(\s*)([a-z]+)(?= +[A-Za-z\u0370-\u03ff])/, ['', { cases: { '@types': 'type', '@keywords': 'keyword', '@functions': 'builtin', '@default': 'variable' } }]],
        [/[A-Za-z\u0370-\u03ff]\w*(?=\s*\()/, { cases: { '@keywords': 'keyword', '@hidden': 'hidden', '@functions': 'builtin', '@default': 'variable' } }],
        [/[πτθ∞]/, 'constant'],
        [/(\.)([A-Za-z]\w*)/, ['operator', { cases: { '@functions': 'builtin', '@default': 'variable' } }]],
        [/[A-Za-z\u0370-\u03ff]\w*/, { cases: { '@keywords': 'keyword', '@values': 'constant', '@colors': 'constant', '@reserved': 'builtin', '@default': 'variable' } }],
        [/\d+(?:\.\d+)?/, 'number'], [/->/, 'arrow'], [/\.\.\.?/, 'operator'], [/[()[\]]/, '@brackets'], [/[-+*/^=<>,;:]/, 'operator'],
      ],
      text: [
        [/\$\{/, 'keyword', '@hole'], [/\\./, 'constant'], [/[^"\\$]+/, 'string'], [/\$/, 'string'], [/"/, 'string', '@pop'],
      ],
      hole: [[/\}/, 'keyword', '@pop'], { include: 'root' }],
    },
  } as languages.IMonarchLanguage);
}
