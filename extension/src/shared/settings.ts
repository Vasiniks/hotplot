// graph.settings: the graph's own settings, one on each line under the name Desmos has for it (hotplot/settings.py reads them).
import type { Graph } from './graph.ts';
import { equal } from './graph.ts';

export const FILE = 'graph.settings';

/** Desmos has more than one calculator, and a graph belongs to one of them; one that says nothing, to the graphing calculator */
export const GEOMETRY = 'geometry-calculator', SPACE = 'graphing-3d';
export const productOf = (graph: Graph) => [GEOMETRY, SPACE].find(p => p === graph.graph.product) ?? null;

const SWITCH = ['yes', 'no'], ARROWS = ['"NONE"', '"POSITIVE"', '"BOTH"'], SCALES = ['"linear"', '"logarithmic"'];
/** what each one is, and what it can be */
export const SETTINGS: Record<string, { says: string; values: string[]; only?: string }> = {
  product: { says: 'Which calculator of Desmos the graph is for: Geometry or 3D. Without it, the graphing calculator.', values: [`"${GEOMETRY}"`, `"${SPACE}"`] },
  viewport: { says: 'What is seen when the graph is opened. Moving the graph changes it.', values: ['x -10 to 10, y -10 to 10'] },
  showGrid: { says: 'The lines of the grid.', values: SWITCH },
  showXAxis: { says: 'The x axis.', values: SWITCH },
  showYAxis: { says: 'The y axis.', values: SWITCH },
  xAxisNumbers: { says: 'The numbers along the x axis.', values: SWITCH },
  yAxisNumbers: { says: 'The numbers along the y axis.', values: SWITCH },
  polarNumbers: { says: 'The angles around a polar grid.', values: SWITCH },
  xAxisStep: { says: 'How far apart the numbers of the x axis are. Without it Desmos chooses.', values: ['1'] },
  yAxisStep: { says: 'How far apart the numbers of the y axis are. Without it Desmos chooses.', values: ['1'] },
  xAxisMinorSubdivisions: { says: 'Into how many parts thin lines cut one step across. 1: no thin lines.', values: ['1', '2', '5'] },
  yAxisMinorSubdivisions: { says: 'Into how many parts thin lines cut one step up. 1: no thin lines.', values: ['1', '2', '5'] },
  xAxisArrowMode: { says: 'Arrows at the ends of the x axis.', values: ARROWS },
  yAxisArrowMode: { says: 'Arrows at the ends of the y axis.', values: ARROWS },
  xAxisLabel: { says: 'What stands beside the x axis.', values: ['""'] },
  yAxisLabel: { says: 'What stands beside the y axis.', values: ['""'] },
  xAxisScale: { says: 'Equal steps across, or equal factors.', values: SCALES },
  yAxisScale: { says: 'Equal steps up, or equal factors.', values: SCALES },
  polarMode: { says: 'A grid of circles.', values: SWITCH },
  degreeMode: { says: 'Angles in degrees.', values: SWITCH },
  squareAxes: { says: 'One step across is as long as one step up.', values: SWITCH },
  restrictGridToFirstQuadrant: { says: 'Grid and axes only where x and y are above 0.', values: SWITCH },
  userLockedViewport: { says: 'Nobody can move or zoom the graph.', values: SWITCH },
  complex: { says: 'Calculates with complex numbers; i is the imaginary unit.', values: SWITCH },
  randomSeed: { says: 'Where random numbers start from: the same seed, the same numbers.', values: ['""'] },
  measureAnglesInDegrees: { says: 'The sizes of angles in degrees.', values: SWITCH, only: GEOMETRY },
  worldRotation3D: { says: 'How the graph is turned: a matrix, row after row. Turning the graph changes it.', values: ['1, 0, 0, 0, 1, 0, 0, 0, 1'], only: SPACE },
  axis3D: { says: 'The direction around which the graph turns by itself.', values: ['0, 0, 1'], only: SPACE },
  speed3D: { says: 'How fast it turns by itself.', values: ['0', '1'], only: SPACE },
  perspectiveDistortion: { says: 'How much smaller things are that lie farther away. 0: not at all.', values: ['0', '1'], only: SPACE },
  showAxis3D: { says: 'The three axes.', values: SWITCH, only: SPACE },
  showNumbers3D: { says: 'The numbers along the axes.', values: SWITCH, only: SPACE },
  showAxisLabels3D: { says: 'The names of the axes.', values: SWITCH, only: SPACE },
  showPlane3D: { says: 'The plane of x and y, with its grid.', values: SWITCH, only: SPACE },
  showBox3D: { says: 'The box around the graph.', values: SWITCH, only: SPACE },
  disableLighting: { says: 'Surfaces in their plain colour, without light and shade.', values: SWITCH, only: SPACE },
  userLockedRotation: { says: 'Nobody can turn the graph.', values: SWITCH, only: SPACE },
};
// the page decides about the product, so no setting that comes or goes
const NAMES = Object.keys(SETTINGS).filter(n => n !== 'product'), SIDES = ['xmin', 'xmax', 'ymin', 'ymax'] as const, DEEP = ['zmin', 'zmax'] as const;
type View = Record<(typeof SIDES)[number], number> & Partial<Record<(typeof DEEP)[number], number>>;

