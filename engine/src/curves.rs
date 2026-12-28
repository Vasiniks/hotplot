//! Lines and areas given by formulas: y=f(x), x=f(y), r=f(\theta), (f(t),g(t)), equations and inequalities in x and y.
//! What Desmos does about where it looks isn't known; here a line is followed until it is right to a fraction of a pixel.
use crate::complex::plainly;
use crate::graph::{names_in, Graph, Kind};
use crate::parse::{Ast, Cmp, Name};
use crate::value::{Ty, Val};
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape {
    /// y=f(x)
    Up,
    /// x=f(y)
    Across,
    /// r=f(\theta)
    Polar,
    /// (f(t),g(t))
    Path,
    /// anything else in x and y: left side minus right side, in every condition
    Plane,
}

#[derive(Clone)]
pub struct Curve {
    pub shape: Shape,
    /// functions of the free variables, one for each condition, and how each is compared
    pub parts: Vec<(Name, Cmp)>,
    /// r<f(\theta): Desmos fills it more faintly
    pub polar_area: bool,
}

/// one element of a curve, in the units of the graph
#[derive(Clone, Default)]
pub struct Drawn {
    pub index: u32,
    pub lines: Vec<Vec<[f64; 2]>>,
    /// triangles
    pub area: Vec<[[f64; 2]; 3]>,
    /// the border of an area it doesn't belong to
    pub open: bool,
}

type P = [f64; 2];

