//! Where a formula of x and y is zero, or above zero: the screen in tiles of 64 pixels, each looked at coarsely first and then more closely as
//! long as the border runs through it. Tiles lie on the paper, not on the screen: when it moves, those that stay in sight stay as they are.
use std::collections::HashMap;
use std::sync::Arc;

type P = [f64; 2];

/// pixels
pub const SIDE: i32 = 64;
/// squares that are looked at first
pub const BLOCK: i32 = 8;
const N: usize = SIDE as usize + 1;

/// places on the paper that stand one pixel apart
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Grid {
    pub from: P,
    /// pixels to a unit
    pub unit: P,
    pub log: [bool; 2],
    /// Each row and column stands a little beside its place (`row`). Whole numbers need that from far away: with pixels of exactly 100 units
    /// gcd(x, y) would be a multiple of 100 everywhere.
    pub shaken: bool,
}
impl Grid {
    pub fn at(&self, x: i32, y: i32) -> P {
        self.between(x as f64, y as f64)
    }
    /// How many pixels a view's left upper corner lies from where these are counted from, right and down; None: they don't fit that view.
    pub fn away(&self, corner: P, unit: P, log: [bool; 2]) -> Option<P> {
        if self.log != log || !(0..2).all(|k| (self.unit[k] / unit[k] - 1.0).abs() < 1e-9) {
            return None;
        }
        let far = [0, 1].map(|k| { let (a, b) = (corner[k], self.from[k]); (if log[k] { log10(a / b) } else { a - b }) * unit[k] * [1.0, -1.0][k] });
        far.iter().all(|x| x.abs() < 1e8).then_some(far)
    }
    /// So many places in a row on one axis, as `at` gives them. (Powers are slow, and a compiler may work them out for other axes too.)
    pub fn row(&self, axis: usize, first: i32, many: i32) -> Vec<f64> {
        let (from, unit) = (self.from[axis], self.unit[axis] * [1.0, -1.0][axis]);
        let all = first..first + many;
        if self.log[axis] { return all.map(|k| from * 10f64.powf(k as f64 / unit)).collect() }
        // (30 units: as many of them are even, multiples of 3 or of 5 as elsewhere)
        let most = if self.shaken { (0.3 / self.unit[axis]).min(30.0) } else { 0.0 };
        let beside = |k: i32| ((k as u32 ^ (axis as u32) << 20).wrapping_mul(0x9e3779b9).rotate_left(13).wrapping_mul(0x85ebca6b) >> 8) as f64 / (1u32 << 23) as f64 - 1.0;
        all.map(|k| from + k as f64 / unit + if most > 0.0 { beside(k) * most } else { 0.0 }).collect()
    }
    pub fn between(&self, x: f64, y: f64) -> P {
        let along = |from: f64, by: f64, log: bool| if log { from * power10(by) } else { from + by };
        [along(self.from[0], x / self.unit[0], self.log[0]), along(self.from[1], -y / self.unit[1], self.log[1])]
    }
}

#[derive(Clone, Default, Debug)]
pub struct Tile {
    pub area: Vec<[P; 3]>,
    /// parts of the border, and where they go on in other tiles (0: nowhere)
    pub lines: Vec<(Vec<P>, [u64; 2])>,
}

/// For axes with equal steps for equal factors. Calls of their own: a compiler takes the plain ones for something that may as well be worked out
/// before it is known whether it is needed, and there are millions of places.
#[inline(never)]
pub fn log10(v: f64) -> f64 {
    v.log10()
}
#[inline(never)]
pub fn power10(v: f64) -> f64 {
    10f64.powf(v)
}

/// the values of all conditions at many places, one after the other: inside is above zero
pub type Values<'a> = dyn FnMut(&[f64], &[f64], &mut Vec<f64>) + 'a;

/// a corner of a piece of a triangle: place, values, on which sides of the triangle it lies, and its number if it is on a border
#[derive(Clone, Copy)]
struct Corner(P, [f64; 2], u8, u32);
const NONE: u32 = u32::MAX;

/// one place where a value is zero
#[derive(Clone, Copy)]
struct Crossing {
    ends: [P; 2],
    k: usize,
    within: [(f64, f64); 2],
    above: bool,
    whole: f64,
    least: f64,
    /// what it is known to be
    at: f64,
    values: [f64; 2],
    jumps: bool,
    open: bool,
}

