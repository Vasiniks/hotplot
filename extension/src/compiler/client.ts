// The Hotplot compiler, in a worker of its own so that typing never waits for it.
import type { Graph } from '../shared/graph.ts';

export type Files = Record<string, string>;
export interface Told { file: string | null; line: number | null; text: string }
export interface Card { kind: 'part' | 'use' | 'sequence'; line: number; text: string; holds?: string[]; about?: Record<string, string>; of?: string }
export interface Program {
  graph: Graph;
  count: number;
  /** item -> file, line, made together with others */
  ids: Record<string, [string, number, boolean]>;
  places: Record<string, Record<string, [number, number]>>;
  /** what each definition is: kind, a list?, parameters */
  types: Record<string, [string, boolean, string[] | null]>;
  parts: Record<string, Record<string, Card>>;
  hidden: string[];
  notes: Told[];
  warnings: Told[];
}
export interface WrittenBack { files: Files; ids: Record<string, string>; left: { id: string; why: string }[]; lines: [string, number][] }
export interface Words {
  functions: string[]; yields: string[]; hidden: string[]; options: string[]; values: string[]; keywords: string[]; types: string[];
  colors: Record<string, string>; letters: string; signs: Record<string, string>;
  cards: Record<string, { kind: string; template: string; text: string; example?: string; value?: string }>;
}

interface Answers {
  compile: Program | { mistakes: Told[] };
  back: WrittenBack;
  import: { files: Files };
  tidy: { text: string };
  from_desmos: { text: string; left: number };
  explain: { text: string };
  words: Words;
}
interface Requests {
  compile: { files: Files };
  back: { files: Files; before: Graph; after: Graph };
  import: { graph: Graph };
  tidy: { text: string; types: boolean | null };
  from_desmos: { text: string };
  explain: { files: Files; name: string };
  words: object;
}

export class CompilerError extends Error {
  readonly line: number | null;
  constructor(message: string, line: number | null = null) { super(message); this.line = line; }
}

const waiting = new Map<number, { done: (answer: string) => void; failed: (why: Error) => void }>();
let worker: Worker | null = null, turn = 0;

function start() {
  worker = new Worker('compiler.js', { type: 'module' });
  worker.onmessage = e => { const { turn, answer } = e.data as { turn: number; answer: string }; waiting.get(turn)?.done(answer); waiting.delete(turn); };
  worker.onerror = e => {                                     // it is started again with the next question
    for (const w of waiting.values()) w.failed(new CompilerError(`The compiler stopped: ${e.message}`));
    waiting.clear(); worker?.terminate(); worker = null;
  };
  return worker;
}

export async function ask<K extends keyof Requests>(what: K, request: Requests[K]): Promise<Answers[K]> {
  const body = JSON.stringify({ do: what, ...request });
  const text = await new Promise<string>((done, failed) => {
    waiting.set(++turn, { done, failed });
    (worker ?? start()).postMessage({ turn, body });
  });
  const answer = JSON.parse(text) as Answers[K] & { error?: string; line?: number };
  if (answer.error !== undefined) throw new CompilerError(answer.error, answer.line ?? null);
  return answer;
}
