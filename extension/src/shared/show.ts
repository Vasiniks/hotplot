// Values as the editor shows them beside a line.
export const digits = (x: unknown) => typeof x !== 'number' ? String(x) : Number.isNaN(x) ? 'undefined' : Math.abs(x) === Infinity ? (x < 0 ? '-∞' : '∞') : String(+x.toPrecision(6));

export const listed = (v: unknown[]) => `[${v.slice(0, 6).map(digits).join(', ')}${v.length > 6 ? `, … ${v.length} in all` : ''}]`;