/// `n`: how many conditions, one or two
pub fn tile(f: &mut Values, grid: &Grid, [tx, ty]: [i32; 2], n: usize, line_only: bool) -> Tile {
    let mut out = Tile::default();
    let (left, top) = (tx * SIDE, ty * SIDE);
    let xs: Vec<f64> = (0..N as i32).map(|i| grid.at(left + i, 0)[0]).collect();
    let ys: Vec<f64> = (0..N as i32).map(|i| grid.at(0, top + i)[1]).collect();
    let place = |x: usize, y: usize| [xs[x], ys[y]];
    let mut known = vec![[0.0f64; 2]; N * N];
    let mut have = vec![false; N * N];
    let (mut px, mut py, mut asked, mut answers) = (vec![], vec![], vec![], vec![]);
    let mut now: Vec<(u8, u8)> = (0..SIDE / BLOCK).flat_map(|y| (0..SIDE / BLOCK).map(move |x| ((x * BLOCK) as u8, (y * BLOCK) as u8))).collect();
    let mut full = vec![false; (N - 1) * (N - 1)];
    let mut any_full = false;
    let mut cells: Vec<(u8, u8)> = vec![];
    let mut s = BLOCK as usize;
    loop {
        px.clear();
        py.clear();
        asked.clear();
        answers.clear();
        for &(x, y) in &now {
            let (x, y) = (x as usize, y as usize);
            for (x, y) in [(x, y), (x + s, y), (x + s, y + s), (x, y + s)] {
                if !std::mem::replace(&mut have[y * N + x], true) {
                    asked.push(y * N + x);
                    px.push(xs[x]);
                    py.push(ys[y]);
                }
            }
        }
        if !asked.is_empty() {
            f(&px, &py, &mut answers);
            for (k, &i) in asked.iter().enumerate() {
                known[i][..n].copy_from_slice(&answers[k * n..(k + 1) * n]);
            }
        }
        let mut next = vec![];
        for &(bx, by) in &now {
            let (x, y) = (bx as usize, by as usize);
            let v = [known[y * N + x], known[y * N + x + s], known[(y + s) * N + x + s], known[(y + s) * N + x]];
            let all = |test: &dyn Fn(f64) -> bool| v.iter().all(|v| v[..n].iter().all(|&x| test(x)));
            if s < BLOCK as usize && all(&|x| x.is_nan()) {
                continue;
            }
            let undefined = v.iter().any(|v| v[..n].iter().any(|x| x.is_nan()));
            let one_side = |k: usize| v.iter().all(|v| v[k] > 0.0) || v.iter().all(|v| v[k] < 0.0);
            // the values change a lot within it: something may hide inside
            let flat = !undefined && (0..n).all(|k| {
                let (a, b) = v.iter().fold((f64::MAX, f64::MIN), |m, v| (m.0.min(v[k]), m.1.max(v[k])));
                a > 0.0 && a > (b - a) * 0.5 || b < 0.0 && -b > (b - a) * 0.5 || a > b
            });
            let settled = flat && (line_only || (0..n).any(|k| v.iter().all(|v| v[k] < 0.0)) || all(&|x| x > 0.0));
            if !settled && s > 1 && !(s <= 2 && !undefined && (0..n).all(one_side)) {
                let h = s / 2;
                next.extend([(x, y), (x + h, y), (x, y + h), (x + h, y + h)].map(|p| (p.0 as u8, p.1 as u8)));
                continue;
            }
            if undefined {
                continue;
            }
            if all(&|x| x >= 0.0) && !(settled && !all(&|x| x > 0.0)) {
                if !line_only {
                    any_full = true;
                    for row in y..y + s {
                        full[row * (N - 1) + x..][..s].fill(true);
                    }
                }
            } else if !settled && s == 1 {
                cells.push((bx, by));
            }
        }
        if s == 1 || next.is_empty() {
            break;
        }
        s /= 2;
        now = next;
    }
    if any_full {
        filled(&mut full, &place, &mut out.area);
    }
    if cells.is_empty() {
        return out;
    }

    // where each condition is zero on the sides of the cells: to the right, down, and across
    let mut on = vec![NONE; N * N * 3 * n];
    let mut found: Vec<Crossing> = vec![];
    let mut keys: Vec<u64> = vec![];
    const TO: [(usize, usize); 3] = [(1, 0), (0, 1), (1, 1)];
    for &(x, y) in &cells {
        let (x, y) = (x as usize, y as usize);
        for (x, y, way) in [(x, y, 0), (x, y, 1), (x, y, 2), (x, y + 1, 0), (x + 1, y, 1)] {
            let (to_x, to_y) = (x + TO[way].0, y + TO[way].1);
            let (a, b) = (known[y * N + x], known[to_y * N + to_x]);
            for k in 0..n {
                let i = ((y * N + x) * 3 + way) * n + k;
                if (a[k] >= 0.0) != (b[k] >= 0.0) && on[i] == NONE {
                    on[i] = found.len() as u32;
                    found.push(Crossing { ends: [place(x, y), place(to_x, to_y)], k, within: [(0.0, a[k]), (1.0, b[k])], above: a[k] >= 0.0, whole: (a[k] - b[k]).abs(), least: a[k].abs().min(b[k].abs()), at: 0.0, values: [0.0; 2], jumps: false, open: true });
                    keys.push(key(left + x as i32, top + y as i32, way as u64 * 2 + k as u64));
                }
            }
        }
    }
    settle(f, n, &mut found);
    // where the value is nothing exactly at a corner, several sides meet in one place
    let mut nodes: Vec<P> = vec![];
    let mut own = vec![0u32; found.len()];
    let mut corners: HashMap<(i32, i32), u32> = HashMap::new();
    let mut names = vec![0u64; 0];
    for (i, c) in found.iter().enumerate() {
        let from = keys[i];
        let at = if c.at < 1e-9 { 0.0 } else if c.at > 1.0 - 1e-9 { 1.0 } else { c.at };
        if at == 0.0 || at == 1.0 {
            let (x, y, way) = ((from >> 34) as i32 - (1 << 28), (from >> 4 & ((1 << 30) - 1)) as i32 - (1 << 28), (from & 7) as usize / 2);
            let (x, y) = if at == 0.0 { (x, y) } else { (x + TO[way].0 as i32, y + TO[way].1 as i32) };
            own[i] = *corners.entry((x, y)).or_insert_with(|| {
                nodes.push(c.ends[at as usize]);
                names.push(key(x, y, 7));
                nodes.len() as u32 - 1
            });
        } else {
            nodes.push([0, 1].map(|i| c.ends[0][i] + (c.ends[1][i] - c.ends[0][i]) * c.at));
            names.push(from);
            own[i] = nodes.len() as u32 - 1;
        }
    }

    // pieces of the border, by their ends
    let mut pieces: Vec<[u32; 2]> = vec![];
    for &(x, y) in &cells {
        let (x, y) = (x as usize, y as usize);
        let c = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)];
        // the crossing of condition k on a side of a triangle: side 0 from its first to its second corner and so on
        for t in [[0usize, 1, 2], [0, 2, 3]] {
            let sides = if t[1] == 1 { [(x, y, 0), (x + 1, y, 1), (x, y, 2)] } else { [(x, y, 2), (x, y + 1, 0), (x, y, 1)] };
            let mut shape: Vec<Corner> = t.iter().enumerate().map(|(i, &q)| Corner(place(c[q].0, c[q].1), known[c[q].1 * N + c[q].0], [0b101, 0b011, 0b110][i], NONE)).collect();
            let mut borders: Vec<[Corner; 2]> = vec![];
            for k in 0..n {
                let mut cut = |a: &Corner, b: &Corner| -> (Corner, bool) {
                    let shared = a.2 & b.2;
                    if shared != 0 {
                        let side = shared.trailing_zeros() as usize;
                        let (x, y, way) = sides[side];
                        let i = on[((y * N + x) * 3 + way) * n + k];
                        if i != NONE {
                            let c = &found[i as usize];
                            return (Corner(nodes[own[i as usize] as usize], c.values, 1 << side, own[i as usize]), c.jumps);
                        }
                    }
                    let (a, b) = if a.0 <= b.0 { (a, b) } else { (b, a) };
                    let m = a.1[k] / (a.1[k] - b.1[k]);
                    let p = [a.0[0] + (b.0[0] - a.0[0]) * m, a.0[1] + (b.0[1] - a.0[1]) * m];
                    // both borders of a corner end here
                    let known = (nodes.len().saturating_sub(4)..nodes.len()).rev().find(|&i| nodes[i] == p && names[i] == 0);
                    let i = known.unwrap_or_else(|| { nodes.push(p); names.push(0); nodes.len() - 1 });
                    (Corner(p, [0, 1].map(|i| a.1[i] + (b.1[i] - a.1[i]) * m), shared, i as u32), false)
                };
                let mut next = vec![];
                let mut ends = vec![];
                let mut jumps = false;
                for j in 0..shape.len() {
                    let (a, b) = (&shape[j], &shape[(j + 1) % shape.len()]);
                    if a.1[k] >= 0.0 {
                        next.push(*a);
                    }
                    if (a.1[k] >= 0.0) != (b.1[k] >= 0.0) {
                        let (c, jump) = cut(a, b);
                        jumps |= jump;
                        ends.push(c);
                        next.push(c);
                    }
                }
                // earlier borders end where this condition does
                borders = borders.into_iter().filter_map(|[a, b]| match (a.1[k] >= 0.0, b.1[k] >= 0.0) {
                    (true, true) => Some([a, b]),
                    (false, false) => None,
                    (true, false) => { let c = cut(&a, &b).0; Some([a, c]) }
                    (false, true) => { let c = cut(&a, &b).0; Some([c, b]) }
                }).collect();
                // zero, not a jump from one side to the other
                if let ([a, b], false) = (&ends[..], jumps) {
                    borders.push([*a, *b]);
                }
                shape = next;
                if shape.is_empty() {
                    break;
                }
            }
            if !line_only {
                for j in 1..shape.len().saturating_sub(1) {
                    let t = [shape[0].0, shape[j].0, shape[j + 1].0];
                    // a border through a corner
                    if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
                        out.area.push(t);
                    }
                }
            }
            pieces.extend(borders.into_iter().filter(|b| b[0].3 != b[1].3 && b[0].0 != b[1].0 && b[0].3 != NONE && b[1].3 != NONE).map(|[a, b]| [a.3, b.3]));
        }
    }
    chained(&pieces, &nodes, &names, &mut out.lines);
    out
}