impl Graph {
    /// Which items are curves. After all definitions are known: `a=x+1` makes `y=a` a curve too.
    pub fn find_curves(&mut self) {
        let [x, y, r, turn, t] = ["x", "y", "r", "\\theta", "t"].map(|n| self.names.id(n));
        self.grow();
        self.connect();
        for i in 0..self.items.len() {
            if !matches!(self.items[i].kind, Kind::Formula | Kind::NotYet(_)) {
                continue;
            }
            let Some(d) = self.items[i].def else { continue };
            let (Some(ast), params) = (self.defs[d as usize].ast.clone(), self.defs[d as usize].params.clone()) else { continue };
            let free = |g: &Graph, n: Name| g.defs[n as usize].ast.is_none() && g.defs[n as usize].error.is_none() && !g.defs[n as usize].fixed;
            let on = |g: &mut Graph, a: &Ast, v: Name| {
                let mut all = HashSet::new();
                names_in(a, &mut vec![], &mut all);
                free(g, v) && (all.contains(&v) || all.iter().any(|&n| g.hangs_on(n, v)))
            };
            let minus = |a: &Ast, b: &Ast| Ast::Op(crate::parse::Op::Sub, Box::new(a.clone()), Box::new(b.clone()));
            // a=z^2 and y=z^2 are drawn over z, whatever that one free name is; lists only over x
            let lone = |g: &mut Graph, a: &Ast| match g.free_names(a, &[])[..] {
                [v] if v != x && v != turn && g.kind_with(&format!("curve of item {i}"), a, &[], &[v]).is_ok_and(|k| k == Ty::Num) => Some(v),
                _ => None,
            };
            let named = |a: &Ast, n: Name| matches!(a, Ast::Name(m) if *m == n);
            // (shape, functions with their variables)
            let (shape, bodies): (Shape, Vec<(Ast, Vec<Name>, Cmp)>) = match (&*ast, params) {
                // f(x)=...: the letter doesn't matter, but g(y) lies on its side
                (a, Some(p)) if p.len() == 1 => {
                    let known = self.instance(d, &p, &[Ty::Num], &[]);
                    if !matches!(known, Ok((_, t)) if matches!(t.element(), Ty::Num | Ty::Thing(crate::value::Thing::Complex))) {
                        continue;
                    }
                    (if p[0] == y { Shape::Across } else { Shape::Up }, vec![(a.clone(), p, Cmp::Eq)])
                }
                (_, Some(_)) => continue,
                (Ast::Compare(sides, how), None) => {
                    let turned = |c: Cmp| match c { Cmp::Lt => Cmp::Gt, Cmp::Gt => Cmp::Lt, Cmp::Le => Cmp::Ge, Cmp::Ge => Cmp::Le, c => c };
                    let mut found = None;
                    if let ([a, b], [c]) = (&sides[..], &how[..]) {
                        for (a, b, c) in [(a, b, *c), (b, a, turned(*c))] {
                            for (v, other, shape) in [(y, x, Shape::Up), (x, y, Shape::Across), (r, turn, Shape::Polar)] {
                                // r is a direction here even if it also names a value
                                if found.is_none() && named(a, v) && (v == r || free(self, v)) && !on(self, b, v) {
                                    if shape == Shape::Polar && c != Cmp::Eq {
                                        // everything nearer or further than the line
                                        found = Some((Shape::Plane, vec![(minus(a, b), vec![r, turn], c)]));
                                        continue;
                                    }
                                    let over = if shape == Shape::Up && c == Cmp::Eq { lone(self, b).unwrap_or(other) } else { other };
                                    found = Some((shape, vec![(b.clone(), vec![over], c)]));
                                }
                            }
                        }
                    }
                    // of a chain only y or x between two bounds: 1<x+y<3 is refused
                    let solved = |g: &mut Graph| sides.len() == 3 && [x, y].into_iter().any(|n| named(&sides[1], n) && !on(g, &sides[0], n) && !on(g, &sides[2], n));
                    if sides.len() > 2 && !solved(self) {
                        continue;
                    }
                    match found {
                        Some(f) => f,
                        None if on(self, &ast, x) || on(self, &ast, y) => {
                            (Shape::Plane, sides.windows(2).zip(how).map(|(s, c)| (minus(&s[0], &s[1]), vec![x, y], *c)).collect())
                        }
                        None => continue,
                    }
                }
                // r=8 names a value and is a circle too
                (a, None) if self.items[i].def.is_some_and(|d| !self.names.list[d as usize].ends_with(' ') || self.names.list[d as usize].contains(" again, ")) && lone(self, a).is_some() => {
                    let v = lone(self, a).unwrap();
                    (Shape::Up, vec![(a.clone(), vec![v], Cmp::Eq)])
                }
                (a, None) if self.items[i].json["latex"].as_str().and_then(|l| self.names.head(l)).is_some_and(|h| h.0 == "r") && !on(self, a, x) => (Shape::Polar, vec![(a.clone(), vec![turn], Cmp::Eq)]),
                (a, None) => {
                    let group = matches!(a, Ast::Group(_)) || !on(self, a, x);
                    if group && on(self, a, t) {
                        (Shape::Path, vec![(a.clone(), vec![t], Cmp::Eq)])
                    } else if !group && self.free_names(a, &[]).len() > 1 {
                        continue; // a=x+y
                    } else if !group {
                        (Shape::Up, vec![(a.clone(), vec![x], Cmp::Eq)])
                    } else if self.items[i].def.is_some_and(|d| !self.names.list[d as usize].ends_with(' ')) && on(self, a, turn) {
                        (Shape::Up, vec![(a.clone(), vec![turn], Cmp::Eq)])
                    } else {
                        continue;
                    }
                }
            };
            let polar_area = bodies[0].1 == [r, turn];
            let mut parts = vec![];
            for (k, (body, vars, how)) in bodies.into_iter().enumerate() {
                // x is replaced also inside the definitions the formula reads, like `with` does it
                let own: Vec<Name> = (0..vars.len()).map(|v| self.names.id(&format!("free variable {v} "))).collect();
                let binds = if vars == [r, turn] {
                    let (a, b) = (Ast::Name(own[0]), Ast::Name(own[1]));
                    vec![(r, Ast::Extra(crate::extra::find("hypot").unwrap(), vec![a.clone(), b.clone()])), (turn, Ast::Fn(crate::parse::Fun::Arctan, vec![b, a], 0))]
                } else {
                    vars.iter().zip(&own).map(|(&v, &o)| (v, Ast::Name(o))).collect()
                };
                let n = self.names.id(&format!("item {} curve {k} ", self.items[i].id));
                self.grow();
                self.put(n, Some(own), Ok(Ast::With(Box::new(body), binds)), i);
                parts.push((n, how));
            }
            self.items[i].kind = Kind::Formula;
            self.items[i].curve = Some(Curve { shape, parts, polar_area });
            // the formula alone has no value
            if self.names.list[d as usize].ends_with(' ') {
                self.items[i].def = None;
                self.defs[d as usize].ast = None;
                self.defs[d as usize].item = usize::MAX;
            }
        }
        self.connect();
        self.below.clear();
    }