const view = (v: unknown): v is View => !!v && typeof v === 'object' && Object.keys(v).length === ('zmin' in v ? 6 : 4) && ['zmin' in v ? DEEP : [], SIDES].flat().every(s => Number.isFinite((v as View)[s]));
const row = (v: unknown): v is number[] => Array.isArray(v) && v.every(Number.isFinite);
/** a million steps across what is seen are fine enough, and can be read */
function rounded(v: View): View {
  const near = (a: number, b: number) => { const digits = Math.min(Math.max(6 - Math.floor(Math.log10(b - a)), 0), 100); return [a, b].map(x => Number(x.toFixed(digits)) + 0); };
  const [xmin, xmax] = near(v.xmin, v.xmax), [ymin, ymax] = near(v.ymin, v.ymax), deep = v.zmin === undefined ? null : near(v.zmin, v.zmax!);
  return xmin! < xmax! && ymin! < ymax! && !(deep && deep[0]! >= deep[1]!) ? { xmin: xmin!, ymin: ymin!, xmax: xmax!, ymax: ymax!, ...(deep && { zmin: deep[0], zmax: deep[1] }) } : v;
}

/** the settings of a graph that can stand in the file */
export function settingsOf(graph: Graph): Record<string, unknown> {
  const product = productOf(graph), out: Record<string, unknown> = product ? { product } : {};
  for (const name of NAMES) {
    if (SETTINGS[name]!.only && SETTINGS[name]!.only !== product) continue;
    const v = name === 'randomSeed' ? graph.randomSeed : graph.graph[name];
    if (name === 'viewport' ? view(v) : row(v) || ['string', 'number', 'boolean'].includes(typeof v)) out[name] = v;
  }
  return out;
}
export function withSettings(graph: Graph, own: Record<string, unknown>, names: Iterable<string> = NAMES): Graph {
  const paper = { ...graph.graph }, out: Graph = { ...graph, graph: paper };
  for (const name of names) {
    if (name === 'randomSeed') { if (name in own) out.randomSeed = own[name]; }
    else if (name in own) paper[name] = own[name];
    else delete paper[name];
    if (name === 'viewport') delete paper.__v12ViewportLatexStash;      // the same once more, as text
  }
  return out;
}

/** the window's shape says how much is seen up and down: only a view that was moved or zoomed is another one */
function sameView(a: unknown, b: unknown) {
  if (!view(a) || !view(b)) return equal(a, b);
  if (a.zmin !== undefined && b.zmin !== undefined) return [...SIDES, ...DEEP].every(s => Math.abs(a[s]! - b[s]!) <= 2e-6 * (a.xmax - a.xmin));
  const near = (x: number, y: number) => Math.abs(x - y) <= 2e-6 * (a.xmax - a.xmin), middle = (v: View) => (v.ymin + v.ymax) / 2;
  return near(a.xmin, b.xmin) && near(a.xmax, b.xmax) && Math.abs(middle(a) - middle(b)) <= 2e-6 * (a.ymax - a.ymin);
}
const sameTurn = (a: unknown, b: unknown) => row(a) && row(b) ? a.length === b.length && a.every((x, i) => Math.abs(x - b[i]!) <= 2e-6) : equal(a, b);
/** the names of the settings that differ; `exactly`: also when only the height of what is seen does */
export function changedSettings(before: Graph, after: Graph, exactly = false): string[] {
  const a = settingsOf(before), b = settingsOf(after);
  return NAMES.filter(n => !(n === 'viewport' && !exactly ? sameView(a[n], b[n]) : n === 'worldRotation3D' && !exactly ? sameTurn(a[n], b[n]) : equal(a[n], b[n])));
}

function line(name: string, v: unknown) {
  if (view(v)) return `${name}: x ${v.xmin} to ${v.xmax}, y ${v.ymin} to ${v.ymax}${v.zmin === undefined ? '' : `, z ${v.zmin} to ${v.zmax}`}`;
  if (row(v)) return `${name}: ${v.join(', ')}`;
  return `${name}: ${typeof v === 'boolean' ? (v ? 'yes' : 'no') : JSON.stringify(v)}`;
}
/** the same graph with a view that can be read, as the file says it */
export function legible(graph: Graph): Graph {
  const { viewport, worldRotation3D: turn } = graph.graph;
  return view(viewport) || row(turn) ? { ...graph, graph: { ...graph.graph, ...(view(viewport) && { viewport: rounded(viewport) }), ...(row(turn) && { worldRotation3D: turn.map(x => Number(x.toFixed(6)) + 0) }) } } : graph;
}

/** the file's text with these settings as the graph has them now; its other lines stay as they are */
export function rewritten(text: string, graph: Graph, names: string[] = text ? NAMES : ['product', ...NAMES]): string {
  const own = settingsOf(graph), lines = text.replace(/\r/g, '').replace(/\n+$/, '').split('\n').filter((l, _, all) => l || all.length > 1);
  for (const name of names) {
    const at = lines.findIndex(l => l.split(':')[0]!.trim() === name);
    if (name in own) { if (at < 0) lines.push(line(name, own[name])); else lines[at] = line(name, own[name]); }
    else if (at >= 0) lines.splice(at, 1);
  }
  return lines.length ? lines.join('\n') + '\n' : '';
}