/// one side of a cell, or a corner
fn key(x: i32, y: i32, what: u64) -> u64 {
    ((x + (1 << 28)) as u64) << 34 | ((y + (1 << 28)) as u64) << 4 | what | 8
}

/// Finds each place where a value is zero between two at which it has different signs, all values there, and whether it jumps past zero.
/// A straight line between both is only the first guess: with it alone the border of \sin(20x)\sin(20y)>0 went to and fro by half a pixel.
fn settle(f: &mut Values, n: usize, all: &mut [Crossing]) {
    let guess = |[(s, a), (t, b)]: [(f64, f64); 2]| { let m = s + (t - s) * (a / (a - b)); if m.is_finite() { m } else { (s + t) / 2.0 } };
    let (mut px, mut py, mut answers) = (vec![], vec![], vec![]);
    for step in 0..7 {
        px.clear();
        py.clear();
        answers.clear();
        for c in all.iter_mut().filter(|c| c.open) {
            // two guesses are enough for a line that is anything like straight; then halves tell whether it is one
            c.at = if step < 2 { guess(c.within) } else { (c.within[0].0 + c.within[1].0) / 2.0 };
            px.push(c.ends[0][0] + (c.ends[1][0] - c.ends[0][0]) * c.at);
            py.push(c.ends[0][1] + (c.ends[1][1] - c.ends[0][1]) * c.at);
        }
        if px.is_empty() {
            return;
        }
        f(&px, &py, &mut answers);
        for (c, v) in all.iter_mut().filter(|c| c.open).zip(answers.chunks_exact(n)) {
            c.values[..n].copy_from_slice(v);
            let x = v[c.k];
            if x.is_nan() {
                (c.jumps, c.open) = (true, false);
                continue;
            }
            c.within[((x >= 0.0) != c.above) as usize] = (c.at, x);
            // beside a pole one side is so high that everything looks like nothing: it has to be little for both
            if step == 1 && x.abs() <= c.whole * 0.02 && x.abs() <= c.least * 0.25 && c.whole.is_finite() {
                c.open = false;
            } else if step == 6 {
                // the nearer both sides, the steeper a jump; but at a corner they come so near that all between them is rounding
                let off = (c.within[0].1 - c.within[1].1).abs();
                c.jumps = !(off <= c.whole * (8.0 * (c.within[1].0 - c.within[0].0)).max(1e-3)) || !c.whole.is_finite();
            }
            c.at = guess(c.within);
        }
    }
}