    /// from which angle to which a polar line goes if nothing is typed: as far as a condition on the angle lets it, or until it is closed
    pub fn round(&mut self, i: usize, used: &mut Vec<u32>) -> Option<[f64; 2]> {
        let (n, _) = *self.items[i].curve.as_ref()?.parts.first()?;
        let params = self.defs[n as usize].params.clone()?;
        let (code, ty) = self.instance(n, &params, &[Ty::Num], &[]).ok()?;
        let code = self.codes[code as usize].clone();
        let conditions = self.defs[n as usize].ast.as_deref().is_some_and(|a| held(a, params[0]));
        let before = self.begin_reading();
        let half = if self.degrees { 180.0 } else { PI };
        let mut at = |x: f64| -> Vec<f64> {
            let v = self.run_with(&code, &[x]);
            if ty.is_list() { (0..v.len()).map(|k| v.at(k).num().v()).collect() } else { vec![v.num().v()] }
        };
        let most = 12.0 * half;
        let mut ends = [0.0, most];
        if conditions {
            let mut there = |x: f64| at(x).iter().any(|r| !r.is_nan());
            const STEPS: usize = 2000;
            let step = |k: usize| most * k as f64 / STEPS as f64;
            let seen: Vec<bool> = (0..=STEPS).map(|k| there(step(k))).collect();
            if let (Some(a), Some(b)) = (seen.iter().position(|s| *s), seen.iter().rposition(|s| *s)) {
                let mut edge = |mut yes: f64, mut no: f64| { for _ in 0..60 { let m = (yes + no) / 2.0; if there(m) { yes = m } else { no = m } } yes };
                ends = [if a == 0 { 0.0 } else { edge(step(a), step(a - 1)) }, if b == STEPS { most } else { edge(step(b), step(b + 1)) }];
            }
        }
        if ends == [0.0, most] {
            let many = at(1.0).len();
            ends[1] = (0..many).map(|k| half_turns(half, |x| at(x).get(k).copied().unwrap_or(f64::NAN))).max().unwrap_or(12) as f64 * half;
        }
        self.end_reading(before, used);
        Some(ends)
    }

