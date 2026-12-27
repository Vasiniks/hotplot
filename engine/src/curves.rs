//! Lines and areas given by formulas: y=f(x), x=f(y), r=f(\theta), (f(t),g(t)), equations and inequalities in x and y.
//! What Desmos does about where it looks isn't known; here a line is followed until it is right to a fraction of a pixel.
use crate::graph::{names_in, Graph, Kind};
use crate::parse::{Ast, Cmp, Name};
use crate::value::{Ty, Val};
use std::collections::{HashMap, HashSet};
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
            let named = |a: &Ast, n: Name| matches!(a, Ast::Name(m) if *m == n);
            // (shape, functions with their variables)
            let (shape, bodies): (Shape, Vec<(Ast, Vec<Name>, Cmp)>) = match (&*ast, params) {
                // f(x)=...: the letter doesn't matter, but g(y) lies on its side
                (a, Some(p)) if p.len() == 1 => {
                    let known = self.instance(d, &p, &[Ty::Num]);
                    if !matches!(known, Ok((_, Ty::Num | Ty::Nums))) {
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
                                if found.is_none() && named(a, v) && free(self, v) && !on(self, b, v) {
                                    if shape == Shape::Polar && c != Cmp::Eq {
                                        // everything nearer or further than the line
                                        found = Some((Shape::Plane, vec![(minus(a, b), vec![r, turn], c)]));
                                        continue;
                                    }
                                    found = Some((shape, vec![(b.clone(), vec![other], c)]));
                                }
                            }
                        }
                    }
                    match found {
                        Some(f) => f,
                        None if on(self, &ast, x) || on(self, &ast, y) => {
                            (Shape::Plane, sides.windows(2).zip(how).map(|(s, c)| (minus(&s[0], &s[1]), vec![x, y], *c)).collect())
                        }
                        None => continue,
                    }
                }
                (a, None) => {
                    let group = matches!(a, Ast::Group(_)) || !on(self, a, x);
                    if group && on(self, a, t) {
                        (Shape::Path, vec![(a.clone(), vec![t], Cmp::Eq)])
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

    /// the curves of an item as they are now; None if there is nothing to draw
    pub fn curves(&mut self, i: usize, used: &mut Vec<u32>) -> Option<Vec<Drawn>> {
        let c = self.items[i].curve.clone()?;
        let mut fs = vec![];
        for (n, _) in &c.parts {
            let params = self.defs[*n as usize].params.clone().unwrap();
            let (code, ty) = self.instance(*n, &params, &vec![Ty::Num; params.len()]).ok()?;
            let fits = if c.shape == Shape::Path { matches!(ty, Ty::Point | Ty::Points) } else { matches!(ty, Ty::Num | Ty::Nums) };
            if !fits {
                return None;
            }
            fs.push((self.codes[code as usize].clone(), ty.is_list()));
        }
        let bounds = |g: &mut Graph, from: f64, to: f64| (g.part_value(i, "from").map_or(from, |v| v.num().v()), g.part_value(i, "to").map_or(to, |v| v.num().v()));
        let [left, right, bottom, top] = self.viewport;
        let unit = [self.size.0 / (right - left), self.size.1 / (top - bottom)];
        let before = self.begin_reading();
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
                        let v = if *list { v.at(k) } else { v }.num().v();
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
            let place = |v: Val, x: f64| -> P {
                match c.shape {
                    Shape::Up => [x, v.num().v()],
                    Shape::Across => [v.num().v(), x],
                    Shape::Polar => { let r = v.num().v(); [r * x.cos(), r * x.sin()] }
                    _ => { let p = v.point(); [p[0].v(), p[1].v()] }
                }
            };
            let (from, to, steps) = match c.shape {
                Shape::Up => { let (a, b) = bounds(self, left, right); (a.max(left), b.min(right), self.size.0 / 3.0) }
                Shape::Across => { let (a, b) = bounds(self, bottom, top); (a.max(bottom), b.min(top), self.size.1 / 3.0) }
                Shape::Polar => { let (a, b) = bounds(self, 0.0, 12.0 * std::f64::consts::PI); (a, b, (b - a) * 32.0) }
                _ => { let (a, b) = bounds(self, 0.0, 1.0); (a, b, 512.0) }
            };
            if !(to >= from) || !from.is_finite() || !to.is_finite() {
                continue;
            }
            let mut f = |g: &mut Graph, x: f64| -> Option<P> {
                let p = place(value(g, x), x);
                (p[0].is_finite() && p[1].is_finite()).then_some(p)
            };
            let screen = Screen { sides: self.viewport, unit };
            d.lines = follow(self, &mut f, from, to, steps.clamp(16.0, 20_000.0) as usize, &screen);
            if how != Cmp::Eq {
                // everything on one side, to the edge of the screen
                let up = matches!(how, Cmp::Gt | Cmp::Ge);
                let axis = if c.shape == Shape::Up { 1 } else { 0 };
                let (low, high) = if axis == 1 { (bottom, top) } else { (left, right) };
                let more = (high - low) * 0.01;
                let end = if up { high + more } else { low - more };
                for l in &d.lines {
                    for s in l.windows(2) {
                        let (mut a, mut b) = (s[0], s[1]);
                        (a[axis], b[axis]) = (a[axis].clamp(low - more, high + more), b[axis].clamp(low - more, high + more));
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

struct Screen {
    sides: [f64; 4],
    unit: P,
}
impl Screen {
    /// both on the same far side: whatever lies between can't be seen
    fn away(&self, a: P, b: P) -> bool {
        let [l, r, d, u] = self.sides;
        let (w, h) = ((r - l) * 0.1, (u - d) * 0.1);
        a[0] < l - w && b[0] < l - w || a[0] > r + w && b[0] > r + w || a[1] < d - h && b[1] < d - h || a[1] > u + h && b[1] > u + h
    }
}

/// the pieces of a line: as many places as it takes to be right to a quarter of a pixel, broken where it jumps or isn't there
fn follow(g: &mut Graph, f: &mut dyn FnMut(&mut Graph, f64) -> Option<P>, from: f64, to: f64, steps: usize, screen: &Screen) -> Vec<Vec<P>> {
    // a part of the line; it goes on with the last piece if it begins where that ends
    fn add(out: &mut Vec<Vec<P>>, from: P, to: P) {
        match out.last_mut() {
            Some(l) if l[l.len() - 1] == from => l.push(to),
            _ => out.push(vec![from, to]),
        }
    }
    fn between(g: &mut Graph, f: &mut dyn FnMut(&mut Graph, f64) -> Option<P>, a: (f64, Option<P>), b: (f64, Option<P>), deep: u32, s: &Screen, out: &mut Vec<Vec<P>>) {
        let x = (a.0 + b.0) / 2.0;
        match (a.1, b.1) {
            (None, None) if deep > 1 => {}
            (Some(p), Some(q)) if s.away(p, q) => {}
            _ => {
                let m = (x, f(g, x));
                if let (Some(p), Some(q), Some(m)) = (a.1, b.1, m.1) {
                    let v = |a: P, b: P| [(b[0] - a[0]) * s.unit[0], (b[1] - a[1]) * s.unit[1]];
                    let (whole, half) = (v(p, q), v(p, m));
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
                        if ((q[0] - p[0]) * s.unit[0]).hypot((q[1] - p[1]) * s.unit[1]) < 2.0 {
                            add(out, p, q);
                        }
                    }
                    return;
                }
                between(g, f, a, m, deep + 1, s, out);
                between(g, f, m, b, deep + 1, s, out);
            }
        }
    }
    let mut out = vec![];
    let mut a = (from, f(g, from));
    for k in 1..=steps {
        let x = if k == steps { to } else { from + (to - from) * k as f64 / steps as f64 };
        let b = (x, f(g, x));
        between(g, f, a, b, 0, screen, &mut out);
        a = b;
    }
    out
}

/// Where a formula of x and y is zero, or above zero: squares of the screen, cut into four as long as the border runs through them.
fn plane(g: &mut Graph, f: &mut dyn FnMut(&mut Graph, P) -> Vec<f64>, line_only: bool, unit: P, out: &mut Drawn) {
    const WIDE: i32 = 16;                                                      // half pixels a side
    let [left, _, _, top] = g.viewport;
    let at = |x: i32, y: i32| [left + x as f64 / 2.0 / unit[0], top - y as f64 / 2.0 / unit[1]];
    let (w, h) = ((g.size.0 * 2.0) as i32 / WIDE + 2, (g.size.1 * 2.0) as i32 / WIDE + 2);
    let mut known: HashMap<(i32, i32), Rc<Vec<f64>>> = HashMap::new();
    let mut value = |g: &mut Graph, f: &mut dyn FnMut(&mut Graph, P) -> Vec<f64>, x: i32, y: i32| known.entry((x, y)).or_insert_with(|| Rc::new(f(g, at(x, y)))).clone();
    let mut todo: Vec<(i32, i32, i32)> = (-1..h).flat_map(|y| (-1..w).map(move |x| (x * WIDE, y * WIDE, WIDE))).collect();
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
            let mut shape: Vec<(P, Vec<f64>)> = t.iter().map(|&c| (at(corners[c].0, corners[c].1), v[c].to_vec())).collect();
            let mut borders: Vec<[(P, Vec<f64>); 2]> = vec![];
            for k in 0..n {
                let cut = |a: &(P, Vec<f64>), b: &(P, Vec<f64>)| {
                    // the same from both sides
                    let (a, b) = if a.0 <= b.0 { (a, b) } else { (b, a) };
                    let m = a.1[k] / (a.1[k] - b.1[k]);
                    ([a.0[0] + (b.0[0] - a.0[0]) * m, a.0[1] + (b.0[1] - a.0[1]) * m], a.1.iter().zip(&b.1).map(|(a, b)| a + (b - a) * m).collect::<Vec<f64>>())
                };
                let mut next = vec![];
                let mut ends = vec![];
                for j in 0..shape.len() {
                    let (a, b) = (&shape[j], &shape[(j + 1) % shape.len()]);
                    if a.1[k] >= 0.0 {
                        next.push(a.clone());
                    }
                    if (a.1[k] >= 0.0) != (b.1[k] >= 0.0) {
                        let c = cut(a, b);
                        ends.push(c.clone());
                        next.push(c);
                    }
                }
                // earlier borders end where this condition does
                borders = borders.into_iter().filter_map(|[a, b]| match (a.1[k] >= 0.0, b.1[k] >= 0.0) {
                    (true, true) => Some([a, b]),
                    (false, false) => None,
                    (true, false) => { let c = cut(&a, &b); Some([a, c]) }
                    (false, true) => { let c = cut(&a, &b); Some([c, b]) }
                }).collect();
                // zero, not a jump from one side to the other
                let steep = t.iter().map(|&c| v[c][k].abs()).fold(0.0, f64::max);
                if let [a, b] = &ends[..] {
                    let m = f(g, [(a.0[0] + b.0[0]) / 2.0, (a.0[1] + b.0[1]) / 2.0]);
                    if m[k].abs() <= steep * 0.75 {
                        borders.push([a.clone(), b.clone()]);
                    }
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
