//! Lines and areas given by formulas: y=f(x), x=f(y), r=f(\theta), (f(t),g(t)), equations and inequalities in x and y.
//! What Desmos does about where it looks isn't known; here a line is followed until it is right to a fraction of a pixel.
use crate::complex::plainly;
use crate::code::Code;
use crate::flat::Plan;
use crate::graph::{names_in, Graph, Kind};
use crate::parse::{Ast, Cmp, Name};
use crate::tiles::{joined, log10, power10, tile, Grid, Tile, BLOCK, SIDE};
use crate::value::{Ty, Val};
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::rc::Rc;
use std::sync::Arc;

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
            if !matches!(self.items[i].kind, Kind::Formula | Kind::NotYet(_)) || self.space.as_ref().is_some_and(|s| s.forms.contains_key(&i) || s.verdicts.get(&i).is_some_and(|v| !v.drawn)) {
                continue;
            }
            let Some(d) = self.items[i].def else { continue };
            let (Some(ast), params) = (self.defs[d as usize].ast.clone(), self.defs[d as usize].params.clone()) else { continue };
            let free = |g: &Graph, n: Name| g.defs[n as usize].ast.is_none() && g.defs[n as usize].error.is_none() && !g.defs[n as usize].fixed;
            let on = |g: &mut Graph, a: &Ast, v: Name| {
                let mut all = HashSet::new();
                names_in(a, &mut vec![], &mut all);
                // (a function that is called may give v a value where it is read)
                free(g, v) && (all.contains(&v) || all.iter().any(|&n| g.hangs_on(n, v)) && g.free_names(a, &[]).contains(&v))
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
                // (with complex numbers only over x and y: f(z) is for them)
                (_, Some(p)) if self.names.complex && !p.iter().all(|p| [x, y].contains(p)) => continue,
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
                    if sides.len() > 2 && !solved(self) && (self.space.is_none() || how.contains(&Cmp::Eq)) {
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
    pub fn curves(&mut self, i: usize, used: &mut Vec<u32>) -> Option<Arc<Vec<Drawn>>> {
        if self.busy.contains(&i) {
            // somebody is at it; when that is done it is looked at again
            return Some(self.drawn.get(&i).cloned().unwrap_or_default());
        }
        let mut t = self.to_trace(i, used, if self.live { self.more } else { 0.0 })?;
        if self.live && !matches!(t, Task::Ready(_)) {
            self.tasks.insert(i, t);
            return Some(self.drawn.get(&i).cloned().unwrap_or_default());
        }
        self.answer(i, &mut t, None, used);
        t.go(None);
        let (drawn, kept) = t.done();
        self.kept.extend(kept.map(|k| (i, k)));
        Some(drawn)
    }
    /// In a window what is shown may be behind, or drawn by the card alone: then the curves as they are now, so many pixels around a place.
    pub fn curves_at(&mut self, i: usize, at: [f64; 2], around: f64) -> Option<Arc<Vec<Drawn>>> {
        if !self.busy.contains(&i) && !self.tasks.contains_key(&i) && !self.large.contains(&i) {
            return None;
        }
        let v = crate::scene::View::new(self, 1.0);
        let p = v.pixel(at);
        let ([left, top], [right, bottom]) = (v.under(p[0] - around, p[1] - around), v.under(p[0] + around, p[1] + around));
        let whole = (self.viewport, self.size, self.kept.remove(&i), self.slowly.remove(&i));
        (self.viewport, self.size) = ([left, right, bottom, top], (2.0 * around, 2.0 * around));
        // what was there around the last place: mostly the same tiles
        let last = self.close.take().filter(|c| c.0 == i);
        if let Some((_, kept, slow)) = last {
            self.kept.insert(i, kept);
            self.slowly.extend(slow.map(|s| (i, s)));
        }
        let mut task = self.to_trace(i, &mut vec![], 0.0);
        // the mouse never waits for it: what isn't there in time isn't there
        let until = Some(web_time::Instant::now() + std::time::Duration::from_millis(10));
        let answered = task.as_mut().is_none_or(|t| self.answer(i, t, until, &mut vec![]) == Some(true));
        (self.viewport, self.size) = (whole.0, whole.1);
        self.kept.remove(&i);
        self.kept.extend(whole.2.map(|k| (i, k)));
        let slow = self.slowly.remove(&i);
        self.slowly.extend(whole.3.map(|s| (i, s)));
        let mut task = task.filter(|_| answered)?;
        if !task.go(until) {
            // the next time it goes on from there
            self.close = task.so_far().map(|k| (i, k, slow));
            return None;
        }
        let (drawn, kept) = task.done();
        self.close = kept.map(|k| (i, k, slow));
        Some(drawn)
    }
    /// The same for a quarter of the pixels each way: a sixteenth of the work, for a first look. And what was read for it.
    pub fn coarsely(&mut self, i: usize) -> Option<(Task, Vec<u32>)> {
        let whole = (self.size, self.kept.remove(&i), self.slowly.remove(&i));
        let mut used = vec![];
        self.size = (whole.0.0 / 4.0, whole.0.1 / 4.0);
        let task = self.to_trace(i, &mut used, 0.0);
        self.size = whole.0;
        self.kept.remove(&i);
        self.kept.extend(whole.1.map(|k| (i, k)));
        self.slowly.remove(&i);
        self.slowly.extend(whole.2.map(|s| (i, s)));
        Some((task?, used))
    }
    /// the functions of a curve and what they give; None if there is nothing to draw
    fn functions(&mut self, c: &Curve) -> Option<Vec<(Rc<Code>, Ty)>> {
        let mut fs = vec![];
        for (n, _) in &c.parts {
            let params = self.defs[*n as usize].params.clone().unwrap();
            let (code, ty) = self.instance(*n, &params, &vec![Ty::Num; params.len()], &[]).ok()?;
            let complex = ty.element() == Ty::Thing(crate::value::Thing::Complex);
            let fits = complex || if c.shape == Shape::Path { matches!(ty, Ty::Point | Ty::Points) } else { matches!(ty, Ty::Num | Ty::Nums) };
            if !fits {
                return None;
            }
            fs.push((self.codes[code as usize].clone(), ty));
        }
        Some(fs)
    }
    /// how many there are: the shortest of the lists
    fn how_many(&mut self, fs: &[(Rc<Code>, Ty)], vars: usize) -> usize {
        let mut count = None;
        for (code, ty) in fs {
            if ty.is_list() {
                let v = self.run_with(code, &[0.0; 2][..vars]);
                count = Some(count.unwrap_or(usize::MAX).min(v.len()));
            }
        }
        count.unwrap_or(1)
    }
    /// The steps of an area or an equation in x and y with one condition, and how many elements it has. `before`: what this gave the last time.
    pub fn steps(&mut self, i: usize, before: Option<&Steps>) -> Option<Steps> {
        let c = self.items[i].curve.clone()?;
        if c.shape != Shape::Plane || c.parts.len() != 1 {
            return None;
        }
        let fs = self.functions(&c)?;
        // the same functions, and everything they read is as it was: a graph that was opened anew has others
        if let Some(s) = before {
            let fits = !s.maker.plans.iter().any(|p| p.flat.rough) || self.near_enough.iter().any(|n| Rc::ptr_eq(&n.code, &s.codes[0]) && n.fits(self.viewport, self.moving));
            if fits && s.degrees == self.degrees && s.codes.len() == fs.len() && s.codes.iter().zip(&fs).all(|(a, b)| Rc::ptr_eq(a, &b.0)) && !self.changed(&s.used, s.built) {
                return Some(s.clone());
            }
        }
        let (state, mut used) = (self.begin_reading(), vec![]);
        let many = self.how_many(&fs, 2);
        let maker = self.maker(c.shape, &fs, 2, many, before.map_or(&[][..], |s| &s.maker.plans));
        self.end_reading(state, &mut used);
        Some(Steps { maker: Arc::new(maker?), many, codes: fs.into_iter().map(|f| f.0).collect(), used: used.into(), built: self.now, degrees: self.degrees })
    }
    /// what has to be done for the curves of an item, everything that hangs on other items worked out; `more`: also so many pixels out of sight
    fn to_trace(&mut self, i: usize, used: &mut Vec<u32>, more: f64) -> Option<Task> {
        let c = self.items[i].curve.clone()?;
        let fs = self.functions(&c)?;
        // on an axis with equal steps for equal factors the unit is a power of ten
        let log = self.log_axes();
        let on = |v: f64, k: usize| if log[k] { log10(v) } else { v };
        let [left, right, bottom, top] = self.viewport;
        let unit = [self.size.0 / (on(right, 0) - on(left, 0)), self.size.1 / (on(top, 1) - on(bottom, 1))];
        let beyond = |v: f64, k: usize, by: f64| if more == 0.0 { v } else if log[k] { v * 10f64.powf(by / unit[k]) } else { v + by / unit[k] };
        let sight = Sight {
            sides: [beyond(left, 0, -more), beyond(right, 0, more), beyond(bottom, 1, -more), beyond(top, 1, more)],
            size: [self.size.0 + 2.0 * more, self.size.1 + 2.0 * more],
            unit, log,
        };
        let before = self.begin_reading();
        let vars = if c.shape == Shape::Plane { 2 } else { 1 };
        let many = self.how_many(&fs, vars);
        let kept = self.kept.remove(&i);
        let maker = self.maker(c.shape, &fs, vars, many, kept.as_ref().and_then(|k| k.of.as_ref()).map_or(&[][..], |m| &m.plans));
        self.kept.extend(kept.map(|k| (i, k)));
        let task = if c.shape == Shape::Plane { self.planes(i, &c, &fs, maker, many, sight, used) } else { self.lines(i, &c, maker, many, sight) };
        self.end_reading(before, used);
        Some(task)
    }

    /// the flat form of the functions of a curve; None: the evaluator has to do it
    fn maker(&mut self, shape: Shape, fs: &[(Rc<Code>, Ty)], vars: usize, many: usize, before: &[Arc<Plan>]) -> Option<Maker> {
        let codes: Vec<Rc<Code>> = fs.iter().map(|f| f.0.clone()).collect();
        let s = self.stretches(&codes, vars, many)?;
        let wide = s.flat.outs.len() / s.from.len();
        let one = s.from.len() == 1;
        let plans = (0..s.from.len()).map(|n| {
            let f = if one { s.flat.clone() } else { s.flat.only(&(n * wide..(n + 1) * wide).collect::<Vec<_>>()) };
            match before.get(n) { Some(p) => p.with(f), None => Arc::new(Plan::new(f)) }
        }).collect::<Vec<_>>();
        if s.flat.rough && !(one && codes.len() == 1 && shape != Shape::Path && self.is_near(shape, &codes[0], &plans[0])) {
            return None;
        }
        Some(Maker { plans, from: s.from })
    }

    /// the same for a form in space (space.rs); what is only nearly right isn't taken
    pub fn maker_in_space(&mut self, codes: &[Rc<Code>], vars: usize, many: usize) -> Option<Maker> {
        let s = self.stretches(codes, vars, many)?;
        if s.flat.rough || s.from.is_empty() {
            return None;
        }
        let wide = s.flat.outs.len() / s.from.len();
        let plans = (0..s.from.len()).map(|n| Arc::new(Plan::new(s.flat.only(&(n * wide..(n + 1) * wide).collect::<Vec<_>>())))).collect();
        Some(Maker { plans, from: s.from })
    }

    /// Integrals in the flat form are only nearly right: are they, for the part of the paper that is seen? The evaluator is asked at some places.
    fn is_near(&mut self, shape: Shape, code: &Rc<Code>, plan: &Plan) -> bool {
        let flat = &plan.flat;
        if let Some(n) = self.near_enough.iter().find(|n| Rc::ptr_eq(&n.code, code) && n.fits(self.viewport, self.moving) && n.flat.same(flat)) {
            return n.near;
        }
        let log = self.log_axes();
        let [left, right, bottom, top] = self.viewport;
        let on = |v: f64, k: usize| if log[k] { log10(v) } else { v };
        let grid = Grid { from: [left, top], unit: [self.size.0 / (on(right, 0) - on(left, 0)), self.size.1 / (on(top, 1) - on(bottom, 1))], log, shaken: false };
        let half = if self.degrees { 180.0 } else { PI };
        // values for the steps, and those that belong to a place
        let values = |places: &[[f64; 2]]| {
            let (xs, ys): (Vec<f64>, Vec<f64>) = places.iter().map(|p| (p[0], p[1])).unzip();
            let (mut out, none) = (vec![], vec![0.0; xs.len()]);
            plan.all(&mut plan.desk(), &if shape == Shape::Plane { vec![&xs[..], &ys, &none] } else { vec![&xs[..], &none] }, &mut out);
            out.chunks_exact(flat.outs.len()).map(|v| v[0]).collect::<Vec<f64>>()
        };
        // a long formula is asked at fewer
        let first: Vec<[f64; 2]> = crate::shade::spread(12, [self.size.0, self.size.1]).iter().map(|p| grid.between(p[0], p[1])).collect();
        let (xs, ys): (Vec<f64>, Vec<f64>) = first.iter().map(|p| (p[0], p[1])).unzip();
        let work = plan.work(&if shape == Shape::Plane { vec![&xs[..], &ys, &[0.0; 12]] } else { vec![&xs[..], &[0.0; 12]] }, crate::shade::MOST_WORK);
        let near = work <= crate::shade::MOST_WORK && {
            let places = if work < 30_000.0 { 24 } else { 12 };
            let at = crate::shade::spread(places, [self.size.0, self.size.1]);
            let around = [[0.0, 0.0], [0.5, 0.0], [-0.5, 0.0], [0.0, 0.5], [0.0, -0.5]];
            let all: Vec<[f64; 2]> = match shape {
                Shape::Plane => around.iter().flat_map(|d| at.iter().map(move |p| grid.between(p[0] + d[0], p[1] + d[1]))).collect(),
                Shape::Up => at.iter().map(|p| grid.between(p[0], 0.0)).collect(),
                Shape::Across => at.iter().map(|p| { let p = grid.between(0.0, p[1]); [p[1], 0.0] }).collect(),
                _ => at.iter().map(|p| [p[0] / self.size.0 * 4.0 * half, 0.0]).collect(),
            };
            let value = values(&all);
            let (begun, mut asked, mut bad) = (web_time::Instant::now(), 0, 0);
            self.for_a_picture(|g| for n in 0..places {
                if asked >= 8 && begun.elapsed().as_secs_f64() > 0.006 {
                    break;
                }
                asked += 1;
                let v = plainly(g.run_with(code, &all[n][..if shape == Shape::Plane { 2 } else { 1 }]), false);
                let (a, b) = (if code.tys[code.root as usize].is_list() { if v.len() > 0 { v.at(0).num().v() } else { f64::NAN } } else { v.num().v() }, value[n]);
                if a.is_nan() && b.is_nan() || a == b {
                    continue;
                }
                let off = (a - b).abs();
                bad += !if shape == Shape::Plane {
                    let [right, left, over, under] = [1, 2, 3, 4].map(|d| value[n + d * places]);
                    let slope = (right - left).hypot(over - under);
                    // a fraction of a pixel, or far from every border
                    off <= 0.3 * slope || a.signum() == b.signum() && a.abs() > off + 40.0 * slope
                } else {
                    let k = (shape == Shape::Up) as usize;
                    off <= 1e-4 * a.abs() || !log[k] && off * grid.unit[k] <= 0.2
                } as usize;
            });
            bad * 12 <= asked
        };
        self.near_enough.retain(|n| !Rc::ptr_eq(&n.code, code));
        if self.near_enough.len() > 50 {
            self.near_enough.clear();
        }
        self.near_enough.push(Near { code: code.clone(), flat: flat.clone(), view: self.viewport, near, heavy: work > HEAVY });
        near
    }

    fn lines(&mut self, i: usize, c: &Curve, maker: Option<Maker>, many: usize, sight: Sight) -> Task {
        let Sight { sides, size, unit, log } = sight;
        let [left, right, bottom, top] = sides;
        let on = |v: f64, k: usize| if log[k] { log10(v) } else { v };
        let how = c.parts[0].1;
        let bounds = |g: &mut Graph, from: f64, to: f64| [("from", from), ("to", to)].map(|(part, or)| match g.part_value(i, part) { Some(Val::Num(n)) if n.v().is_finite() => n.v(), _ => or }).into();
        // the axis that x of f(x) lies on, and x from its place there
        let own = (c.shape == Shape::Up && log[0]) || (c.shape == Shape::Across && log[1]);
        // a thick line goes on until its round end is out of sight
        let wide = self.part_value(i, "lineWidth").map_or(2.5, |v| match v { Val::Num(n) => n.v(), v => (0..v.len()).map(|k| v.at(k).num().v()).fold(0.0, f64::max) });
        let more = if wide > 3.0 && wide.is_finite() { wide.min(1000.0) } else { 0.0 };
        // dashes go on where the line is out of sight
        let dashed = c.shape != Shape::Path && matches!(self.items[i].json["lineStyle"].as_str(), Some("DASHED" | "DOTTED"));
        let turn = if self.degrees { PI / 180.0 } else { 1.0 };
        let half = PI / turn;
        let (from, to, steps) = match c.shape {
            Shape::Up | Shape::Across => {
                let (k, low, high) = if c.shape == Shape::Up { (0, left, right) } else { (1, bottom, top) };
                let more = more / unit[k];
                let (low, high) = if own { (low * 10f64.powf(-more), high * 10f64.powf(more)) } else { (low - more, high + more) };
                let (a, b) = bounds(self, low, high);
                (on(a.max(low), k), on(b.min(high), k), size[k] / 3.0)
            }
            Shape::Polar => { let (a, b) = bounds(self, 0.0, 12.0 * half); (a, b, (b - a) * turn * 32.0) }
            _ => { let (a, b) = bounds(self, 0.0, 1.0); (a, b, 512.0) }
        };
        if !(to >= from) || !from.is_finite() || !to.is_finite() {
            return Task::Ready(Arc::default());
        }
        let line = Line { shape: c.shape, screen: Screen { sides, unit, log }, own, turn, from, to, steps, whole: how != Cmp::Eq || dashed || self.items[i].json["fill"] == true, how };
        Task::Lines { ask: maker.is_none().then(Ask::default), maker, line, many, out: vec![], said: vec![] }
    }

    /// Areas and lines of formulas in x and y. Their tiles are kept: when only the paper moves, those that stay in sight are there already.
    #[allow(clippy::too_many_arguments)]
    fn planes(&mut self, i: usize, c: &Curve, fs: &[(Rc<Code>, Ty)], maker: Option<Maker>, many: usize, sight: Sight, used: &mut Vec<u32>) -> Task {
        let Sight { sides: [left, _, _, top], size, unit, log } = sight;
        let line_only = c.parts[0].1 == Cmp::Eq;
        // inside is above zero
        let turned: Vec<bool> = c.parts.iter().map(|p| matches!(p.1, Cmp::Lt | Cmp::Le)).collect();
        let mut kept = self.kept.remove(&i).filter(|k| k.turned == turned && k.line_only == line_only).unwrap_or_default();
        let [x, y] = kept.grid.away([left, top], unit, log).unwrap_or_else(|| {
            kept.grid = Grid { from: [left, top], unit, log, shaken: false };
            kept.tiles.clear();
            [0.0; 2]
        });
        let slow = self.slowly.remove(&i);
        let same = match &maker {
            Some(m) => kept.of.as_ref().is_some_and(|o| o.from == m.from && o.plans.len() == m.plans.len() && o.plans.iter().zip(&m.plans).all(|(a, b)| a.flat.same(&b.flat))),
            None => slow.as_ref().is_some_and(|s| s.0.len() == fs.len() && s.0.iter().zip(fs).all(|(a, b)| Rc::ptr_eq(a, &b.0)) && s.1.iter().all(|&d| { self.fresh(d); self.defs[d as usize].changed <= s.2 })),
        };
        if !same {
            kept.tiles.clear();
        }
        (kept.turned, kept.line_only) = (turned, line_only);
        // squares of 8 pixels that are looked at: one more on each side
        let square = |v: f64| (v / BLOCK as f64).floor() as i32;
        let per = SIDE / BLOCK;
        let range = [(square(x + 1e-6) - 1).div_euclid(per), (square(y + 1e-6) - 1).div_euclid(per), (square(x + size[0]) + 1).div_euclid(per) + 1, (square(y + size[1]) + 1).div_euclid(per) + 1];
        let all: Vec<At> = (0..many as u32).flat_map(|k| (range[1]..range[3]).flat_map(move |y| (range[0]..range[2]).map(move |x| (k, x, y)))).collect();
        let mut missing: Vec<At> = all.iter().filter(|t| !kept.tiles.contains_key(t)).copied().collect();
        // where the values of each condition begin, and whether there are two
        let own: Vec<(usize, bool)> = fs.iter().scan(0, |at, f| { let (from, two) = (*at, f.1.element() != Ty::Num); *at += 1 + two as usize; Some((from, two)) }).collect();
        let ask = maker.is_none().then(|| {
            // what was read for the tiles that stay counts too
            let reads = slow.as_ref().filter(|_| same).map_or(vec![], |s| s.1.clone());
            used.extend(&reads);
            if missing.is_empty() {
                self.slowly.extend(slow.map(|s| (i, s)));
            }
            // all elements of a tile are asked for together
            missing.sort_by_key(|t| (t.1, t.2, t.0));
            Ask { reads, ..Ask::default() }
        });
        kept.of = maker;
        let now = all.iter().filter_map(|t| kept.tiles.get(t)).map(|t| pieces(t)).sum();
        Task::Planes { kept, own, many, all, range, missing, open: matches!(c.parts[0].1, Cmp::Lt | Cmp::Gt), ask, said: vec![], size: Size { now, most: MOST_PIECES, over: false } }
    }

    /// What only the evaluator can do for a task, until then or to the end. Some(false): something is left; what it has said is remembered, and
    /// with that the way to where it was is short. None: this isn't the curve of the task anymore.
    pub fn answer(&mut self, i: usize, task: &mut Task, until: Option<web_time::Instant>, used: &mut Vec<u32>) -> Option<bool> {
        self.for_a_picture(|g| g.answer_all(i, task, until, used))
    }
    fn answer_all(&mut self, i: usize, task: &mut Task, until: Option<web_time::Instant>, used: &mut Vec<u32>) -> Option<bool> {
        if !task.asks() {
            return Some(true);
        }
        let c = self.items[i].curve.clone()?;
        let fs = self.functions(&c)?;
        let plane = c.shape == Shape::Plane;
        let before = self.begin_reading();
        let mut e = Asked { g: self, fs: &fs, many: task.many(), until, new: 0, stopped: false };
        let ask = match task {
            Task::Lines { line, many, out, ask: Some(ask), .. } if !plane => {
                while out.len() < *many && !e.stopped {
                    let k = out.len();
                    let lines = line.followed([false; 2], &mut |xs, out| out.extend(xs.iter().map(|&x| e.value(&mut ask.known, &[x], k, 0))));
                    if !e.stopped {
                        out.push(line.drawn(k, lines));
                    }
                }
                ask
            }
            Task::Planes { kept, missing, own, ask: Some(ask), .. } if plane && own.len() == fs.len() => {
                while let Some(&at) = missing.last().filter(|_| !e.stopped) {
                    let (k, x, y) = at;
                    if ask.tile != Some([x, y]) {
                        ask.known.clear();
                        ask.tile = Some([x, y]);
                    }
                    let t = tile(&mut |xs, ys, out| {
                        for p in xs.iter().zip(ys) {
                            for f in 0..fs.len() {
                                let v = e.value(&mut ask.known, &[*p.0, *p.1], k as usize, f);
                                out.push(if v[1] == 0.0 { v[0] } else { f64::NAN });
                            }
                        }
                        kept.turn(out);
                    }, &kept.grid, [x, y], fs.len(), kept.line_only);
                    if !e.stopped {
                        kept.tiles.insert(at, Arc::new(t));
                        missing.pop();
                    }
                }
                ask
            }
            _ => return None,
        };
        let done = !e.stopped;
        self.end_reading(before, &mut ask.reads);
        ask.reads.sort_unstable();
        ask.reads.dedup();
        if done {
            used.extend(&ask.reads);
            if plane {
                self.slowly.insert(i, (fs.iter().map(|f| f.0.clone()).collect(), std::mem::take(&mut ask.reads), self.now));
            }
        }
        Some(done)
    }
}

/// what the evaluator still has to say about a curve, and has said
#[derive(Default)]
pub struct Ask {
    /// for each place all functions of the first element, then of the second ...
    known: HashMap<[u64; 2], Box<[P]>>,
    tile: Option<[i32; 2]>,
    reads: Vec<u32>,
}
/// so many values are remembered; with more it isn't interrupted
const MOST_KNOWN: usize = 4_000_000;
struct Asked<'a> {
    g: &'a mut Graph,
    fs: &'a [(Rc<Code>, Ty)],
    many: usize,
    until: Option<web_time::Instant>,
    new: usize,
    stopped: bool,
}
impl Asked<'_> {
    /// of an element at a place; undefined once the time is over
    fn value(&mut self, known: &mut HashMap<[u64; 2], Box<[P]>>, at: &[f64], k: usize, f: usize) -> P {
        let key = [at[0].to_bits(), at.get(1).map_or(0, |y| y.to_bits())];
        let n = k * self.fs.len() + f;
        if let Some(v) = known.get(&key) {
            return v[n];
        }
        let full = known.len() * self.many * self.fs.len() >= MOST_KNOWN;
        // one answer at the least, or it would never end
        self.stopped |= !full && self.new > 0 && self.until.is_some_and(|u| web_time::Instant::now() >= u);
        if self.stopped {
            return [f64::NAN; 2];
        }
        self.new += 1;
        let values: Vec<Val> = self.fs.iter().map(|f| self.g.run_with(&f.0, at)).collect();
        let one = |k: usize, f: usize| match if self.fs[f].1.is_list() { values[f].at(k) } else { values[f].clone() } {
            Val::Num(n) => [n.v(), 0.0],
            Val::Point(p) => [p[0].v(), p[1].v()],
            v => { let z = crate::complex::of(&v); [z.0, z.1] }
        };
        if full {
            return one(k, f);
        }
        let all: Box<[P]> = (0..self.many).flat_map(|k| (0..self.fs.len()).map(move |f| (k, f))).map(|(k, f)| one(k, f)).collect();
        let v = all[n];
        known.insert(key, all);
        v
    }
}

