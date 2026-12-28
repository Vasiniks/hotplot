// The two looks of the editor: light is part of Desmos, white like its list, with a coloured dot for each item; dark is VS Code with our red.
// What is around the text is in editor.css, the buttons on the page are in page.css.
import { editor } from 'monaco-editor/editor';

export type Look = 'light' | 'dark';

const token = (names: string, foreground: string, fontStyle?: string) => names.split(' ').map(t => ({ token: t, foreground, ...(fontStyle ? { fontStyle } : {}) }));

const DARK = [
  ...token('comment', '6A9955'), ...token('string', 'CE9178'), ...token('number constant', 'B5CEA8'), ...token('keyword', 'C586C0'),
  ...token('type', '4EC9B0'), ...token('option', '9CDCFE'), ...token('builtin function', 'DCDCAA'), ...token('hidden', 'F48FB1', 'underline'),
  ...token('variable property', '9CDCFE', 'italic'), ...token('parameter', '9CDCFE', 'italic bold'), ...token('action method', 'DCDCAA', 'italic'),
  ...token('part class', '4EC9B0', 'italic'), ...token('title', 'D7BA7D'), ...token('operator', 'D4D4D4'), ...token('arrow', 'C586C0'),
];
const LIGHT = [
  ...token('comment', '767676'), ...token('string', '2F7D3C'), ...token('number constant', '2F2F2F'), ...token('keyword', 'C22A12'),
  ...token('type', 'C22A12'), ...token('option', '666666'), ...token('builtin function', '2D70B3'), ...token('hidden', '7B3FA0', 'underline'),
  ...token('variable property', '1D1D1D', 'italic'), ...token('parameter', '1D1D1D', 'italic bold'), ...token('action method', '1D1D1D', 'italic'),
  ...token('part class', '1D1D1D', 'italic'), ...token('title', '2F7D3C'), ...token('operator', '555555'), ...token('arrow', 'C22A12'),
];

export function defineThemes() {
  editor.defineTheme('hotplot-dark', {
    base: 'vs-dark', inherit: true, rules: DARK,
    colors: {
      'editor.background': '#1F1F1F', 'editor.foreground': '#CCCCCC', 'editorLineNumber.foreground': '#6E7681', 'editorLineNumber.activeForeground': '#CCCCCC',
      'editorGutter.background': '#1F1F1F', 'editorWidget.background': '#202020', 'editorWidget.border': '#454545', 'editorSuggestWidget.background': '#202020',
      'editorHoverWidget.background': '#202020', 'input.background': '#313131', 'focusBorder': '#F2542D', 'editorCursor.foreground': '#FF7A45', 'editorSuggestWidget.selectedBackground': '#5A2416', 'list.activeSelectionBackground': '#5A2416',
      'list.focusBackground': '#5A2416', 'editorSuggestWidget.highlightForeground': '#FF9A70', 'editorSuggestWidget.focusHighlightForeground': '#FF9A70', 'progressBar.background': '#F2542D', 'editorInlayHint.background': '#00000000',
      'editorInlayHint.foreground': '#8A8A8A', 'editorIndentGuide.background1': '#404040', 'editorIndentGuide.activeBackground1': '#707070', 'editorStickyScroll.background': '#1F1F1F',
    },
  });
  editor.defineTheme('hotplot-light', {
    base: 'vs', inherit: true, rules: LIGHT,
    colors: {
      'editor.background': '#FFFFFF', 'editor.foreground': '#333333', 'editorLineNumber.foreground': '#8C8C8C', 'editorLineNumber.activeForeground': '#333333', 'editorGutter.background': '#F4F4F4',
      'editor.lineHighlightBackground': '#FDF1ED', 'editor.lineHighlightBorder': '#00000000', 'editor.selectionBackground': '#F9D3C7', 'editor.inactiveSelectionBackground': '#FBE6DF', 'editorCursor.foreground': '#C22A12',
      'editorWidget.background': '#FAFAFA', 'editorWidget.border': '#C8C8C8', 'focusBorder': '#D13C20', 'progressBar.background': '#D13C20',
      'editorSuggestWidget.selectedBackground': '#FBE3DC', 'editorSuggestWidget.selectedForeground': '#222222', 'editorSuggestWidget.selectedIconForeground': '#222222', 'editorSuggestWidget.highlightForeground': '#C22A12', 'editorSuggestWidget.focusHighlightForeground': '#C22A12',
      'list.activeSelectionBackground': '#FBE3DC', 'list.activeSelectionForeground': '#222222', 'list.focusBackground': '#FBE3DC', 'list.focusForeground': '#222222', 'quickInputList.focusBackground': '#FBE3DC', 'quickInputList.focusForeground': '#222222',
      'menu.selectionBackground': '#FBE3DC', 'menu.selectionForeground': '#222222', 'textLink.foreground': '#2D70B3', 'textLink.activeForeground': '#2D70B3',
      'editorInlayHint.background': '#00000000', 'editorInlayHint.foreground': '#737373', 'editorIndentGuide.background1': '#E2E2E2', 'editorIndentGuide.activeBackground1': '#A8A8A8', 'editorStickyScroll.background': '#FFFFFF',
    },
  });
}

const TEXT: Record<Look, { fontFamily: string; lineHeight: number }> = {
  light: { fontFamily: '"IBM Plex Mono", Consolas, "Cascadia Mono", Menlo, Monaco, "Courier New", monospace', lineHeight: 1.5 },
  dark: { fontFamily: 'Consolas, "Cascadia Mono", Menlo, Monaco, "Courier New", monospace', lineHeight: 1.36 },
};

export function wear(look: Look, view: editor.IStandaloneCodeEditor) {
  document.documentElement.dataset.look = look;
  editor.setTheme(`hotplot-${look}`);
  view.updateOptions(TEXT[look]);
}

/** letters are measured once: again when our font is there */
export async function loadFont() {
  await Promise.all(['', 'italic ', 'bold ', 'italic bold '].map(style => document.fonts.load(`${style}14px "IBM Plex Mono"`)));
  editor.remeasureFonts();
}