    /// the curves of an item as they are now; None if there is nothing to draw
    pub fn curves(&mut self, i: usize, used: &mut Vec<u32>) -> Option<Vec<Drawn>> {
        let c = self.items[i].curve.clone()?;
        let mut fs = vec![];
        for (n, _) in &c.parts {
            let params = self.defs[*n as usize].params.clone().unwrap();
            let (code, ty) = self.instance(*n, &params, &vec![Ty::Num; params.len()], &[]).ok()?;
            let complex = ty.element() == Ty::Thing(crate::value::Thing::Complex);
            let fits = complex || if c.shape == Shape::Path { matches!(ty, Ty::Point | Ty::Points) } else { matches!(ty, Ty::Num | Ty::Nums) };
            if !fits {
                return None;
            }
            fs.push((self.codes[code as usize].clone(), ty.is_list()));
        }
        let bounds = |g: &mut Graph, from: f64, to: f64| (g.part_value(i, "from").map_or(from, |v| v.num().v()), g.part_value(i, "to").map_or(to, |v| v.num().v()));
        let [left, right, bottom, top] = self.viewport;
        // on an axis with equal steps for equal factors the unit is a power of ten
        let log = self.log_axes();
        let on = |v: f64, k: usize| if log[k] { v.log10() } else { v };
        let unit = [self.size.0 / (on(right, 0) - on(left, 0)), self.size.1 / (on(top, 1) - on(bottom, 1))];
        // the axis that x of f(x) lies on, and x from its place there
        let own = (c.shape == Shape::Up && log[0]) || (c.shape == Shape::Across && log[1]);
        let from_axis = move |x: f64| if own { 10f64.powf(x) } else { x };
        let before = self.begin_reading();
        // a thick line goes on until its round end is out of sight
        let wide = self.part_value(i, "lineWidth").map_or(2.5, |v| match v { Val::Num(n) => n.v(), v => (0..v.len()).map(|k| v.at(k).num().v()).fold(0.0, f64::max) });
        let more = if wide > 3.0 && wide.is_finite() { wide.min(1000.0) } else { 0.0 };
        // dashes go on where the line is out of sight
        let dashed = c.shape != Shape::Path && matches!(self.items[i].json["lineStyle"].as_str(), Some("DASHED" | "DOTTED"));
        // how many there are: the shortest of the lists
        let mut count = None;
        for (code, list) in &fs {
            if *list {
                let v = self.run_with(code, &[0.0; 2][..if c.shape == Shape::Plane { 2 } else { 1 }]);
                count = Some(count.unwrap_or(usize::MAX).min(v.len()));
            }
        }
        let mut out = vec![];
        let mut known: HashMap<u64, Val> = HashMap::new();
        for k in 0..count.unwrap_or(1) {
            let mut d = Drawn { index: k as u32, ..Default::default() };
            let how = c.parts[0].1;
            d.open = matches!(how, Cmp::Lt | Cmp::Gt);
            if c.shape == Shape::Plane {
                let mut f = |g: &mut Graph, p: P| -> Vec<f64> {
                    fs.iter().zip(&c.parts).map(|((code, list), (_, how))| {
                        let v = g.run_with(code, &p);
                        let v = plainly(if *list { v.at(k) } else { v }, false).num().v();
                        // inside is above zero
                        if matches!(how, Cmp::Lt | Cmp::Le) { -v } else { v }
                    }).collect()
                };
                plane(self, &mut f, how == Cmp::Eq, unit, &mut d);
                out.push(d);
                continue;
            }
            let (code, list) = (&fs[0].0, fs[0].1);
            let mut value = |g: &mut Graph, x: f64| -> Val {
                if !list {
                    return g.run_with(code, &[x]);
                }
                // the same places are asked for each element
                if let Some(v) = known.get(&x.to_bits()) {
                    return v.at(k);
                }
                let v = g.run_with(code, &[x]);
                let one = v.at(k);
                if known.len() < 20_000 {
                    known.insert(x.to_bits(), v);
                }
                one
            };
            let turn = if self.degrees { PI / 180.0 } else { 1.0 };
            let place = |v: Val, x: f64| -> P {
                let v = plainly(v, c.shape == Shape::Path);
                match c.shape {
                    Shape::Up => [x, v.num().v()],
                    Shape::Across => [v.num().v(), x],
                    Shape::Polar => { let (r, x) = (v.num().v(), x * turn); [r * x.cos(), r * x.sin()] }
                    _ => { let p = v.point(); [p[0].v(), p[1].v()] }
                }
            };
            let (from, to, steps) = match c.shape {
                Shape::Up | Shape::Across => {
                    let (k, long, low, high) = if c.shape == Shape::Up { (0, self.size.0, left, right) } else { (1, self.size.1, bottom, top) };
                    let more = more / unit[k];
                    let (low, high) = if own { (low * 10f64.powf(-more), high * 10f64.powf(more)) } else { (low - more, high + more) };
                    let (a, b) = bounds(self, low, high);
                    (on(a.max(low), k), on(b.min(high), k), long / 3.0)
                }
                Shape::Polar => {
                    let half = PI / turn;
                    let (a, mut b) = bounds(self, 0.0, 12.0 * half);
                    if a == 0.0 && b == 12.0 * half {
                        // once around is enough if it comes back to where it was
                        b = half_turns(half, |x| value(self, x).num().v()) as f64 * half;
                    }
                    (a, b, (b - a) * turn * 32.0)
                }
                _ => { let (a, b) = bounds(self, 0.0, 1.0); (a, b, 512.0) }
            };
            if !(to >= from) || !from.is_finite() || !to.is_finite() {
                continue;
            }
            let mut f = |g: &mut Graph, x: f64| -> Option<P> {
                let x = from_axis(x);
                let p = place(value(g, x), x);
                (p[0].is_finite() && p[1].is_finite() && !(log[0] && p[0] <= 0.0) && !(log[1] && p[1] <= 0.0)).then_some(p)
            };
            let screen = Screen { sides: self.viewport, unit, log };
            let mut steps = steps.clamp(16.0, 20_000.0) as usize;
            if matches!(c.shape, Shape::Up | Shape::Across) && hasty(self, &mut f, from, to, steps, &screen) {
                steps *= 13;
            }
            d.lines = follow(self, &mut f, from, to, steps, &screen, how != Cmp::Eq || dashed);
            if how != Cmp::Eq {
                // everything on one side, to the edge of the screen
                let up = matches!(how, Cmp::Gt | Cmp::Ge);
                let axis = if c.shape == Shape::Up { 1 } else { 0 };
                let (low, high) = if axis == 1 { (bottom, top) } else { (left, right) };
                let more = (high - low) * 0.01;
                let (low, high) = if log[axis] { (low * 0.9, high * 1.1) } else { (low - more, high + more) };
                let end = if up { high } else { low };
                for l in &d.lines {
                    for s in l.windows(2) {
                        let (mut a, mut b) = (s[0], s[1]);
                        (a[axis], b[axis]) = (a[axis].clamp(low, high), b[axis].clamp(low, high));
                        let (mut p, mut q) = (a, b);
                        (p[axis], q[axis]) = (end, end);
                        d.area.push([a, b, q]);
                        d.area.push([a, q, p]);
                    }
                }
            }
            out.push(d);
        }
        self.end_reading(before, used);
        Some(out)
    }
}

