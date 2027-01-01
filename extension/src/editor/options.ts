// What can stand under a line as `word: value`: which options go with which kind of thing, and what each can be.
// The editor shows it when the mouse is on a type or an option, and offers it while typing.

export interface Option {
  /** in a few words; the compiler's card for the option is used where this is missing */
  says?: string;
  /** the values to choose from, with what they do */
  values?: Record<string, string>;
  /** other values: a number, a formula ... */
  or?: string;
}
const YES = { yes: '', no: '' };
const SOLID = { or: 'a number from 0 (not seen) to 1 (solid), or a formula' };
const PIXELS = { or: 'a number of pixels, or a formula' };
const RANGE = { or: 'two ends: `0 to 2 * pi`' };

export const OPTIONS: Record<string, Option> = {
  show: { values: { yes: 'it is drawn', no: 'it is only a value' } },
  color: { or: 'a colour’s name, `"#c74440"`, or a formula such as `rgb(255, 0, 0)`' },
  click: { or: 'an action, `name -> value`; several go on lines of their own underneath' },
  clickDescription: { or: 'a text in quotes' },
  // sliders
  slider: { or: 'two ends: `0 to 10`; an end that is left open is `infinity`' },
  step: { or: 'a number, or a formula' },
  playing: { values: { yes: 'moves as soon as the graph is opened', no: 'waits for the play button' } },
  reversed: { values: { yes: 'moves from the high end to the low one', no: 'moves upwards' } },
  loopMode: { values: { '"LOOP_FORWARD_REVERSE"': 'back and forth; so it is if nothing is said', '"LOOP_FORWARD"': 'to the end, then again from the start', '"PLAY_ONCE"': 'to the end, and stops there', '"PLAY_INDEFINITELY"': 'goes on past the end, without stopping' } },
  period: { or: 'a number of milliseconds' },
  // points
  pointSize: PIXELS, pointOpacity: SOLID, movablePointSize: { says: 'How large a point is that can be dragged.', ...PIXELS },
  pointStyle: { says: 'The form of the points.', values: { '"POINT"': 'a dot', '"OPEN"': 'a ring', '"CROSS"': 'a cross', '"SQUARE"': '', '"PLUS"': '', '"TRIANGLE"': '', '"DIAMOND"': '', '"STAR"': '' } },
  points: { says: 'Are the points of a list drawn?', values: YES },
  dragMode: { values: { '"AUTO"': 'as Desmos decides', '"NONE"': 'stays where it is', '"X"': 'only sideways', '"Y"': 'only up and down', '"XY"': 'everywhere' } },
  // texts at points
  label: { or: 'a text in quotes; `${name}` in it is the value of a name' },
  showLabel: { says: 'Is the label seen?', values: YES },
  labelSize: { says: 'How large the text is.', or: 'a number, 1 is normal, or a formula' },
  labelAngle: { says: 'How far the text is turned.', or: 'an angle in radians, or a formula' },
  labelOrientation: { says: 'On which side of the point the text stands.', values: { '"default"': '', '"center"': 'on the point', '"above"': '', '"below"': '', '"left"': '', '"right"': '', '"above_left"': '', '"above_right"': '', '"below_left"': '', '"below_right"': '' } },
  suppressTextOutline: { says: 'Leaves out the white edge around the text. White text needs that.', values: YES },
  interactiveLabel: { says: 'Can the text be clicked, too?', values: YES },
  // lines and areas
  lines: { says: 'Is the line drawn: between the points of a list, around a shape?', values: YES },
  lineWidth: PIXELS, lineOpacity: SOLID,
  lineStyle: { says: 'How the line is drawn.', values: { '"SOLID"': '', '"DASHED"': '', '"DOTTED"': '' } },
  fill: { says: 'Is the inside filled?', values: YES }, fillOpacity: SOLID,
  parametricDomain: RANGE, polarDomain: RANGE,
  parametricDomain3Du: RANGE, parametricDomain3Dv: RANGE, parametricDomain3Dr: RANGE, parametricDomain3Dphi: RANGE,
  // pictures
  picture: { says: 'The picture.', or: 'an address or a file, in quotes' },
  center: { says: 'Where the middle of the picture is.', or: 'a point; a list of points draws it that often' },
  width: { says: 'How wide it is, in units of the graph.', or: 'a number, or a formula' }, height: { says: 'How high it is, in units of the graph.', or: 'a number, or a formula' },
  angle: { says: 'How far it is turned.', or: 'an angle in radians, or a formula' },
  opacity: { says: 'How solid the picture is.', ...SOLID },
  mask: { says: 'Only what lies in this shape is seen and takes clicks.', or: 'a shape, or a list of them' },
  foreground: { says: 'Lies among the drawings, not under all of them.', values: YES }, draggable: { says: 'Can it be moved with the mouse?', values: YES },
  // folders
  open: { says: 'Is the folder open in the list?', values: YES }, hidden: { says: 'Is nothing of it drawn?', values: YES },
  showInFront: { says: 'Lies over everything else.', values: YES }, hideFromStudents: { says: 'Is it kept out of the list others see?', values: YES },
};

