//! The grey points on a chosen curve: where it meets the axes, turns around, and meets the other curves.
//! Observed: polar and parametric curves have none and count for no other one, points don't count either; ends of jumps at zero do, corners do, holes and ends elsewhere don't.
use crate::code::Code;
use crate::curves::{Drawn, Shape};
use crate::frame::What;
use crate::graph::Graph;
use crate::scene::View;
use crate::value::Ty;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use web_time::Instant;

type P = [f64; 2];
/// not more than this many are looked for
const MOST: usize = 2000;

/// one element of a curve of x, a curve of y or an equation, to be asked anywhere
#[derive(Clone)]
pub struct Formula {
    pub shape: Shape,
    code: Rc<Code>,
    list: bool,
    k: usize,
}
impl Formula {
    fn run(&self, g: &mut Graph, at: &[f64]) -> f64 {
        let before = g.begin_reading();
        let v = g.run_with(&self.code, at);
        let v = if !self.list { v.num().v() } else if self.k < v.len() { v.at(self.k).num().v() } else { f64::NAN };
        g.end_reading(before, &mut vec![]);
        v
    }
    /// of a curve of x or y: the point that belongs to that x or y
    pub fn point(&self, g: &mut Graph, at: f64) -> P {
        let v = self.run(g, &[at]);
        if self.shape == Shape::Up { [at, v] } else { [v, at] }
    }
    /// zero on the curve, with another sign on its other side
    pub fn off(&self, g: &mut Graph, p: P) -> f64 {
        match self.shape {
            Shape::Up => p[1] - self.run(g, &p[..1]),
            Shape::Across => p[0] - self.run(g, &p[1..]),
            _ => self.run(g, &p),
        }
    }
}

impl Graph {
    pub fn formula_of(&mut self, i: usize, k: usize) -> Option<Formula> {
        let c = self.items[i].curve.clone().filter(|c| !matches!(c.shape, Shape::Polar | Shape::Path) && !c.polar_area)?;
        let n = c.parts[0].0;
        let params = self.defs[n as usize].params.clone()?;
        let (code, ty) = self.instance(n, &params, &vec![Ty::Num; params.len()], &[]).ok()?;
        matches!(ty, Ty::Num | Ty::Nums).then(|| Formula { shape: c.shape, code: self.codes[code as usize].clone(), list: ty.is_list(), k })
    }
    /// whether a click can choose the item
    pub fn formula_of_item(&mut self, i: usize) -> Option<Formula> {
        self.formula_of(i, 0)
    }
    /// the elements of a curve that is shown
    fn elements(&mut self, i: usize) -> Vec<u32> {
        if self.items[i].hidden {
            return vec![];
        }
        self.show(i);
        match self.shown[i].as_ref().map(|s| &s.what) { Some(What::Curves(l)) => l.iter().map(|d| d.index).collect(), _ => vec![] }
    }
    pub fn trigonometric(&self, i: usize) -> bool {
        let t = self.items[i].json["latex"].as_str().unwrap_or("");
        ["\\sin", "\\cos", "\\tan", "\\sec", "\\csc", "\\cot", "\\pi"].iter().any(|f| t.contains(f))
    }

    /// the grey points of item i, within what is seen
    #[cfg(test)]
    pub fn interest(&mut self, i: usize) -> Vec<P> {
        let mut s = Search::new(self, i);
        s.go(self, None);
        s.out
    }