/// what can be seen, and a little more
#[derive(Clone, Copy)]
struct Sight {
    sides: [f64; 4],
    /// in pixels
    size: P,
    unit: P,
    log: [bool; 2],
}

/// the steps of a curve, for each stretch of its elements that are made in the same way; they take the number of the element behind the place
pub struct Maker {
    plans: Vec<Arc<Plan>>,
    /// the first element of each
    from: Vec<usize>,
}
/// steps of a formula whose checks take milliseconds
pub const HEAVY: f64 = 10_000.0;
/// whether the flat form of a formula with integrals is good enough for a view, and those like it
pub struct Near {
    code: Rc<Code>,
    flat: crate::flat::Flat,
    view: [f64; 4],
    near: bool,
    /// looking takes so long that it would be felt while the paper moves
    heavy: bool,
}
impl Near {
    fn fits(&self, v: [f64; 4], moving: bool) -> bool {
        if moving && self.heavy {
            return true;
        }
        let (w, h) = (self.view[1] - self.view[0], self.view[3] - self.view[2]);
        (0.4..2.5).contains(&((v[1] - v[0]) / w)) && (v[0] - self.view[0]).abs() < w && (v[2] - self.view[2]).abs() < h
    }
}
/// the steps of an item for so many elements, and what they were made of
#[derive(Clone)]
pub struct Steps {
    pub maker: Arc<Maker>,
    pub many: usize,
    codes: Rc<[Rc<Code>]>,
    used: Rc<[u32]>,
    built: u64,
    degrees: bool,
}
impl Maker {
    pub fn plan(&self, k: usize) -> &Arc<Plan> {
        &self.plans[self.from.partition_point(|&f| f <= k).max(1) - 1]
    }
    fn of(&self, k: usize) -> &Plan {
        self.plan(k)
    }
}