const TEXTS = ['label', 'labelSize', 'labelAngle', 'labelOrientation', 'suppressTextOutline'];
const CLICKS = ['click', 'clickDescription'];
const LINE = ['lineWidth', 'lineOpacity', 'lineStyle'];
const POINT = ['show', 'color', 'pointSize', 'pointOpacity', 'pointStyle', ...TEXTS, ...CLICKS, 'dragMode'];
const CURVE = ['show', 'color', ...LINE, 'fill', 'fillOpacity', 'parametricDomain', 'polarDomain', 'click', 'clickDescription'];
/** kind of thing: what it is, and the options that do something for it */
export const KINDS: Record<string, { says: string; options: string[] }> = {
  num: { says: 'A number.', options: ['slider', 'step', 'playing', 'reversed', 'loopMode', 'period'] },
  point: { says: 'A point, `(x, y)`.', options: [...POINT, 'parametricDomain'] },
  list: { says: 'A list of numbers, points, colours or shapes. A list of points can be drawn.', options: [...POINT, 'points', 'lines', ...LINE, 'fill', 'fillOpacity'] },
  shape: { says: 'A shape, such as `polygon((0, 0), (1, 0), (0, 1))`.', options: ['show', 'color', 'fill', 'fillOpacity', 'lines', ...LINE, ...CLICKS] },
  color: { says: 'A colour. Other lines use it: `color: name`.', options: [] },
  fcn: { says: 'A function: `fcn f(x) = x^2`. One of `x` can be drawn as a curve.', options: CURVE },
  var: { says: 'A value whose kind may change, or that you don’t want to say.', options: [] },
  action: { says: 'Things that happen when something calls it: `click: name`, or the ticker.', options: [] },
  part: { says: 'Something written once and used often. Its lines can have options of their own.', options: [] },
  quote: { says: 'A text of its own, seen in the list of Desmos.', options: [] },
  image: { says: 'A picture.', options: ['picture', 'center', 'width', 'height', 'angle', 'opacity', 'mask', 'foreground', 'draggable', 'show', ...CLICKS] },
  folder: { says: 'Keeps things together.', options: ['open', 'hidden', 'showInFront', 'hideFromStudents'] },
  construction: { says: 'What the tools of Desmos Geometry make: points, lines, circles, angles. Everything in it is drawn; `show: no` hides something.', options: [] },
  ticker: { says: 'Runs its actions again and again.', options: ['period', 'playing', 'open'] },
};
const OLD: Record<string, string> = { number: 'num', numbers: 'list', points: 'list', colors: 'list', shapes: 'list' };
export const kindOf = (word: string) => KINDS[OLD[word] ?? word];

/** `var` says nothing of the kind, so the compiler is asked: [kind, is it a list, has it parameters] */
export function optionsOf(word: string, type: [string, boolean, ...unknown[]] | null) {
  if (word !== 'var' || !type) return kindOf(word)?.options ?? [];
  return kindOf(type[2] ? 'fcn' : type[1] ? 'list' : type[0] === 'number' ? 'num' : type[0])?.options ?? [];
}
/** "yes or no", "a number, or a formula" and so on, in one line */
export function allowed(name: string) {
  const o = OPTIONS[name];
  return !o ? '' : [Object.keys(o.values ?? {}).map(v => `\`${v}\``).join(' '), o.or ?? ''].filter(Boolean).join(' or ');
}
/** what the mouse on an option shows under its card: one line for each value */
export function values(name: string) {
  const o = OPTIONS[name];
  if (!o) return '';
  const all = Object.entries(o.values ?? {});
  const said = all.some(([, says]) => says) ? all.map(([v, says]) => `- \`${v}\`${says && `: ${says}`}`).join('\n') : all.map(([v]) => `\`${v}\``).join(' ');
  return [said && `Choose from\n\n${said}`, o.or && `${said ? 'Or' : 'It is'} ${o.or}.`].filter(Boolean).join('\n\n');
}