    /// of a curve of x or y, along its axis: what it does itself (None), or where it meets another
    fn on_line(&mut self, f: &Formula, other: Option<&Formula>, trig: bool, v: &View, out: &mut Vec<P>) {
        let up = f.shape == Shape::Up;
        let long = if up { v.width } else { v.height };
        let own = |s: f64| { let p = v.under(s, s); if up { p[0] } else { p[1] } };
        // a found place gets the shortest number that is as good, or a part of pi
        let neat = |s: f64, off: f64| {
            let (x, near) = (own(s), (own(s + off) - own(s)).abs());
            let part = (x / std::f64::consts::PI * 12.0).round();
            let pi = part / 12.0 * std::f64::consts::PI;
            if trig && part != 0.0 && (pi - x).abs() <= near { pi } else { shortest(x, near) }
        };
        let (dependent, zero_at) = (if up { 1 } else { 0 }, v.pixel([0.0, 0.0]));
        if let Some(o) = other {
            for (s, sure) in roots(&mut |s| { let p = f.point(self, own(s)); if p[dependent].is_finite() { o.off(self, p) } else { f64::NAN } }, long) {
                let x = neat(s, if sure { 1e-7 } else { 2e-3 });
                out.push(f.point(self, x));
            }
            return;
        }
        // where it is zero
        for (s, sure) in roots(&mut |s| f.point(self, own(s))[dependent], long) {
            let x = neat(s, if sure { 1e-7 } else { 2e-3 });
            out.push(if up { [x, 0.0] } else { [0.0, x] });
        }
        // where it meets the other axis
        let at = if up { zero_at[0] } else { zero_at[1] };
        if at.is_finite() && (0.0..=long).contains(&at) {
            out.push(f.point(self, 0.0));
        }
        for s in turns(&mut |s| f.point(self, own(s))[dependent] * if up { v.unit_y } else { v.unit }, long) {
            let x = neat(s, 1e-4);
            out.push(f.point(self, x));
        }
    }

    /// Of an equation, along its line as it is drawn: a part of its places. `what`: the axis along x, the one along y, the other curves, and last
    /// where it is level. `last`: the place where something was found before.
    #[allow(clippy::too_many_arguments)]
    fn on_plane(&mut self, f: &Formula, line: &[P], part: std::ops::Range<usize>, what: usize, others: &[Formula], last: &mut Option<usize>, v: &View, out: &mut Vec<P>) {
        let mut own = |g: &mut Graph, p: P| f.off(g, p);
        let n = line.len();
        if what < 2 + others.len() {
            let mut other = |g: &mut Graph, p: P| match what { 0 => p[1], 1 => p[0], _ => others[what - 2].off(g, p) };
            let from = part.start.saturating_sub(1);
            let at: Vec<f64> = line[from..(part.end + 1).min(n)].iter().map(|&p| other(self, p)).collect();
            for k in part {
                let at = |k: usize| at[k - from];
                let crossed = k > 0 && at(k - 1) * at(k) <= 0.0;
                let near = k > 0 && k + 1 < n && at(k).abs() <= at(k - 1).abs() && at(k).abs() <= at(k + 1).abs() && off_pixels(self, &mut other, line[k], v) < if what < 2 { 0.6 } else { 1.5 };
                if (crossed || near) && last.is_none_or(|l| k > l + 1) {
                    if let Some(p) = settle(self, &mut own, &mut other, line[k], v) {
                        out.push(p);
                        *last = Some(k);
                    }
                }
            }
            return;
        }
        // level where it doesn't change from side to side
        let round = n > 3 && line[0] == line[n - 1];
        for k in part {
            let (a, b) = if round { (line[(k + n - 2) % (n - 1)], line[(k + 1) % (n - 1)]) } else if k > 0 && k + 1 < n { (line[k - 1], line[k + 1]) } else { continue };
            // (a level line isn't quite level in its last digits)
            let [a, b] = [a, b].map(|q| (line[k][1] - q[1]) * v.unit_y).map(|d| if d.abs() < 1e-6 { 0.0 } else { d });
            if a * b >= 0.0 && (a != 0.0 || b != 0.0) {
                let side = 0.01 / v.unit;
                let mut level = |g: &mut Graph, p: P| f.off(g, [p[0] + side, p[1]]) - f.off(g, [p[0] - side, p[1]]);
                if let Some(p) = settle(self, &mut own, &mut level, line[k], v) {
                    out.push(p);
                }
            }
        }
    }
}