/// cells that are all inside as few rectangles, each two triangles
fn filled(full: &mut [bool], place: &dyn Fn(usize, usize) -> P, out: &mut Vec<[P; 3]>) {
    const M: usize = N - 1;
    for y in 0..M {
        let mut x = 0;
        while x < M {
            if !full[y * M + x] {
                x += 1;
                continue;
            }
            let mut to = x + 1;
            while to < M && full[y * M + to] { to += 1 }
            let mut down = y + 1;
            while down < M && full[down * M + x..down * M + to].iter().all(|f| *f) {
                full[down * M + x..down * M + to].fill(false);
                down += 1;
            }
            let (a, b, c, d) = (place(x, y), place(to, y), place(to, down), place(x, down));
            out.extend([[a, b, c], [a, c, d]]);
            x = to;
        }
    }
}

/// one line from many small pieces that share their ends
fn chained(pieces: &[[u32; 2]], nodes: &[P], names: &[u64], out: &mut Vec<(Vec<P>, [u64; 2])>) {
    // for each place the pieces that end there, one behind the other
    let mut first = vec![NONE; nodes.len()];
    let mut next = vec![NONE; pieces.len() * 2];
    for (i, p) in pieces.iter().enumerate().rev() {
        for e in 0..2 {
            next[2 * i + e] = std::mem::replace(&mut first[p[e] as usize], (2 * i + e) as u32);
        }
    }
    let mut done = vec![false; pieces.len()];
    for i in 0..pieces.len() {
        if std::mem::replace(&mut done[i], true) {
            continue;
        }
        let mut both = [vec![], vec![]];
        for (e, line) in both.iter_mut().enumerate() {
            let mut end = pieces[i][1 - e];
            line.push(end);
            loop {
                let mut j = first[end as usize];
                while j != NONE && done[j as usize / 2] {
                    j = next[j as usize];
                }
                if j == NONE {
                    break;
                }
                done[j as usize / 2] = true;
                end = pieces[j as usize / 2][1 - j as usize % 2];
                line.push(end);
            }
        }
        let ends = [both[1][both[1].len() - 1], both[0][both[0].len() - 1]];
        let line = both[1].iter().rev().chain(&both[0]).map(|&k| nodes[k as usize]).collect();
        // a round line goes on nowhere
        out.push((line, if ends[0] == ends[1] { [0; 2] } else { ends.map(|k| names[k as usize]) }));
    }
}

