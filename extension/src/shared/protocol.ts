// What the three parts say to each other. The page (desmos.com) holds the graph; the editor and the engine are frames of the extension on it.
import type { Graph } from './graph.ts';

/** the value of an item, ready to show */
export interface Shown { text: string; error?: boolean }

export type ToEditor =
  | { type: 'opened'; key: string; title: string; graph: Graph; engine: boolean }      // another graph, or the first one
  | { type: 'edited'; graph: Graph; selected: string | null }                          // somebody changed the graph itself
  | { type: 'applied'; turn: number; graph: Graph; error?: string }                    // the answer to `apply`: the graph as it reads there
  | { type: 'moved'; key: string; title: string }                                      // the same graph at another address: it was saved
  | { type: 'values'; values: Record<string, Shown> }
  | { type: 'selected'; id: string }
  | { type: 'engine'; on: boolean; stats?: string };

export type FromEditor =
  | { type: 'ready' }
  | { type: 'apply'; turn: number; graph: Graph; changed: string[] | 'all' }
  | { type: 'watch'; ids: string[] }                                                   // whose values the editor shows
  | { type: 'select'; id: string }
  | { type: 'run'; latex: string }
  | { type: 'save' }
  | { type: 'close' }
  | { type: 'engine' };

export type ToEngine =
  | { type: 'start'; graph: Graph; list: boolean; title: string }
  | { type: 'title'; title: string }
  | { type: 'load'; graph: Graph }
  | { type: 'apply'; turn: number; graph: Graph; changed: string[] | 'all' }           // the program's changes into the graph as it is now; answered with `state`
  | { type: 'list'; on: boolean }
  | { type: 'state'; turn: number }
  | { type: 'values'; ids: string[] }
  | { type: 'picture'; turn: number; picture: ImageBitmap | null }
  | { type: 'stop'; turn: number };

export type FromEngine =
  | { type: 'ready' }
  | { type: 'started' }
  | { type: 'failed'; why: string; graph: Graph }                                     // `graph`: the last one it had
  | { type: 'values'; values: Record<string, Shown> }
  | { type: 'state'; turn: number; graph: Graph }
  | { type: 'edited'; graph: Graph }
  | { type: 'picture'; turn: number; url: string }                                    // one that only the page may have: some servers allow desmos.com alone
  | { type: 'save' }
  | { type: 'stats'; frame: number; tick: number };

export const HELLO = 'hotplot:hello';