/// The search for the grey points of an item, in parts: a fine pattern has thousands, and no picture waits for them.
pub struct Search {
    view: View,
    own: Vec<(u32, Formula)>,
    /// for equations: the lines as they are drawn
    lines: Arc<Vec<Drawn>>,
    others: Vec<Formula>,
    trig: bool,
    /// which element, which of its lines, what is looked for there and from which place on
    at: [usize; 4],
    last: Option<usize>,
    /// what was found, by hundredths of a pixel
    seen: HashMap<[i64; 2], Vec<P>>,
    pub out: Vec<P>,
}
impl Search {
    pub fn new(g: &mut Graph, i: usize) -> Search {
        let own = g.elements(i);
        let mut others = vec![];
        for j in 0..g.items.len() {
            if j == i {
                continue;
            }
            for k in g.elements(j) {
                others.extend(g.formula_of(j, k as usize));
            }
        }
        let own = own.into_iter().filter_map(|k| Some((k, g.formula_of(i, k as usize)?))).collect();
        let lines = match g.shown[i].as_ref().map(|s| &s.what) { Some(What::Curves(l)) => l.clone(), _ => Arc::default() };
        Search { view: View::new(g, 1.0), own, lines, others, trig: g.trigonometric(i), at: [0; 4], last: None, seen: HashMap::new(), out: vec![] }
    }
    /// until then, or to the end: false if something is left
    pub fn go(&mut self, g: &mut Graph, until: Option<Instant>) -> bool {
        while self.out.len() < MOST {
            let Some((k, f)) = self.own.get(self.at[0]) else { return true };
            let mut found = vec![];
            let [_, line, what, place] = self.at;
            if f.shape != Shape::Plane {
                g.on_line(f, what.checked_sub(1).map(|o| &self.others[o]), self.trig, &self.view, &mut found);
                self.at = if what < self.others.len() { [self.at[0], 0, what + 1, 0] } else { [self.at[0] + 1, 0, 0, 0] };
            } else {
                match self.lines.iter().filter(|d| d.index == *k).flat_map(|d| &d.lines).nth(line) {
                    None => self.at = [self.at[0] + 1, 0, 0, 0],
                    Some(l) => {
                        let end = (place + 64).min(l.len());
                        g.on_plane(f, l, place..end, what, &self.others, &mut self.last, &self.view, &mut found);
                        self.at[3] = end;
                        if end == l.len() {
                            self.last = None;
                            (self.at[2], self.at[3]) = (what + 1, 0);
                            if what == 2 + self.others.len() {
                                (self.at[1], self.at[2]) = (line + 1, 0);
                            }
                        }
                    }
                }
            }
            found.into_iter().for_each(|p| self.add(p));
            if until.is_some_and(|u| Instant::now() >= u) {
                return false;
            }
        }
        true
    }
    /// if it can be seen and isn't there yet
    fn add(&mut self, p: P) {
        let v = &self.view;
        let at = v.pixel(p);
        if !(-0.01..=v.width + 0.01).contains(&at[0]) || !(-0.01..=v.height + 0.01).contains(&at[1]) || self.out.len() >= MOST {
            return;
        }
        let home = at.map(|x| (x * 100.0).floor() as i64);
        let near = |o: &P| (o[0] - at[0]).hypot(o[1] - at[1]) < 1e-3;
        if (-1..2).any(|x| (-1..2).any(|y| self.seen.get(&[home[0] + x, home[1] + y]).is_some_and(|l| l.iter().any(near)))) {
            return;
        }
        self.seen.entry(home).or_default().push(at);
        self.out.push(p);
    }
}

