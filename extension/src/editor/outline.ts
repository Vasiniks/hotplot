// What stands where in a program: its blocks, names and scopes, read from the text alone, so it also works while a line is half typed.

export type Kind = 'include' | 'value' | 'function' | 'color' | 'action' | 'shown' | 'note' | 'folder' | 'part' | 'sequence';

export interface Block {
  /** lines, counted from 1, both included */
  from: number;
  to: number;
  indent: number;
  kind: Kind;
  /** what it defines, if anything */
  name: string | null;
  /** where the name stands: column from 1 */
  column: number;
  params: string[];
  /** what to call it in a list */
  title: string;
  /** the folder or part it stands in */
  home: Block | null;
}

export interface Place { line: number; column: number }

export interface Local { name: string; line: number; column: number; what: 'parameter' | 'local variable' | 'loop variable'; until: number }

const WORD = '(?:[A-Za-z]|[\\u0370-\\u03ff])[A-Za-z0-9_]*';
export const NAME = new RegExp(WORD, 'g');
const TYPES = 'num|number|numbers|list|point|points|color|colors|shape|shapes|part';
const HEAD = new RegExp(`^(?:draw +)?(?:var +|fcn +|action +|(?:${TYPES}) +(?=[^=]*=))?(${WORD}) *(\\([^()]*\\))? *(=(?!=)|$)`);
const TITLE = new RegExp(`^(?:"(?:[^"\\\\]|\\\\.)*"|${WORD}(?: +\\w+)*)$`);
const NO_TITLE = /^(?:(?:ticker|every|if|then|else|with|for|action|when|match|table|record|enum|image|sequence|part|include|raw)\b|quote$)/;
const OPTION = /^[A-Za-z]+(?:3D[a-z]+)? *:(?!:)/;
const TOKEN = /#.*$|"(?:[^"\\]|\\.)*"?|(?:[A-Za-z]|[\u0370-\u03ff])[A-Za-z0-9_]*|\d+(?:\.\d+)?|./gm;

