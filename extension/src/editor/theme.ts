// Colours of the editor and of the window around it: VS Code's own light and dark, so that eyes used to it find everything.
import { editor } from 'monaco-editor/editor';

export type Look = 'dark' | 'light';

const token = (names: string, foreground: string, fontStyle?: string) => names.split(' ').map(t => ({ token: t, foreground, ...(fontStyle ? { fontStyle } : {}) }));

const DARK = [
  ...token('comment', '6A9955'), ...token('string', 'CE9178'), ...token('number constant', 'B5CEA8'), ...token('keyword', 'C586C0'),
  ...token('type', '4EC9B0'), ...token('option', '9CDCFE'), ...token('builtin function', 'DCDCAA'), ...token('hidden', 'F48FB1', 'underline'),
  ...token('variable property', '9CDCFE', 'italic'), ...token('parameter', '9CDCFE', 'italic bold'), ...token('action method', 'DCDCAA', 'italic'),
  ...token('part class', '4EC9B0', 'italic'), ...token('title', 'D7BA7D'), ...token('operator', 'D4D4D4'), ...token('arrow', 'C586C0'),
];
const LIGHT = [
  ...token('comment', '008000'), ...token('string', 'A31515'), ...token('number constant', '098658'), ...token('keyword', 'AF00DB'),
  ...token('type', '267F99'), ...token('option', '0451A5'), ...token('builtin function', '795E26'), ...token('hidden', 'B0126F', 'underline'),
  ...token('variable property', '001080', 'italic'), ...token('parameter', '001080', 'italic bold'), ...token('action method', '795E26', 'italic'),
  ...token('part class', '267F99', 'italic'), ...token('title', '800000'), ...token('operator', '3B3B3B'), ...token('arrow', 'AF00DB'),
];

export function defineThemes() {
  editor.defineTheme('hotplot-dark', {
    base: 'vs-dark', inherit: true, rules: DARK,
    colors: {
      'editor.background': '#1F1F1F', 'editor.foreground': '#CCCCCC', 'editorLineNumber.foreground': '#6E7681', 'editorLineNumber.activeForeground': '#CCCCCC',
      'editorGutter.background': '#1F1F1F', 'editorWidget.background': '#202020', 'editorWidget.border': '#454545', 'editorSuggestWidget.background': '#202020',
      'editorHoverWidget.background': '#202020', 'input.background': '#313131', 'focusBorder': '#0078D4', 'editorInlayHint.background': '#00000000',
      'editorInlayHint.foreground': '#8A8A8A', 'editorIndentGuide.background1': '#404040', 'editorIndentGuide.activeBackground1': '#707070', 'editorStickyScroll.background': '#1F1F1F',
    },
  });
  editor.defineTheme('hotplot-light', {
    base: 'vs', inherit: true, rules: LIGHT,
    colors: {
      'editor.background': '#FFFFFF', 'editor.foreground': '#3B3B3B', 'editorLineNumber.foreground': '#6E7681', 'editorLineNumber.activeForeground': '#171184',
      'editorWidget.background': '#F8F8F8', 'editorWidget.border': '#C8C8C8', 'focusBorder': '#005FB8', 'editorInlayHint.background': '#00000000', 'editorInlayHint.foreground': '#737373',
      'editorIndentGuide.background1': '#D3D3D3', 'editorIndentGuide.activeBackground1': '#939393',
    },
  });
}

export function wear(look: Look) {
  document.documentElement.dataset.look = look;
  editor.setTheme(`hotplot-${look}`);
}