/// how many pixels from a point to where a function is zero, going by how it changes there
fn off_pixels(g: &mut Graph, f: &mut dyn FnMut(&mut Graph, P) -> f64, p: P, v: &View) -> f64 {
    let (dx, dy) = (1e-3 / v.unit, 1e-3 / v.unit_y);
    let slope = (f(g, [p[0] + dx, p[1]]) - f(g, [p[0] - dx, p[1]])).hypot(f(g, [p[0], p[1] + dy]) - f(g, [p[0], p[1] - dy])) / 2e-3;
    let off = f(g, p).abs() / slope;
    if off.is_nan() { f64::INFINITY } else { off }
}

/// the point near `p` where both are zero
fn settle(g: &mut Graph, a: &mut dyn FnMut(&mut Graph, P) -> f64, b: &mut dyn FnMut(&mut Graph, P) -> f64, from: P, v: &View) -> Option<P> {
    let one = [1.0 / v.unit, 1.0 / v.unit_y];
    let mut s = [0.0f64; 2];                                                     // in pixels from there
    let place = |s: P| [from[0] + s[0] * one[0], from[1] - s[1] * one[1]];
    const H: f64 = 1e-3;
    for _ in 0..60 {
        let mut row = |f: &mut dyn FnMut(&mut Graph, P) -> f64| {
            let now = f(g, place(s));
            let (x, y) = ((f(g, place([s[0] + H, s[1]])) - f(g, place([s[0] - H, s[1]]))) / (2.0 * H), (f(g, place([s[0], s[1] + H])) - f(g, place([s[0], s[1] - H]))) / (2.0 * H));
            let l = x.hypot(y);
            if l > 0.0 { [x / l, y / l, now / l] } else { [0.0, 0.0, if now == 0.0 { 0.0 } else { f64::NAN }] }
        };
        let (p, q) = (row(a), row(b));
        // the smallest step that brings both to zero, a little held back where they run along each other
        let (xx, xy, yy) = (p[0] * p[0] + q[0] * q[0] + 1e-12, p[0] * p[1] + q[0] * q[1], p[1] * p[1] + q[1] * q[1] + 1e-12);
        let (rx, ry) = (p[0] * p[2] + q[0] * q[2], p[1] * p[2] + q[1] * q[2]);
        let det = xx * yy - xy * xy;
        let step = [-(yy * rx - xy * ry) / det, -(xx * ry - xy * rx) / det];
        if !step[0].is_finite() || !step[1].is_finite() {
            return None;
        }
        s = [s[0] + step[0], s[1] + step[1]];
        if s[0].hypot(s[1]) > 4.0 {
            return None;
        }
        if step[0].hypot(step[1]) < 1e-10 {
            break;
        }
    }
    let p = place(s);
    (off_pixels(g, a, p, v) < 1e-3).then(|| [shortest(p[0], 1e-4 * one[0]), shortest(p[1], 1e-4 * one[1])])
}

/// the number with the fewest digits within `near`
pub fn shortest(x: f64, near: f64) -> f64 {
    if x.abs() <= near {
        return 0.0;
    }
    if !x.is_finite() {
        return x;
    }
    (0..17).map(|d| format!("{x:.d$e}").parse::<f64>().unwrap_or(x)).find(|r| (r - x).abs() <= near).unwrap_or(x)
}

/// halves the way between two places until they are next to each other; `left`: whether a place still belongs to the first
fn halve(mut a: f64, mut b: f64, mut left: impl FnMut(f64) -> bool) -> (f64, f64) {
    for _ in 0..80 {
        let m = (a + b) / 2.0;
        if m <= a || m >= b {
            break;
        }
        if left(m) { a = m } else { b = m }
    }
    (a, b)
}
/// the place of the smallest value between two
fn lowest(mut a: f64, mut b: f64, mut f: impl FnMut(f64) -> f64) -> f64 {
    const G: f64 = 0.618_033_988_749_895;
    let (mut m, mut n) = (b - (b - a) * G, a + (b - a) * G);
    let (mut fm, mut fn_) = (f(m), f(n));
    for _ in 0..60 {
        if fm < fn_ {
            (b, n, fn_) = (n, m, fm);
            m = b - (b - a) * G;
            fm = f(m);
        } else {
            (a, m, fm) = (m, n, fn_);
            n = a + (b - a) * G;
            fn_ = f(n);
        }
    }
    (a + b) / 2.0
}
const STEP: f64 = 0.5;

