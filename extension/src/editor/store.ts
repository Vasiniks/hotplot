// Programs and settings, kept in the browser. A program belongs to a graph by the graph's address.
import type { Saved } from './sync.ts';

interface Kept extends Saved { title: string; at: number }
const MOST = 200, key = (graph: string) => `program:${graph}`;

export const LAST = 'last';                                   // the program of an unsaved graph that another one replaced

export async function kept(graph: string): Promise<Kept | null> { const k = key(graph); return ((await chrome.storage.local.get(k))[k] as Kept | undefined) ?? null; }

export async function keep(graph: string, saved: Saved, title: string) {
  await chrome.storage.local.set({ [key(graph)]: { ...saved, title, at: Date.now() } });
  const all = Object.entries(await chrome.storage.local.get(null)).filter(([k]) => k.startsWith('program:')) as [string, Kept][];
  if (all.length > MOST) await chrome.storage.local.remove(all.sort((a, b) => a[1].at - b[1].at).slice(0, all.length - MOST).map(([k]) => k));
}

export interface Settings { theme: 'light' | 'dark'; values: boolean; tint: boolean; files: boolean; wrap: boolean; lists: boolean; size: number }
const FIRST: Settings = { theme: 'light', values: true, tint: false, files: true, wrap: false, lists: true, size: 14 };

export async function settings(): Promise<Settings> { return { ...FIRST, ...(await chrome.storage.local.get('settings')).settings as Partial<Settings> | undefined }; }
export const setSettings = (s: Settings) => chrome.storage.local.set({ settings: s });