/// a tile of an element
type At = (u32, i32, i32);
/// what is known of an area from the last time
#[derive(Default)]
pub struct Kept {
    of: Option<Maker>,
    turned: Vec<bool>,
    line_only: bool,
    grid: Grid,
    tiles: HashMap<At, Arc<Tile>>,
}
impl Kept {
    fn turn(&self, values: &mut [f64]) {
        if self.turned.contains(&true) {
            values.chunks_exact_mut(self.turned.len()).for_each(|v| v.iter_mut().zip(&self.turned).for_each(|(v, t)| if *t { *v = -*v }));
        }
    }
    /// None: it isn't done yet. `parts`: all values so far, and whether the time is over
    fn tile(&self, own: &[(usize, bool)], (k, x, y): At, mut parts: Option<(&mut Vec<f64>, &dyn Fn() -> bool)>) -> Option<Tile> {
        let plan = self.of.as_ref().unwrap().of(k as usize);
        let mut desk = plan.desk();
        let wide = plan.flat.outs.len();
        let (mut ks, mut both) = (vec![], vec![]);
        let mut values = |xs: &[f64], ys: &[f64], out: &mut Vec<f64>| {
            ks.resize(xs.len(), k as f64);
            if wide == own.len() {
                plan.all(&mut desk, &[xs, ys, &ks], out);
            } else {
                // complex numbers: real or nothing
                both.clear();
                plan.all(&mut desk, &[xs, ys, &ks], &mut both);
                for v in both.chunks_exact(wide) {
                    out.extend(own.iter().map(|&(at, two)| if !two || v[at + 1] == 0.0 { v[at] } else { f64::NAN }));
                }
            }
        };
        let (mut at, mut new, mut stopped, part) = (0, false, false, in_a_part(plan));
        let tile = tile(&mut |xs, ys, out| {
            match &mut parts {
                None => values(xs, ys, out),
                Some((said, late)) => for (xs, ys) in xs.chunks(part).zip(ys.chunks(part)) {
                    let many = xs.len() * own.len();
                    if at + many > said.len() {
                        // something new every time, or it would never end
                        stopped |= new && late();
                        if stopped {
                            out.extend(std::iter::repeat_n(f64::NAN, many));
                            continue;
                        }
                        new = true;
                        values(xs, ys, said);
                    }
                    out.extend_from_slice(&said[at..at + many]);
                    at += many;
                }
            }
            self.turn(out);
        }, &self.grid, [x, y], own.len(), self.line_only);
        (!stopped).then_some(tile)
    }
}
/// so many places are worked out without a look at the clock
fn in_a_part(p: &Plan) -> usize {
    if p.flat.work() > 1000.0 || p.flat.rough { crate::flat::WIDE / 8 } else { 2 * crate::flat::WIDE }
}