const depth = (line: string) => line.search(/\S/);
/** without comments, and texts emptied, every sign in its place */
export const bare = (line: string) => line.replace(/"(?:[^"\\]|\\.)*"?|#.*$/g, m => m[0] === '#' ? ' '.repeat(m.length) : `"${' '.repeat(Math.max(m.length - 2, 0))}${m.length > 1 ? '"' : ''}`);

/** which lines start in a text that began above them. One that is never closed ends where a line stands too far left, as the compiler reads it */
export function inTexts(lines: string[]): boolean[] {
  const out: boolean[] = [];
  let step = -1;                                               // how far in a text has to stand to go on; -1: none is open
  lines.forEach((line, i) => {
    if (step >= 0) {
      const next = lines.slice(i).find(l => /\S/.test(l));
      if (!next || depth(next) < step) step = -1;
    }
    out.push(step >= 0);
    const plain = (step >= 0 ? '"' : '') + line, open = plain.replace(/"(?:[^"\\]|\\.)*"|#.*$/g, m => m[0] === '#' ? '' : ' '.repeat(m.length)).indexOf('"');
    if (open < 0) step = -1;
    else if (step < 0) step = depth(line) + (open > depth(line) ? 4 : 0);
  });
  return out;
}

/** a quote, if this line (from 1) starts in a text: put in front, the line reads right by itself */
export const opening = (lines: string[], line: number) => inTexts(lines.slice(0, line))[line - 1] ? '"' : '';

/** bare() of every line, knowing which of them start in a text */
const bareLines = (lines: string[], inside = inTexts(lines)) => lines.map((l, i) => inside[i] ? bare('"' + l).slice(1) : bare(l));

export function outline(text: string): Block[] {
  const lines = text.split(/\r?\n/), inside = inTexts(lines), plain = bareLines(lines, inside), out: Block[] = [];
  const depth = (line: string, i = -1) => i >= 0 && inside[i] ? Infinity : line.search(/\S/);      // the rows of a text belong to where it began
  const last = (i: number) => {
    const d = depth(lines[i]!);
    let to = i;
    for (let j = i + 1; j < lines.length; j++) { const e = depth(lines[j]!, j); if (e >= 0 && e <= d) break; if (e > d) to = j; }
    return to;
  };
  /** a title alone on its line, with more than options under it */
  const isFolder = (i: number, to: number) => {
    const t = plain[i]!.trim().replace(/ +$/, '');
    if (!TITLE.test(t) || NO_TITLE.test(t)) return false;
    const d = depth(lines[i]!);
    let step = 0;
    for (let j = i + 1; j <= to; j++) {
      const e = depth(lines[j]!);
      if (e < 0 || inside[j] || /^\s*#(?!#)/.test(lines[j]!)) continue;
      step ||= e;
      if (e === step && !OPTION.test(plain[j]!.trim())) return e > d;
    }
    return false;
  };
  const walk = (from: number, to: number, home: Block | null) => {
    for (let i = from; i <= to; i++) {
      const line = lines[i]!, indent = depth(line);
      if (indent < 0 || inside[i]) continue;
      const t = plain[i]!.slice(indent).trimEnd(), end = last(i);
      if (/^#/.test(line.slice(indent)) && !/^##/.test(line.slice(indent))) continue;
      const block = (kind: Kind, title: string, name: string | null = null, at = 0, params: string[] = []): Block =>
        ({ from: i + 1, to: end + 1, indent, kind, name, column: indent + at + 1, params, title, home });
      const part = t.match(new RegExp(`^part +(${WORD}) *\\((.*)\\)$`));
      if (part) {
        const params = named(part[2]!);
        const b = block('part', `${part[1]}(${params.join(', ')})`, part[1]!, t.indexOf(part[1]!, 4), params);
        out.push(b); walk(i + 1, end, b); i = end; continue;
      }
      if (/^folder\b/.test(t) || end > i && isFolder(i, end)) {
        const b = block('folder', line.trim().replace(/^folder +/, '').replace(/^"([^"]*)".*$/, '$1') || 'Folder');
        out.push(b);
        let j = i + 1;
        while (j <= end && (depth(lines[j]!) < 0 || inside[j] || OPTION.test(plain[j]!.trim()))) j++;
        walk(j, end, b); i = end; continue;
      }
      out.push(one(block, t === 'quote' && end > i ? lines[i + 1]!.trim() : line.slice(indent), t, plain.slice(i, end + 1).join('\n').slice(indent)));
      i = end;
    }
  };
  walk(0, lines.length - 1, null);
  colours(out, plain);
  return out;
}

/** the names of parameters: "text, place = (0, 0)" -> text, place */
function named(list: string) {
  let open = 0;
  const flat = [...list].map(c => { open += +'(['.includes(c) - +')]'.includes(c); return open || c === ')' || c === ']' ? ' ' : c; }).join('');
  return flat.split(',').map(x => x.split('=')[0]!.trim()).filter(Boolean);
}

function one(block: (kind: Kind, title: string, name?: string | null, at?: number, params?: string[]) => Block, line: string, t: string, all: string): Block {
  const short = line.length > 48 ? line.slice(0, 47) + '…' : line;
  if (/^##/.test(line)) return block('note', short.slice(2).trim());
  if (/^(quote *)?"[^"]*"?$|^quote$/.test(t)) return block('note', short.replace(/^quote */, '').replace(/"/g, ''));
  if (/^(ticker|every)\b/.test(t)) return block('action', 'ticker');
  const sequence = t.match(new RegExp(`^sequence +(${WORD})`));
  if (sequence) return block('sequence', sequence[1]!, sequence[1]!, t.indexOf(sequence[1]!, 8));
  if (/^include\b/.test(t)) return block('include', line.match(/"([^"]*)"/)?.[1] || short);
  if (/^(image\b|raw\b)/.test(t)) return block('shown', line.match(/"([^"]*)"/)?.[1] || short);
  const group = t.match(new RegExp(`^(?:table|record|enum) +(${WORD})`));
  if (group) return block('value', group[1]!, group[1]!, t.indexOf(group[1]!, 4));
  const action = t.match(new RegExp(`^action +(${WORD}) *(\\([^()]*\\))?$`)), m = action ?? t.match(HEAD) ?? null;
  const head = t.match(HEAD);
  if (action || m && head?.[3] === '=' && !(/^[xyr]$/.test(m[1]!) && !m[2])) {
    const name = m![1]!, params = named(m![2]?.slice(1, -1) ?? '');
    const kind: Kind = action || /^action\b/.test(t) || /->/.test(all.replace(/\n *click *:[^]*$/, '')) ? 'action'
      : m![2] ? 'function'
      : /^draw\b/.test(t) || /\n *show *: *yes\b/.test(all) || /^(shape|shapes)\b/.test(t) ? 'shown'
      : /^colors?\b/.test(t) || /=\s*(?:[^]*\b)?(?:rgb|hsv|okhsv|oklab|oklch|lab)\s*\(/.test(all) ? 'color' : 'value';
    return block(kind, name + (m![2] ?? ''), name, t.search(new RegExp(`${escape(name)} *(\\(|=|$)`)), params);
  }
  return block('shown', line.match(/^"([^"]*)" *:/)?.[1] || short);
}

export const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** a value made only of colours is a colour; one made only of actions an action */
function colours(blocks: Block[], plain: string[]) {
  const named = new Map(blocks.filter(b => b.name).map(b => [b.name!, b]));
  for (let more = true; more;) {
    more = false;
    for (const b of named.values()) {
      if (b.kind !== 'value') continue;
      const body = plain.slice(b.from - 1, b.to).join('\n').replace(/^[^=]*=/, '').replace(/\bif\b[^]*?\bthen\b/g, ' ').replace(/\n *\w+ *:[^]*$/, '');
      const used = (body.match(/(?:[A-Za-z]|[\u0370-\u03ff])\w*|\d/g) ?? []).filter(w => w !== 'else');
      for (const kind of ['action', 'color'] as const) if (used.length && used.every(w => named.get(w)?.kind === kind)) { b.kind = kind; more = true; }
    }
  }
}

/** the innermost block a line belongs to */
export function blockAt(blocks: Block[], line: number): Block | null {
  let best: Block | null = null;
  for (const b of blocks) if (b.from <= line && line <= b.to && (!best || b.indent >= best.indent)) best = b;
  return best;
}

/** names that hold only inside a block: its parameters, those of a part around it, names of steps, loops */
export function locals(text: string, block: Block | null): Local[] {
  const lines = text.split(/\r?\n/), plain = bareLines(lines), out: Local[] = [];
  const add = (name: string, line: number, column: number, what: Local['what'], until: number) => { if (!out.some(x => x.name === name && x.line === line)) out.push({ name, line, column, what, until }); };
  for (let b: Block | null = block; b; b = b.home) {
    const head = plain[b.from - 1] ?? '', open = head.indexOf('(', b.column - 1);
    for (const p of b.params) add(p, b.from, open + head.slice(open).search(new RegExp(`(?<![A-Za-z0-9_])${escape(p)}(?![A-Za-z0-9_])`)) + 1, 'parameter', b.to);
    if (b.kind === 'folder' || b.kind === 'part') continue;
    for (let n = b.from; n <= b.to; n++) {
      const line = plain[n - 1] ?? '';
      if (n > b.from) {
        const m = line.match(new RegExp(`^( +)(${WORD}) *=(?!=)`));
        if (m) {
          let up = n - 1;
          while (up > b.from && (depth(lines[up - 1]!) < 0 || depth(lines[up - 1]!) >= m[1]!.length)) up--;
          add(m[2]!, n, m[1]!.length + 1, /^\s*(for|with)\b/.test(lines[up - 1]!) ? 'loop variable' : 'local variable', b.to);
        }
      }
      for (const m of line.matchAll(new RegExp(`(?:\\b(?:for|with|lower *:)|\\b(?:sum|product|integral) *\\() *(${WORD}) *(?==(?!=)|in\\b)`, 'g')))
        add(m[1]!, n, m.index + m[0].trimEnd().lastIndexOf(m[1]!) + 1, 'loop variable', b.to);
      for (const f of line.matchAll(/\b(?:for|with)\b(.*)/g))
        for (const m of f[1]!.matchAll(new RegExp(`, *(${WORD}) *=(?!=)`, 'g'))) add(m[1]!, n, f.index + f[0].length - f[1]!.length + m.index + m[0].indexOf(m[1]!) + 1, 'loop variable', b.to);
    }
  }
  return out;
}

/** every place of a name in the code; in texts only inside ${ } */
export function uses(text: string, name: string): Place[] {
  const out: Place[] = [], lines = text.split(/\r?\n/), inside = inTexts(lines);
  lines.forEach((line, i) => {
    const before = inside[i] ? 1 : 0;                          // a line in a text is read with a quote in front
    for (const m of ((before ? '"' : '') + line).matchAll(TOKEN)) {
      if (m[0] === name) out.push({ line: i + 1, column: m.index + 1 - before });
      else if (m[0][0] === '"') for (const hole of m[0].matchAll(/\$\{([^}]*)\}/g))
        for (const n of hole[1]!.matchAll(TOKEN)) if (n[0] === name) out.push({ line: i + 1, column: m.index + hole.index + 2 + n.index + 1 - before });
    }
  });
  return out;
}

/** the call the end of `before` stands in, and at which argument */
export function callAt(before: string): { name: string; argument: number } | null {
  const line = bare(before);
  let open = 0, argument = 0;
  for (let i = line.length - 1; i >= 0; i--) {
    const c = line[i]!;
    if (c === ')' || c === ']') open++;
    else if (c === '(' || c === '[') {
      if (open) { open--; continue; }
      const m = c === '(' ? line.slice(0, i).match(new RegExp(`(${WORD})$`)) : null;
      return m ? { name: m[1]!, argument } : null;
    } else if (c === ',' && !open) argument++;
  }
  return null;
}

/** where the cursor stands, from the line before it: code, a comment, a text, or a hole of a text */
export function context(before: string): 'code' | 'comment' | 'text' | 'hole' {
  for (const m of before.matchAll(TOKEN)) {
    const end = m.index + m[0].length;
    if (m[0][0] === '#') return 'comment';
    if (m[0][0] === '"' && end === before.length && !(m[0].length > 1 && /[^\\]"$/.test(m[0]))) return /\$\{[^}]*$/.test(m[0]) ? 'hole' : 'text';
  }
  return 'code';
}

/** lists of more than ten entries on one line: [column of the fourth entry, column of the closing bracket, how many], columns from 1 */
export function longLists(line: string): [number, number, number][] {
  const out: [number, number, number][] = [], open: { sign: string; at: number; commas: number[] }[] = [];
  const plain = bare(line);
  for (let i = 0; i < plain.length; i++) {
    const c = plain[i]!;
    if (c === '[' || c === '(') open.push({ sign: c, at: i, commas: [] });
    else if (c === ',') open.at(-1)?.commas.push(i);
    else if (c === ']' || c === ')') {
      const o = open.pop();
      if (o?.sign === '[' && c === ']' && o.commas.length >= 10) {
        while (out.length && out.at(-1)![0] > o.at) out.pop();
        out.push([o.commas[2]! + 2, i + 1, o.commas.length + 1]);
      }
    }
  }
  return out;
}

/** the smallest change that makes one text of another: [from, to, new text] */
export function difference(a: string, b: string): [number, number, string] | null {
  if (a === b) return null;
  let start = 0, end = 0;
  const most = Math.min(a.length, b.length);
  while (start < most && a[start] === b[start]) start++;
  while (end < most - start && a[a.length - 1 - end] === b[b.length - 1 - end]) end++;
  return [start, a.length - end, b.slice(start, b.length - end)];
}