/// After so many half turns the line of r(angle) is where it began; twelve if it takes longer
fn half_turns(half: f64, mut r: impl FnMut(f64) -> f64) -> u32 {
    let mut near = |x: f64, n: u32| {
        let (p, q) = (r(x), r(x + n as f64 * half) * if n % 2 == 1 { -1.0 } else { 1.0 });
        p.is_nan() && q.is_nan() || (p - q).abs() <= 1e-9 * p.abs().max(1.0)
    };
    (1..12).find(|&n| [0.1234, 1.0, 2.3456, 3.9, 5.4321].iter().all(|&x| near(x * half / PI, n))).unwrap_or(12)
}

impl Graph {
    /// a function over a part of the screen as one line, with [NAN, NAN] where it is broken
    pub fn sampled(&mut self, f: &dyn Fn(f64) -> f64, ends: &[f64]) -> Vec<P> {
        let ([left, right, bottom, top], log) = (self.viewport, self.log_axes());
        let on = |v: f64, k: usize| if log[k] { v.log10() } else { v };
        let screen = Screen { sides: self.viewport, unit: [self.size.0 / (on(right, 0) - on(left, 0)), self.size.1 / (on(top, 1) - on(bottom, 1))], log };
        let mut out: Vec<P> = vec![];
        for e in ends.windows(2).filter(|e| e[1] > e[0]) {
            let steps = ((e[1] - e[0]) * screen.unit[0] / 3.0).clamp(4.0, 20_000.0) as usize;
            for piece in follow(self, &mut |_, x| Some([x, f(x)]).filter(|p| p[1].is_finite()), e[0], e[1], steps, &screen, true) {
                match out.last() {
                    Some(l) if *l == piece[0] => out.extend(&piece[1..]),
                    Some(_) => { out.push([f64::NAN; 2]); out.extend(piece) }
                    None => out.extend(piece),
                }
            }
        }
        out
    }
}
/// is there a condition that compares the angle itself?
fn held(a: &Ast, angle: Name) -> bool {
    match a {
        Ast::Op(_, a, b) => held(a, angle) || held(b, angle),
        Ast::Neg(a) => held(a, angle),
        // the parameter by its own name
        Ast::With(a, all) => held(a, all.iter().find(|w| matches!(w.1, Ast::Name(n) if n == angle)).map_or(angle, |w| w.0)),
        Ast::When(all, None) if all.len() == 1 => {
            fn on(c: &Ast, angle: Name) -> bool {
                match c {
                    Ast::Compare(all, _) => all.iter().any(|a| matches!(a, Ast::Name(n) if *n == angle)),
                    Ast::Logic(_, a, b) => on(a, angle) || on(b, angle),
                    _ => false,
                }
            }
            on(&all[0].0, angle) || all[0].1.as_ref().is_some_and(|a| held(a, angle))
        }
        _ => false,
    }
}

struct Screen {
    sides: [f64; 4],
    unit: P,
    log: [bool; 2],
}
impl Screen {
    /// from one place to another, in pixels
    fn way(&self, a: P, b: P) -> P {
        [0, 1].map(|k| if self.log[k] { (b[k] / a[k]).log10() } else { b[k] - a[k] } * self.unit[k])
    }
    /// both on the same far side: whatever lies between can't be seen
    fn away(&self, a: P, b: P) -> bool {
        let [l, r, d, u] = self.sides;
        let sides = |low: f64, high: f64, log: bool| if log { (low * 0.8, high * 1.25) } else { let more = (high - low) * 0.1; (low - more, high + more) };
        let ((l, r), (d, u)) = (sides(l, r, self.log[0]), sides(d, u, self.log[1]));
        a[0] < l && b[0] < l || a[0] > r && b[0] > r || a[1] < d && b[1] < d || a[1] > u && b[1] > u
    }
}