/// Where a function is zero between 0 and `long`, and whether it goes through there (else it only touches it, and the place is less sure).
fn roots(f: &mut dyn FnMut(f64) -> f64, long: f64) -> Vec<(f64, bool)> {
    let n = (long / STEP).ceil() as usize;
    let at = |k: usize| k as f64 * STEP;
    // what goes to infinity isn't there
    let f = &mut |s| { let v = f(s); if v.is_finite() { v } else { f64::NAN } };
    let v: Vec<f64> = (0..=n).map(|k| f(at(k))).collect();
    let mut out = vec![];
    let mut k = 0;
    while k <= n && out.len() < MOST {
        if v[k] == 0.0 {
            let mut end = k;
            while end < n && v[end + 1] == 0.0 {
                end += 1;
            }
            if end == k {
                out.push((at(k), true));
            } else {
                // along the axis for a while: its ends count
                if k > 0 {
                    out.push((halve(at(k - 1), at(k), |s| f(s) != 0.0).1, true));
                }
                if end < n {
                    out.push((halve(at(end), at(end + 1), |s| f(s) == 0.0).0, true));
                }
            }
            k = end + 1;
            continue;
        }
        if k > 0 && v[k - 1] != 0.0 {
            let (a, b) = (v[k - 1], v[k]);
            if a * b < 0.0 {
                let (p, q) = halve(at(k - 1), at(k), |s| f(s) * a > 0.0);
                // not over a gap, nor where it goes to infinity
                if f(p).abs().min(f(q).abs()) <= 1e-3 * (a.abs() + b.abs()) && f(p).abs().max(f(q).abs()) <= 1e-2 * (a.abs() + b.abs()) || f(q) == 0.0 {
                    out.push(((p + q) / 2.0, true));
                }
            } else if a.is_nan() != b.is_nan() {
                let (p, q) = halve(at(k - 1), at(k), |s| f(s).is_nan() == a.is_nan());
                let inside = if a.is_nan() { q } else { p };
                if f(inside).abs() <= 1e-5 * a.abs().max(b.abs()) {
                    out.push((inside, true));
                }
            } else if k >= 2 && v[k - 2] * a > 0.0 && a * b > 0.0 && a.abs() <= v[k - 2].abs() && a.abs() < b.abs() {
                let s = lowest(at(k - 2), at(k), |s| f(s).abs());
                if f(s).abs() <= 1e-6 * (v[k - 2].abs() + b.abs()) {
                    out.push((s, false));
                }
            }
        }
        k += 1;
    }
    out
}

/// where a function, in pixels, is higher or lower than on both sides
fn turns(f: &mut dyn FnMut(f64) -> f64, long: f64) -> Vec<f64> {
    let n = (long / STEP).ceil() as usize;
    let at = |k: usize| k as f64 * STEP;
    let v: Vec<f64> = (0..=n).map(|k| f(at(k))).collect();
    let mut out = vec![];
    for k in 1..n {
        if out.len() >= MOST {
            break;
        }
        for way in [1.0, -1.0] {
            let [a, m, b] = [v[k - 1], v[k], v[k + 1]].map(|x| x * way);
            if !(m < a && m <= b) || !b.is_finite() {
                continue;
            }
            let s = lowest(at(k - 1), at(k + 1), |s| f(s) * way);
            let low = f(s) * way;
            let next = [s - 1e-6, s + 1e-6].map(|s| f(s) * way);
            // lower than around, and not the end of a jump
            if low < a - 1e-9 && low < b - 1e-9 && next.iter().all(|x| (x - low).abs() < 0.01) {
                out.push(s);
            }
        }
    }
    out
}