/// What has to be done for a curve, by whoever has the time: once the evaluator has answered what it `asks`, it needs nothing of the graph anymore.
pub enum Task {
    Ready(Arc<Vec<Drawn>>),
    Lines { maker: Option<Maker>, line: Line, many: usize, out: Vec<Drawn>, ask: Option<Ask>, said: Vec<P> },
    Planes { kept: Kept, own: Vec<(usize, bool)>, many: usize, all: Vec<At>, range: [i32; 4], missing: Vec<At>, open: bool, ask: Option<Ask>, said: Vec<f64>, size: Size },
}
/// triangles and places on lines: how many there are, how many there may be, and whether that wasn't enough
#[derive(Clone, Copy)]
pub struct Size {
    pub now: usize,
    pub most: usize,
    pub over: bool,
}
/// of all elements together: more has no room in the memory of a page
const MOST_PIECES: usize = if cfg!(target_arch = "wasm32") { 4_000_000 } else { 12_000_000 };
/// ... if they are only there for the mouse
pub const FOR_THE_MOUSE: usize = 100_000;
fn pieces(t: &Tile) -> usize {
    t.area.len() + t.lines.iter().map(|l| l.0.len()).sum::<usize>()
}
impl Task {
    /// only the evaluator can go on (`Graph::answer`)
    pub fn asks(&self) -> bool {
        match self { Task::Ready(_) => false, Task::Lines { ask, out, many, .. } => ask.is_some() && out.len() < *many, Task::Planes { ask, missing, .. } => ask.is_some() && !missing.is_empty() }
    }
    /// so many pieces and no more; `over`: that wasn't enough
    pub fn limit(&mut self, most: usize) {
        if let Task::Planes { size, .. } = self { size.most = most }
    }
    pub fn over(&self) -> bool {
        matches!(self, Task::Planes { size, .. } if size.over)
    }
    /// what it has read so far
    pub fn reads(&self) -> &[u32] {
        match self { Task::Lines { ask: Some(a), .. } | Task::Planes { ask: Some(a), .. } => &a.reads, _ => &[] }
    }
    /// how much there is still to do for what is done already, as far as that can be told
    pub fn rest(&self) -> Option<f64> {
        match self { Task::Planes { all, missing, .. } => Some(missing.len() as f64 / (all.len() - missing.len().min(all.len())) as f64), _ => None }
    }
    /// how many elements there will be
    pub fn many(&self) -> usize {
        match self { Task::Ready(d) => d.len(), Task::Lines { many, .. } | Task::Planes { many, .. } => *many }
    }
    /// Until then, or to the end: false if something is left. With other threads everything is done at once.
    pub fn go(&mut self, until: Option<web_time::Instant>) -> bool {
        let late = || until.is_some_and(|u| web_time::Instant::now() >= u);
        match self {
            Task::Ready(_) => true,
            Task::Lines { maker, line, many, out, said, .. } => {
                while let Some(maker) = maker.as_ref().filter(|_| out.len() < *many) {
                    let from = out.len();
                    if until.is_none() {
                        out.extend(crate::crew::all(*many - from, |k| line.of(maker.of(from + k), from + k)));
                    } else {
                        // one line may take long: what its formula has given is kept in order, and the next time the way goes on from there
                        let Some(d) = line.in_parts(maker.of(from), from, said, &late) else { break };
                        said.clear();
                        out.push(d);
                    }
                    if late() { break }
                }
                out.len() == *many
            }
            Task::Planes { kept, own, missing, said, size, .. } => {
                while kept.of.is_some() && !missing.is_empty() {
                    if size.now > size.most {
                        size.over = true;
                        missing.clear();
                        break;
                    }
                    if until.is_none() {
                        let some = missing.split_off(missing.len().saturating_sub(512));
                        let new = crate::crew::all(some.len(), |t| Arc::new(kept.tile(own, some[t], None).unwrap()));
                        size.now += new.iter().map(|t| pieces(t)).sum::<usize>();
                        kept.tiles.extend(some.into_iter().zip(new));
                        continue;
                    }
                    let at = *missing.last().unwrap();
                    let Some(t) = kept.tile(own, at, Some((said, &late))) else { break };
                    said.clear();
                    missing.pop();
                    size.now += pieces(&t);
                    kept.tiles.insert(at, Arc::new(t));
                    if late() { break }
                }
                missing.is_empty()
            }
        }
    }
    /// the tiles that are there already
    fn so_far(self) -> Option<Kept> {
        match self { Task::Planes { kept, .. } => Some(kept), Task::Lines { maker, .. } => maker.filter(|m| m.plans.iter().any(|p| p.keeps())).map(|m| Kept { of: Some(m), ..Kept::default() }), _ => None }
    }
    /// what came out
    pub fn done(self) -> (Arc<Vec<Drawn>>, Option<Kept>) {
        match self {
            Task::Ready(d) => (d, None),
            // what its formula has given is known the next time
            Task::Lines { out, maker, .. } => (Arc::new(out), maker.filter(|m| m.plans.iter().any(|p| p.keeps())).map(|m| Kept { of: Some(m), ..Kept::default() })),
            Task::Planes { mut kept, many, all, range, open, .. } => {
                let one = (all.len() / many.max(1)).max(1);
                let out = crate::crew::all(many, |k| {
                    let tiles: Vec<&Arc<Tile>> = all[k * one..(k + 1) * one].iter().filter_map(|t| kept.tiles.get(t)).collect();
                    Drawn { index: k as u32, lines: joined(tiles.iter().copied()), area: tiles.iter().flat_map(|t| &t.area).copied().collect(), open }
                });
                if kept.tiles.len() > all.len() * 3 + 200 {
                    // what is far out of sight is forgotten
                    let (w, h) = (range[2] - range[0], range[3] - range[1]);
                    kept.tiles.retain(|t, _| (t.0 as usize) < many && t.1 >= range[0] - w / 2 && t.1 < range[2] + w / 2 && t.2 >= range[1] - h / 2 && t.2 < range[3] + h / 2);
                }
                (Arc::new(out), Some(kept))
            }
        }
    }
}