/// Whether the line goes up and down within the steps, so that places as far apart as these see nothing of it (y=\sin(500x)).
fn hasty(g: &mut Graph, f: &mut dyn FnMut(&mut Graph, f64) -> Option<P>, from: f64, to: f64, steps: usize, s: &Screen) -> bool {
    let one = (to - from) / steps as f64;
    (0..12).any(|k| {
        let x = from + one * (steps * (2 * k + 1) / 24) as f64;
        let mut at = |part: f64| f(g, x + one * part);
        let [Some(a), Some(m), Some(n), Some(b)] = [0.0, 0.381, 0.823, 1.0].map(&mut at) else { return false };
        let whole = s.way(a, b);
        let off = |p: P, part: f64| { let w = s.way(a, p); (w[0] - whole[0] * part).hypot(w[1] - whole[1] * part) };
        let long = whole[0].hypot(whole[1]);
        off(m, 0.381).max(off(n, 0.823)) > 4.0 + long
    })
}

/// the pieces of a line: as many places as it takes to be right to a quarter of a pixel, broken where it jumps or isn't there; `whole`: also what is out of sight
fn follow(g: &mut Graph, f: &mut dyn FnMut(&mut Graph, f64) -> Option<P>, from: f64, to: f64, steps: usize, screen: &Screen, whole: bool) -> Vec<Vec<P>> {
    // a part of the line; it goes on with the last piece if it begins where that ends
    fn add(out: &mut Vec<Vec<P>>, from: P, to: P) {
        match out.last_mut() {
            Some(l) if l[l.len() - 1] == from => l.push(to),
            _ => out.push(vec![from, to]),
        }
    }
    fn between(g: &mut Graph, f: &mut dyn FnMut(&mut Graph, f64) -> Option<P>, a: (f64, Option<P>), b: (f64, Option<P>), deep: u32, s: &Screen, whole: bool, left: &mut u32, out: &mut Vec<Vec<P>>) {
        let x = (a.0 + b.0) / 2.0;
        match (a.1, b.1) {
            (None, None) if deep > 1 => {}
            (Some(p), Some(q)) if s.away(p, q) => if whole { add(out, p, q) },
            (Some(p), Some(q)) if *left == 0 => add(out, p, q),
            (None, _) | (_, None) if *left == 0 => {}
            _ => {
                *left -= 1;
                let m = (x, f(g, x));
                if let (Some(p), Some(q), Some(m)) = (a.1, b.1, m.1) {
                    let (whole, half) = (s.way(p, q), s.way(p, m));
                    let length = whole[0].hypot(whole[1]);
                    let off = if length < 1e-9 { half[0].hypot(half[1]) } else { (whole[0] * half[1] - whole[1] * half[0]).abs() / length };
                    let along = (whole[0] * half[0] + whole[1] * half[1]) / (length * length).max(1e-18);
                    // on the line between them, and about in the middle: a step in the line has its middle at one end
                    if off < 0.25 && (length < 1.0 || (0.2..0.8).contains(&along)) {
                        return add(out, p, q);
                    }
                }
                if deep >= 24 || x <= a.0 || x >= b.0 {
                    // a jump, or the edge of where it is defined
                    if let (Some(p), Some(q)) = (a.1, b.1) {
                        let w = s.way(p, q);
                        if w[0].hypot(w[1]) < 2.0 {
                            add(out, p, q);
                        }
                    }
                    return;
                }
                between(g, f, a, m, deep + 1, s, whole, left, out);
                between(g, f, m, b, deep + 1, s, whole, left, out);
            }
        }
    }
    let mut out = vec![];
    // a line of random numbers is never right: it ends all the same
    let mut left = 100_000;
    let mut a = (from, f(g, from));
    for k in 1..=steps {
        let x = if k == steps { to } else { from + (to - from) * k as f64 / steps as f64 };
        let b = (x, f(g, x));
        between(g, f, a, b, 0, screen, whole, &mut left, &mut out);
        a = b;
    }
    out
}