/// the lines of all tiles, put together where they go on in the next
pub fn joined<'a>(tiles: impl Iterator<Item = &'a Arc<Tile>>) -> Vec<Vec<P>> {
    let all: Vec<&(Vec<P>, [u64; 2])> = tiles.flat_map(|t| &t.lines).collect();
    let mut ends: HashMap<u64, Vec<u32>> = HashMap::new();
    for (i, l) in all.iter().enumerate() {
        for e in 0..2 {
            if l.1[e] != 0 {
                ends.entry(l.1[e]).or_default().push((2 * i + e) as u32);
            }
        }
    }
    let mut done = vec![false; all.len()];
    let mut out = vec![];
    for i in 0..all.len() {
        if std::mem::replace(&mut done[i], true) {
            continue;
        }
        let mut parts = [vec![], vec![]];
        for (e, parts) in parts.iter_mut().enumerate() {
            let mut end = all[i].1[1 - e];
            while let Some(&j) = ends.get(&end).and_then(|l| l.iter().find(|&&j| !done[j as usize / 2])) {
                done[j as usize / 2] = true;
                parts.push(j);
                end = all[j as usize / 2].1[1 - j as usize % 2];
            }
        }
        let mut line: Vec<P> = Vec::with_capacity(all[i].0.len() + parts.iter().flatten().map(|&j| all[j as usize / 2].0.len()).sum::<usize>());
        // before it: from its last end on, each the other way round
        for &j in parts[1].iter().rev() {
            let l = &all[j as usize / 2].0;
            if j % 2 == 1 { line.extend(&l[..l.len() - 1]) } else { line.extend(l[1..].iter().rev()) }
        }
        line.extend(&all[i].0);
        for &j in &parts[0] {
            let l = &all[j as usize / 2].0;
            if j % 2 == 0 { line.extend(&l[1..]) } else { line.extend(l[..l.len() - 1].iter().rev()) }
        }
        out.push(line);
    }
    out
}