/// where a line runs, and how closely it has to be followed
pub struct Line {
    shape: Shape,
    screen: Screen,
    /// x lies on an axis with equal steps for equal factors
    own: bool,
    turn: f64,
    from: f64,
    to: f64,
    steps: f64,
    whole: bool,
    how: Cmp,
}
impl Line {
    fn of(&self, plan: &Plan, k: usize) -> Drawn {
        let (work, wide) = (plan.flat.work(), plan.flat.outs.len());
        let mut desk = plan.desk();
        self.drawn(k, self.followed([plan.keeps(), plan.flat.rough], &mut |xs, out| {
            let ks = vec![k as f64; xs.len()];
            let mut values = vec![];
            if (xs.len() as f64) * work < 100_000.0 {
                plan.all(&mut desk, &[xs, &ks], &mut values);
            } else {
                let part = |n: usize| n * 4 * crate::flat::WIDE;
                let all = crate::crew::all(xs.len().div_ceil(part(1)), |n| {
                    let (a, b) = (part(n), part(n + 1).min(xs.len()));
                    let mut out = vec![];
                    plan.all(&mut plan.desk(), &[&xs[a..b], &ks[a..b]], &mut out);
                    out
                });
                all.into_iter().for_each(|a| values.extend(a));
            }
            out.extend(values.chunks_exact(wide).map(|v| [v[0], v.get(1).copied().unwrap_or(0.0)]));
        }))
    }
    /// None: it isn't done yet. `said`: all values so far
    fn in_parts(&self, plan: &Plan, k: usize, said: &mut Vec<P>, late: &dyn Fn() -> bool) -> Option<Drawn> {
        let part = in_a_part(plan);
        let (mut desk, wide) = (plan.desk(), plan.flat.outs.len());
        let (mut at, mut new, mut stopped, mut values) = (0, false, false, vec![]);
        let lines = self.followed([plan.keeps(), plan.flat.rough], &mut |xs, out| for xs in xs.chunks(part) {
            if at + xs.len() > said.len() {
                // something new every time, or it would never end
                stopped |= new && late();
                if stopped {
                    out.extend(xs.iter().map(|_| [f64::NAN; 2]));
                    continue;
                }
                new = true;
                values.clear();
                plan.all(&mut desk, &[xs, &[k as f64; 2 * crate::flat::WIDE][..xs.len()]], &mut values);
                said.extend(values.chunks_exact(wide).map(|v| [v[0], v.get(1).copied().unwrap_or(0.0)]));
            }
            out.extend(&said[at..at + xs.len()]);
            at += xs.len();
        });
        (!stopped).then(|| self.drawn(k, lines))
    }
    /// with the area on one side of it
    fn drawn(&self, k: usize, lines: Vec<Vec<P>>) -> Drawn {
        let mut d = Drawn { index: k as u32, lines, area: vec![], open: matches!(self.how, Cmp::Lt | Cmp::Gt) };
        if self.how == Cmp::Eq {
            return d;
        }
        // everything on one side, to the edge of the screen
        let [left, right, bottom, top] = self.screen.sides;
        let up = matches!(self.how, Cmp::Gt | Cmp::Ge);
        let axis = if self.shape == Shape::Up { 1 } else { 0 };
        let (low, high) = if axis == 1 { (bottom, top) } else { (left, right) };
        let more = (high - low) * 0.01;
        let (low, high) = if self.screen.log[axis] { (low * 0.9, high * 1.1) } else { (low - more, high + more) };
        let end = if up { high } else { low };
        for s in d.lines.iter().flat_map(|l| l.windows(2)) {
            let (mut a, mut b) = (s[0], s[1]);
            (a[axis], b[axis]) = (a[axis].clamp(low, high), b[axis].clamp(low, high));
            let (mut p, mut q) = (a, b);
            (p[axis], q[axis]) = (end, end);
            d.area.push([a, b, q]);
            d.area.push([a, q, p]);
        }
        d
    }
    /// `f`: the values for many x: a number or a point; a number's second part is nothing if it is real
    /// `fixed`: what is known of the last picture is worth using again, so the places lie still on the paper; `rough`: there are integrals in it
    fn followed(&self, [fixed, rough]: [bool; 2], f: &mut dyn FnMut(&[f64], &mut Vec<P>)) -> Vec<Vec<P>> {
        let log = self.screen.log;
        let mut to = self.to;
        let mut steps = self.steps;
        if self.shape == Shape::Polar && self.from == 0.0 && to == 12.0 * PI / self.turn {
            // once around is enough if it comes back to where it was
            let half = PI / self.turn;
            to = half_turns(half, |x| { let mut v = vec![]; f(&[x], &mut v); if v[0][1] == 0.0 { v[0][0] } else { f64::NAN } }) as f64 * half;
            steps = to * self.turn * 32.0;
        }
        if !(to >= self.from) || !self.from.is_finite() || !to.is_finite() {
            return vec![];
        }
        let (mut xs, mut vs) = (vec![], vec![]);
        let mut places = |at: &[f64], out: &mut Vec<Option<P>>| {
            xs.clear();
            vs.clear();
            xs.extend(at.iter().map(|&x| if self.own { power10(x) } else { x }));
            f(&xs, &mut vs);
            out.extend(xs.iter().zip(&vs).map(|(&x, &v)| {
                let n = if v[1] == 0.0 { v[0] } else { f64::NAN };
                let p = match self.shape {
                    Shape::Up => [x, n],
                    Shape::Across => [n, x],
                    Shape::Polar => { let x = x * self.turn; [n * x.cos(), n * x.sin()] }
                    _ => v,
                };
                (p[0].is_finite() && p[1].is_finite() && !(log[0] && p[0] <= 0.0) && !(log[1] && p[1] <= 0.0)).then_some(p)
            }));
        };
        let mut steps = steps.clamp(16.0, 20_000.0) as usize;
        let plain = matches!(self.shape, Shape::Up | Shape::Across);
        let axis = (self.shape == Shape::Across) as usize;
        // a power of two, from 2 to 4 pixels: its multiples are exact, and closer up the places of now are among those of then
        let mut one = (4.0 / self.screen.unit[axis]).log2().floor().exp2();
        if fixed && plain && one > 0.0 && (to - self.from) / one > 64.0 && self.from.abs().max(to.abs()) / one < 1e8 {
            let within = |one: f64, by: i64| ((self.from / one / by as f64).ceil() as i64..=(to / one / by as f64).floor() as i64).map(move |j| (j * by) as f64 * one);
            if hasty(&mut places, &within(one, 64).filter(|x| x + one <= to).collect::<Vec<_>>(), one, &self.screen) {
                one /= 16.0;
            }
            let mut at = vec![self.from];
            at.extend(within(one, 1).filter(|x| *x > self.from && *x < to));
            at.push(to);
            return follow(&mut places, at, &self.screen, self.whole, rough);
        }
        let one = (to - self.from) / steps as f64;
        if plain && hasty(&mut places, &(0..12).map(|k| self.from + one * (steps * (2 * k + 1) / 24) as f64).collect::<Vec<_>>(), one, &self.screen) {
            steps *= 13;
        }
        follow(&mut places, evenly(self.from, to, steps), &self.screen, self.whole, rough)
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
        let on = |v: f64, k: usize| if log[k] { log10(v) } else { v };
        let screen = Screen { sides: self.viewport, unit: [self.size.0 / (on(right, 0) - on(left, 0)), self.size.1 / (on(top, 1) - on(bottom, 1))], log };
        let mut out: Vec<P> = vec![];
        for e in ends.windows(2).filter(|e| e[1] > e[0]) {
            let steps = ((e[1] - e[0]) * screen.unit[0] / 3.0).clamp(4.0, 20_000.0) as usize;
            for piece in follow(&mut |xs, out| out.extend(xs.iter().map(|&x| Some([x, f(x)]).filter(|p| p[1].is_finite()))), evenly(e[0], e[1], steps), &screen, true, false) {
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
        [0, 1].map(|k| if self.log[k] { log10(b[k] / a[k]) } else { b[k] - a[k] } * self.unit[k])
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
/// `at`: some of the steps, by where they begin; `one`: how long a step is
fn hasty(f: Places, at: &[f64], one: f64, s: &Screen) -> bool {
    let at: Vec<f64> = at.iter().flat_map(|x| [0.0, 0.381, 0.823, 1.0].map(|part| x + one * part)).collect();
    let mut p = vec![];
    f(&at, &mut p);
    p.chunks(4).any(|p| {
        let [Some(a), Some(m), Some(n), Some(b)] = [p[0], p[1], p[2], p[3]] else { return false };
        let whole = s.way(a, b);
        let off = |p: P, part: f64| { let w = s.way(a, p); (w[0] - whole[0] * part).hypot(w[1] - whole[1] * part) };
        let long = whole[0].hypot(whole[1]);
        off(m, 0.381).max(off(n, 0.823)) > 4.0 + long
    })
}

/// where the line is for each of many x
type Places<'a> = &'a mut dyn FnMut(&[f64], &mut Vec<Option<P>>);

fn evenly(from: f64, to: f64, steps: usize) -> Vec<f64> {
    (0..=steps).map(|k| if k == steps { to } else { from + (to - from) * k as f64 / steps as f64 }).collect()
}
/// The pieces of a line: as many places as it takes to be right to a quarter of a pixel, broken where it jumps or isn't there; `whole`: also what
/// is out of sight. All parts are halved together, so that many places are asked for at once. `rough`: nothing is looked for in the middle of where
/// it isn't there: nowhere does an integral take as long.
fn follow(f: Places, at: Vec<f64>, s: &Screen, whole: bool, rough: bool) -> Vec<Vec<P>> {
    type Part = (f64, Option<P>, f64, Option<P>);
    let steps = at.len() - 1;
    let mut p = vec![];
    f(&at, &mut p);
    let there = |k: usize| p[k.saturating_sub(1)..(k + 3).min(steps + 1)].iter().any(|p| p.is_some());
    let mut parts: Vec<Part> = (0..steps).filter(|&k| !rough || there(k)).map(|k| (at[k], p[k], at[k + 1], p[k + 1])).collect();
    // a line of random numbers is never right: it ends all the same
    let mut left = 100_000;
    // the parts that are right, by where they begin
    let mut done: Vec<(f64, P, P)> = vec![];
    let (mut at, mut p) = (vec![], vec![]);
    for deep in 0.. {
        let mut open: Vec<Part> = vec![];
        for part in parts {
            match (part.1, part.3) {
                (None, None) if deep > 1 => {}
                (Some(p), Some(q)) if s.away(p, q) => if whole { done.push((part.0, p, q)) },
                (Some(p), Some(q)) if left == 0 => done.push((part.0, p, q)),
                (None, _) | (_, None) if left == 0 => {}
                _ => { left -= 1; open.push(part) }
            }
        }
        if open.is_empty() {
            break;
        }
        at.clear();
        p.clear();
        at.extend(open.iter().map(|o| (o.0 + o.2) / 2.0));
        f(&at, &mut p);
        parts = Vec::with_capacity(open.len() * 2);
        for ((a, b), (&x, &m)) in open.iter().map(|o| ((o.0, o.1), (o.2, o.3))).zip(at.iter().zip(&p)) {
            if let (Some(p), Some(q), Some(m)) = (a.1, b.1, m) {
                let (whole, half) = (s.way(p, q), s.way(p, m));
                let length = whole[0].hypot(whole[1]);
                let off = if length < 1e-9 { half[0].hypot(half[1]) } else { (whole[0] * half[1] - whole[1] * half[0]).abs() / length };
                let along = (whole[0] * half[0] + whole[1] * half[1]) / (length * length).max(1e-18);
                // on the line between them, and about in the middle: a step in the line has its middle at one end
                if off < 0.25 && (length < 1.0 || (0.2..0.8).contains(&along)) {
                    done.push((a.0, p, q));
                    continue;
                }
            }
            if deep >= 24 || x <= a.0 || x >= b.0 {
                // a jump, or the edge of where it is defined
                if let (Some(p), Some(q)) = (a.1, b.1) {
                    let w = s.way(p, q);
                    if w[0].hypot(w[1]) < 2.0 {
                        done.push((a.0, p, q));
                    }
                }
                continue;
            }
            parts.extend([(a.0, a.1, x, m), (x, m, b.0, b.1)]);
        }
    }
    done.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Vec<P>> = vec![];
    for (_, from, to) in done {
        // it goes on with the last piece if it begins where that ends
        match out.last_mut() {
            Some(l) if l[l.len() - 1] == from => l.push(to),
            _ => out.push(vec![from, to]),
        }
    }
    out
}