/// Where a formula of x and y is zero, or above zero: squares of the screen, cut into four as long as the border runs through them.
fn plane(g: &mut Graph, f: &mut dyn FnMut(&mut Graph, P) -> Vec<f64>, line_only: bool, unit: P, out: &mut Drawn) {
    const WIDE: i32 = 16;                                                      // half pixels a side
    let ([left, _, _, top], log) = (g.viewport, g.log_axes());
    let along = |from: f64, by: f64, log: bool| if log { from * 10f64.powf(by) } else { from + by };
    let at = |x: i32, y: i32| [along(left, x as f64 / 2.0 / unit[0], log[0]), along(top, -(y as f64) / 2.0 / unit[1], log[1])];
    let (w, h) = ((g.size.0 * 2.0) as i32 / WIDE + 2, (g.size.1 * 2.0) as i32 / WIDE + 2);
    let mut known: HashMap<(i32, i32), Rc<Vec<f64>>> = HashMap::new();
    let mut value = |g: &mut Graph, f: &mut dyn FnMut(&mut Graph, P) -> Vec<f64>, x: i32, y: i32| known.entry((x, y)).or_insert_with(|| Rc::new(f(g, at(x, y)))).clone();
    let mut todo: Vec<(i32, i32, i32)> = (-1..h).flat_map(|y| (-1..w).map(move |x| (x * WIDE, y * WIDE, WIDE))).collect();
    let mut crossings: HashMap<((i32, i32), (i32, i32), usize), Rc<(P, Vec<f64>, bool)>> = HashMap::new();
    // pieces of the border, by their ends
    let mut pieces: Vec<[P; 2]> = vec![];
    while let Some((x, y, s)) = todo.pop() {
        let corners = [(x, y), (x + s, y), (x + s, y + s), (x, y + s)];
        let v = corners.map(|c| value(g, f, c.0, c.1));
        let n = v[0].len();
        let all = |test: &dyn Fn(f64) -> bool| v.iter().all(|v| v.iter().all(|&x| test(x)));
        // the values change a lot within it: something may hide inside
        let flat = (0..n).all(|k| {
            let (a, b) = v.iter().fold((f64::MAX, f64::MIN), |m, v| (m.0.min(v[k]), m.1.max(v[k])));
            a > 0.0 && a > (b - a) * 0.5 || b < 0.0 && -b > (b - a) * 0.5 || a.is_nan() || a > b
        });
        let undefined = v.iter().any(|v| v.iter().any(|x| x.is_nan()));
        if all(&|x| x.is_nan()) && s <= WIDE / 2 {
            continue;
        }
        if !undefined && flat {
            let inside = all(&|x| x > 0.0);
            if inside && !line_only {
                let p = corners.map(|c| at(c.0, c.1));
                out.area.push([p[0], p[1], p[2]]);
                out.area.push([p[0], p[2], p[3]]);
            }
            if inside || (0..n).any(|k| v.iter().all(|v| v[k] < 0.0)) || line_only {
                continue;
            }
        }
        if s > 2 && !(s <= WIDE / 4 && !undefined && (0..n).all(|k| v.iter().all(|v| v[k] > 0.0) || v.iter().all(|v| v[k] < 0.0))) {
            let h = s / 2;
            todo.extend([(x, y, h), (x + h, y, h), (x, y + h, h), (x + h, y + h, h)]);
            continue;
        }
        if undefined {
            continue;
        }
        // small enough: two triangles, cut where each condition is zero
        for t in [[0, 1, 2], [0, 2, 3]] {
            // place, values, and which corner of the square it is
            type Corner = (P, Vec<f64>, Option<usize>);
            let mut shape: Vec<Corner> = t.iter().map(|&c| (at(corners[c].0, corners[c].1), v[c].to_vec(), Some(c))).collect();
            let mut borders: Vec<[Corner; 2]> = vec![];
            for k in 0..n {
                // where it is zero between two places, and whether it jumps there
                let mut cut = |a: &Corner, b: &Corner| -> (Corner, bool) {
                    if let (Some(i), Some(j)) = (a.2, b.2) {
                        // the same from both sides
                        let (i, j) = if corners[i] <= corners[j] { (i, j) } else { (j, i) };
                        let c = crossings.entry((corners[i], corners[j], k)).or_insert_with(|| Rc::new(crossing(&mut |p| f(g, p), [at(corners[i].0, corners[i].1), at(corners[j].0, corners[j].1)], [&v[i], &v[j]], k)));
                        return ((c.0, c.1.clone(), None), c.2);
                    }
                    let (a, b) = if a.0 <= b.0 { (a, b) } else { (b, a) };
                    let m = a.1[k] / (a.1[k] - b.1[k]);
                    (([a.0[0] + (b.0[0] - a.0[0]) * m, a.0[1] + (b.0[1] - a.0[1]) * m], a.1.iter().zip(&b.1).map(|(a, b)| a + (b - a) * m).collect(), None), false)
                };
                let mut next = vec![];
                let mut ends = vec![];
                let mut jumps = false;
                for j in 0..shape.len() {
                    let (a, b) = (&shape[j], &shape[(j + 1) % shape.len()]);
                    if a.1[k] >= 0.0 {
                        next.push(a.clone());
                    }
                    if (a.1[k] >= 0.0) != (b.1[k] >= 0.0) {
                        let (c, jump) = cut(a, b);
                        jumps |= jump;
                        ends.push(c.clone());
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
                    borders.push([a.clone(), b.clone()]);
                }
                shape = next;
                if shape.is_empty() {
                    break;
                }
            }
            if !line_only {
                for j in 1..shape.len().saturating_sub(1) {
                    out.area.push([shape[0].0, shape[j].0, shape[j + 1].0]);
                }
            }
            pieces.extend(borders.into_iter().map(|[a, b]| [a.0, b.0]).filter(|p| p[0] != p[1]));
        }
    }
    out.lines = joined(pieces);
}

/// Where one of the values is zero between two places at which it has different signs, all values there, and whether it jumps past zero.
/// A straight line between both is only the first guess: with it alone the border of \sin(20x)\sin(20y)>0 went to and fro by half a pixel.
fn crossing(f: &mut dyn FnMut(P) -> Vec<f64>, ends: [P; 2], [a, b]: [&[f64]; 2], k: usize) -> (P, Vec<f64>, bool) {
    let place = |t: f64| [0, 1].map(|i| ends[0][i] + (ends[1][i] - ends[0][i]) * t);
    let guess = |[(s, a), (t, b)]: [(f64, f64); 2]| { let m = s + (t - s) * (a / (a - b)); if m.is_finite() { m } else { (s + t) / 2.0 } };
    let whole = (a[k] - b[k]).abs();
    let mut within = [(0.0, a[k]), (1.0, b[k])];
    let mut v = vec![];
    for step in 0..7 {
        // two guesses are enough for a line that is anything like straight; then halves tell whether it is one
        let t = if step < 2 { guess(within) } else { (within[0].0 + within[1].0) / 2.0 };
        v = f(place(t));
        if v[k].is_nan() {
            return (place(t), v, true);
        }
        within[((v[k] >= 0.0) != (a[k] >= 0.0)) as usize] = (t, v[k]);
        if step == 1 && v[k].abs() <= whole * 0.02 {
            return (place(guess(within)), v, false);
        }
    }
    // the nearer both sides, the steeper a jump
    let steep = (within[0].1 - within[1].1).abs() / (within[1].0 - within[0].0);
    (place(guess(within)), v, !(steep <= whole * 8.0))
}

/// one line from many small pieces that share their ends
fn joined(pieces: Vec<[P; 2]>) -> Vec<Vec<P>> {
    let key = |p: P| (p[0].to_bits(), p[1].to_bits());
    let mut ends: HashMap<(u64, u64), Vec<usize>> = HashMap::new();
    for (i, p) in pieces.iter().enumerate() {
        ends.entry(key(p[0])).or_default().push(i);
        ends.entry(key(p[1])).or_default().push(i);
    }
    let mut done = vec![false; pieces.len()];
    let mut out = vec![];
    for i in 0..pieces.len() {
        if std::mem::replace(&mut done[i], true) {
            continue;
        }
        let mut line = std::collections::VecDeque::from(pieces[i]);
        for front in [false, true] {
            loop {
                let end = if front { line[0] } else { line[line.len() - 1] };
                let Some(&j) = ends[&key(end)].iter().find(|&&j| !done[j]) else { break };
                done[j] = true;
                let other = if key(pieces[j][0]) == key(end) { pieces[j][1] } else { pieces[j][0] };
                if front { line.push_front(other) } else { line.push_back(other) }
            }
        }
        out.push(line.into());
    }
    out
}
