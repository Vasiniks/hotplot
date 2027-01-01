//! The 3D calculator: which formula is a sheet, a curve or a body in space, the triangles, balls and rods they become, and the view of the box.
//! Everything here was measured on the real page (tools/space-paper.mjs).
use crate::curves::Maker;
use crate::graph::{Graph, Kind};
use crate::parse::{Ast, Cmp, Fun, Name, Op};
use crate::paper::Look;
use crate::code::Code;
use crate::solid::{Ball, Body, Corner, Eye, Ink, Rod, V};
use crate::value::{Thing, Ty, Val};
use serde_json::Value as Json;
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::rc::Rc;
use std::sync::Arc;
use web_time::Instant;

type P3 = [f64; 3];

/// how a formula lies in space
#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    /// one coordinate from the two others: its number, theirs
    Over(usize, [usize; 2]),
    /// z from r and theta
    Polar,
    /// r from theta and z
    Tube,
    /// rho from theta and phi
    Globe,
    /// a point from u and v
    Sheet,
    /// a point from t
    Path,
    /// an equation in x, y and z
    Equal,
    /// conditions on x, y and z: a body
    Inside(Vec<Cmp>),
    /// the same without a height: it goes through the whole box
    Pillar(Vec<Cmp>),
}
pub struct Drawn {
    pub form: Form,
    /// functions of the free variables
    parts: Vec<Name>,
}
impl Drawn {
    pub fn parts(&self) -> Vec<Name> {
        self.parts.clone()
    }
}

/// the settings of the page, and what is known of the items
pub struct Space {
    /// what the box shows: x from, to, y from, to, z from, to
    pub view: [f64; 6],
    /// three columns: away from the viewer, to the left, up; the rows are x, y and z
    pub turn: [f64; 9],
    pub bend: f64,
    pub shows: Shows,
    pub forms: HashMap<usize, Drawn>,
    /// what the page makes of each line (verdict.rs)
    pub verdicts: HashMap<usize, crate::verdict::Verdict>,
    /// colours that hang on the place (tint.rs)
    pub tints: HashMap<usize, crate::tint::Tint>,
    known: HashMap<usize, Known>,
    round: Round,
    /// milliseconds that are left for shapes in this picture, and whether one that was just made is coarse
    pub left: f64,
    coarse: bool,
    /// the view, the turning
    pub locked: [bool; 2],
    /// what the mouse holds (spin.rs), and how it turns by itself: radians in a second, about this axis
    pub grab: Option<crate::spin::Grab>,
    pub speed: f64,
    pub axis: P3,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shows {
    pub cube: bool,
    pub plane: bool,
    pub axes: bool,
    pub numbers: bool,
    pub letters: bool,
    pub light: bool,
}
struct Known {
    id: u64,
    body: Arc<Body>,
    used: Vec<u32>,
    built: u64,
    view: [f64; 6],
    /// what else the item says about its looks
    json: Json,
    /// a finer one that is being worked out: the functions, and a net for each element
    finer: Option<Finer>,
}
/// One round through the items. What takes long is spread over several pictures (`Graph::bodies`).
#[derive(Default)]
struct Round {
    /// what the last whole round gave, and the box it was for
    last: Option<([f64; 6], Vec<(u64, Arc<Body>)>)>,
    /// a round that isn't through: when the values were written, the box, how many items there are, the next one, and what the ones before it gave
    open: Option<(u64, [f64; 6], usize, usize, Vec<(u64, Arc<Body>)>)>,
    /// when one was overtaken by new values
    hurried: Option<Instant>,
    /// milliseconds the open round has taken so far, and the last whole one, and when that was through
    spent: f64,
    cost: f64,
    through: Option<Instant>,
    /// until when a value may be worked out, and that one wasn't done by then
    until: Option<Instant>,
    stopped: bool,
}
struct Finer {
    functions: Functions,
    nets: Vec<Net>,
}

/// the page's own view of a new graph
pub const TURN: [f64; 9] = [-0.5132799671593365, -0.8314696123025455, -0.21260752369181402, 0.7681777567114165, -0.555570233019602, 0.3181896451432086, -0.3826834323650898, 0.0, 0.9238795325112867];
/// half of the shorter side of the paper, in halves of the box
const ROOM: f64 = 1.475;
/// how near the eye comes at the most, in halves of the box, and how far away it is for a distortion of 1
const NEAREST: f64 = 4.0;
const FAR: f64 = 25.0;
/// A width or size of 1 is a radius of so much, in halves of the box
const UNIT: f64 = 0.01;
/// ... and what they are if nothing is said
const LINE: f64 = 1.0;
const POINT: f64 = 3.0;

impl Space {
    pub fn of(graph: &Json) -> Option<Space> {
        if graph["threeDMode"] != true && graph["product"] != "graphing-3d" {
            return None;
        }
        let side = |k: &str, or: f64| graph["viewport"][k].as_f64().filter(|v| v.is_finite()).unwrap_or(or);
        let mut view = [side("xmin", -5.0), side("xmax", 5.0), side("ymin", -5.0), side("ymax", 5.0), side("zmin", -5.0), side("zmax", 5.0)];
        for k in 0..3 {
            if !(view[2 * k + 1] > view[2 * k]) { (view[2 * k], view[2 * k + 1]) = (-5.0, 5.0) }
        }
        let turn = graph["worldRotation3D"].as_array().filter(|l| l.len() == 9 && l.iter().all(|v| v.is_number())).map_or(TURN, |l| std::array::from_fn(|k| l[k].as_f64().unwrap()));
        let on = |k: &str| graph[k] != false;
        Some(Space {
            view, turn,
            bend: graph["perspectiveDistortion"].as_f64().filter(|b| *b >= 0.0).unwrap_or(1.0),
            shows: Shows { cube: on("showBox3D"), plane: on("showPlane3D"), axes: on("showAxis3D"), numbers: on("showNumbers3D"), letters: on("showAxisLabels3D"), light: graph["disableLighting"] != true },
            forms: HashMap::new(), verdicts: HashMap::new(), tints: HashMap::new(), known: HashMap::new(), round: Round::default(), left: 0.0, coarse: false,
            locked: [graph["userLockedViewport"] == true, graph["userLockedRotation"] == true],
            grab: None,
            speed: graph["speed3D"].as_f64().filter(|s| s.is_finite()).unwrap_or(0.0),
            axis: graph["axis3D"].as_array().filter(|l| l.len() == 3).map_or([0.0, 0.0, 1.0], |l| std::array::from_fn(|k| l[k].as_f64().unwrap_or(0.0))),
        })
    }
    /// a place in the box, from -1 to 1 on each side
    pub fn place(&self, p: P3) -> P3 {
        [0, 1, 2].map(|k| 2.0 * (p[k] - self.view[2 * k]) / (self.view[2 * k + 1] - self.view[2 * k]) - 1.0)
    }
    /// halves of the box for one unit of each axis
    fn unit(&self) -> P3 {
        [0, 1, 2].map(|k| 2.0 / (self.view[2 * k + 1] - self.view[2 * k]))
    }
    /// how far the eye is from the middle, in halves of the box; None: infinitely far
    pub fn eye(&self) -> Option<f64> {
        (self.bend > 0.0).then(|| (FAR / self.bend).max(NEAREST))
    }
    /// to the right of the screen, up, towards the viewer
    pub fn sides(&self) -> [P3; 3] {
        let t = &self.turn;
        [[-t[1], -t[4], -t[7]], [t[2], t[5], t[8]], [-t[0], -t[3], -t[6]]]
    }
    /// pixels for half of the box, on paper of this size
    pub fn half(&self, size: (f64, f64)) -> f64 {
        size.0.min(size.1) / 2.0 / ROOM
    }
    pub fn look(&self, size: (f64, f64)) -> Eye {
        let half = self.half(size);
        let [right, up, near] = self.sides().map(|v| v.map(|x| x as f32));
        let away = self.eye();
        // what lies nearer than the eye or very far away isn't seen
        const DEEP: f64 = 1000.0;
        let front = away.map_or(DEEP, |d| (0.98 * d).min(DEEP));
        let scale = away.map_or(1.0, |d| 1.0 + DEEP / d) / (front + DEEP);
        let four = |v: [f32; 3], w: f64| [v[0], v[1], v[2], w as f32];
        Eye { right: four(right, half / (size.0 / 2.0)), up: four(up, half / (size.1 / 2.0)), near: four(near, away.map_or(0.0, |d| 1.0 / d)), range: [front as f32, scale as f32, self.shows.light as u32 as f32, half as f32],
            low: [self.view[0] as f32, self.view[2] as f32, self.view[4] as f32, self.shows.cube as u32 as f32], wide: [0, 1, 2, 2].map(|k| (self.view[2 * k + 1] - self.view[2 * k]) as f32), odd: [f32::NAN, f32::INFINITY, 0.0, 0.0] }
    }
    /// where a place in the box is on the paper, in pixels, and how near it is
    pub fn pixel(&self, p: P3, size: (f64, f64)) -> Option<([f64; 2], f64)> {
        let [r, u, n] = self.sides().map(|v| v[0] * p[0] + v[1] * p[1] + v[2] * p[2]);
        let w = 1.0 - self.eye().map_or(0.0, |d| n / d);
        let half = self.half(size);
        (w > 0.02).then(|| ([size.0 / 2.0 + r * half / w, size.1 / 2.0 - u * half / w], n))
    }
}

fn free(g: &Graph, a: &Ast) -> HashSet<Name> {
    g.free_names(a, &[]).into_iter().collect()
}

impl Graph {
    /// Which items are drawn in space. What has no height stays a curve or an area on the xy plane (curves.rs), unless it is to be extended.
    pub fn find_solids(&mut self) {
        if self.space.is_none() {
            return;
        }
        let [x, y, z, r, turn, rho, phi, u, v, t] = ["x", "y", "z", "r", "\\theta", "\\rho", "\\phi", "u", "v", "t"].map(|n| self.names.id(n));
        self.grow();
        self.connect();
        let xyz = [x, y, z];
        for i in 0..self.items.len() {
            if !matches!(self.items[i].kind, Kind::Formula | Kind::NotYet(_)) || self.items[i].start {
                continue;
            }
            let verdict = self.verdict(i);
            if let Some(v) = verdict {
                let off = !v.drawn;
                self.space.as_mut().unwrap().verdicts.insert(i, v);
                if off { continue }
            }
            let Some(d) = self.items[i].def else { continue };
            let (Some(ast), params) = (self.defs[d as usize].ast.clone(), self.defs[d as usize].params.clone()) else { continue };
            let higher = self.items[i].json["extendTo3D"] == true;
            let named = |a: &Ast, n: Name| matches!(a, Ast::Name(m) if *m == n);
            let minus = |a: &Ast, b: &Ast| Ast::Op(Op::Sub, Box::new(a.clone()), Box::new(b.clone()));
            // the coordinates of a round formula from x, y and z
            let round = |f: &HashSet<Name>, p: &[Name]| -> Vec<(Name, Ast)> {
                let [a, b, c] = [0, 1, 2].map(|k| Ast::Name(p[k]));
                let long = |a: &Ast, b: &Ast| Ast::Extra(crate::extra::find("hypot").unwrap(), vec![a.clone(), b.clone()]);
                let mut l: Vec<(Name, Ast)> = xyz.iter().zip(p).map(|(&n, &p)| (n, Ast::Name(p))).collect();
                if f.contains(&r) { l.push((r, long(&a, &b))) }
                if f.contains(&turn) { l.push((turn, Ast::Fn(Fun::Arctan, vec![b.clone(), a.clone()], 0))) }
                if f.contains(&rho) { l.push((rho, long(&long(&a, &b), &c))) }
                if f.contains(&phi) { l.push((phi, Ast::Fn(Fun::Arctan, vec![long(&a, &b), c.clone()], 0))) }
                l
            };
            let own: Vec<Name> = (0..3).map(|k| self.names.id(&format!("free variable {k} "))).collect();
            self.grow();
            let plain = |vars: &[Name]| -> Vec<(Name, Ast)> { vars.iter().zip(&own).map(|(&v, &o)| (v, Ast::Name(o))).collect() };
            // (form, how many variables, functions with what is put in for the names)
            type Found = (Form, usize, Vec<(Ast, Vec<(Name, Ast)>)>);
            let mut found: Option<Found> = None;
            // a coordinate alone on one side
            let solved = |g: &Graph, n: Name, b: &Ast| -> Option<Found> {
                let f = free(g, b);
                if f.contains(&n) { return None }
                let only = |all: &[Name]| f.iter().all(|n| all.contains(n) || !(xyz.contains(n) || [r, turn, rho, phi].contains(n)));
                if let Some(k) = xyz.iter().position(|&c| c == n) {
                    let by = [(k + 1) % 3, (k + 2) % 3];
                    let by = [by[0].min(by[1]), by[0].max(by[1])];
                    if only(&[xyz[by[0]], xyz[by[1]]]) {
                        return Some((Form::Over(k, by), 2, vec![(b.clone(), plain(&[xyz[by[0]], xyz[by[1]]]))]));
                    }
                    return (k == 2 && only(&[r, turn])).then(|| (Form::Polar, 2, vec![(b.clone(), plain(&[r, turn]))]));
                }
                if n == r && only(&[turn, z]) {
                    return Some((Form::Tube, 2, vec![(b.clone(), plain(&[turn, z]))]));
                }
                (n == rho && only(&[turn, phi])).then(|| (Form::Globe, 2, vec![(b.clone(), plain(&[turn, phi]))]))
            };
            match (&*ast, params) {
                (Ast::Compare(sides, how), None) => {
                    let f = free(self, &ast);
                    // (a name that has a value is no coordinate)
                    if !higher && ![z, rho, phi].iter().any(|n| f.contains(n)) {
                        continue;
                    }
                    if let ([a, b], [Cmp::Eq]) = (&sides[..], &how[..]) {
                        for (a, b) in [(a, b), (b, a)] {
                            for n in [z, x, y, r, rho] {
                                if found.is_none() && named(a, n) && f.contains(&n) { found = solved(self, n, b) }
                            }
                        }
                        if found.is_none() {
                            found = Some((Form::Equal, 3, vec![(minus(a, b), round(&f, &own))]));
                        }
                    } else {
                        let tall = [z, rho, phi].iter().any(|n| f.contains(n));
                        found = Some((if tall { Form::Inside(how.clone()) } else { Form::Pillar(how.clone()) }, 3, sides.windows(2).map(|s| (minus(&s[0], &s[1]), round(&f, &own))).collect()));
                    }
                }
                // f(x,y)=...
                (a, Some(p)) => {
                    let at: Option<Vec<usize>> = p.iter().map(|p| xyz.iter().position(|c| c == p)).collect();
                    if let Some([a0, a1]) = at.as_deref() {
                        let known = self.instance(d, &p, &[Ty::Num; 2], &[]);
                        if a0 != a1 && matches!(known, Ok((_, t)) if t.element() == Ty::Num) {
                            found = Some((Form::Over(3 - a0 - a1, [*a0.min(a1), *a0.max(a1)]), 2, vec![(a.clone(), plain(&[xyz[*a0.min(a1)], xyz[*a0.max(a1)]]))]));
                        }
                    }
                }
                (a, None) => {
                    let f = free(self, a);
                    // x+y is z=x+y
                    if self.names.list[d as usize].ends_with(' ') && f.contains(&x) && f.contains(&y) && self.space.as_ref().unwrap().verdicts.get(&i).is_some_and(|v| v.drawn) {
                        found = Some((Form::Over(2, [0, 1]), 2, vec![(a.clone(), plain(&[x, y]))]));
                    } else {
                        let vars: Vec<Name> = [u, v, t].into_iter().filter(|n| f.contains(n)).collect();
                        let sheet = vars.contains(&u) || vars.contains(&v);
                        if !vars.is_empty() && !(sheet && vars.contains(&t)) {
                            let vars = if sheet { vec![u, v] } else { vec![t] };
                            let kind = self.kind_with(&format!("solid item {i}"), a, &[], &vars).ok().map(|k| k.element());
                            if matches!(kind, Some(Ty::Point | Ty::Thing(Thing::Space))) {
                                let parts = ['x', 'y', 'z'].into_iter().map(|c| (if c == 'z' && kind == Some(Ty::Point) { Ast::Num(crate::num::ZERO) } else { Ast::Member(Box::new(a.clone()), c) }, plain(&vars))).collect();
                                found = Some((if sheet { Form::Sheet } else { Form::Path }, vars.len(), parts));
                            }
                        }
                    }
                }
            }
            let Some((form, many, bodies)) = found else { continue };
            let mut parts = vec![];
            for (k, (body, binds)) in bodies.into_iter().enumerate() {
                let n = self.names.id(&format!("item {} curve solid {k} ", self.items[i].id));
                self.grow();
                self.put(n, Some(own[..many].to_vec()), Ok(Ast::With(Box::new(body), binds)), i);
                parts.push(n);
            }
            self.items[i].kind = Kind::Formula;
            if let Some(s) = &mut self.space { s.forms.insert(i, Drawn { form, parts }); }
            if self.names.list[d as usize].ends_with(' ') {
                self.items[i].def = None;
                self.defs[d as usize].ast = None;
                self.defs[d as usize].item = usize::MAX;
            }
        }
    }

    /// the functions of a form in space
    pub fn solid_parts(&self, i: usize) -> Option<Vec<Name>> {
        self.space.as_ref()?.forms.get(&i).map(|d| d.parts.clone())
    }
    /// what an item puts into the box, worked out anew if something it reads has changed
    pub fn body(&mut self, i: usize) -> Option<(u64, Arc<Body>)> {
        if self.items[i].hidden || self.items[i].start || self.items[i].label_only {
            return None;
        }
        let known = self.space.as_mut()?.known.remove(&i);
        if let (Some(until), Some(k)) = (self.space.as_ref()?.round.until, &known) {
            // what it reads has to be there first
            if k.used.iter().any(|&d| (d as usize) < self.defs.len() && !self.fresh_until(d, until)) {
                let s = self.space.as_mut()?;
                s.round.stopped = true;
                s.known.insert(i, known?);
                return None;
            }
        }
        if let Some(mut k) = known.filter(|k| k.view == self.space.as_ref().unwrap().view && k.json == looks(&self.items[i].json)) {
            if !self.changed(&k.used, k.built) {
                self.finer(i, &mut k);
                let out = (k.id, k.body.clone());
                self.space.as_mut()?.known.insert(i, k);
                return (!out.1.is_empty()).then_some(out);
            }
        }
        let mut used = vec![];
        self.space.as_mut()?.coarse = false;
        let body = self.make_body(i, &mut used).unwrap_or_default();
        if self.space.as_ref()?.round.stopped { return None }
        let body = Arc::new(body);
        let finer = if self.space.as_ref()?.coarse { self.functions_in_space(i, &mut used).map(|f| Finer { nets: (0..f.many).map(|_| Net::new(FINE)).collect(), functions: f }) } else { None };
        used.sort_unstable();
        used.dedup();
        let id = number();
        let (built, json) = (self.now, looks(&self.items[i].json));
        let s = self.space.as_mut()?;
        s.known.insert(i, Known { id, body: body.clone(), used, built, view: s.view, json, finer });
        (!body.is_empty()).then_some((id, body))
    }

    /// What all items put into the box, for a window: after so many milliseconds the rest is left to the next picture, so that the page never stands still
    /// for all of them together. Until the round is through the box shows what it had before, or in a new graph what is there already. True: something is left.
    /// Values that change meanwhile (a slider that plays) would begin it again and again: then, and for a while after, everything is done at once, or if that
    /// takes very long, now and then.
    pub fn bodies(&mut self, most: f64) -> (Vec<(u64, Arc<Body>)>, bool) {
        let (start, now, n) = (Instant::now(), self.now, self.items.len());
        let Some(s) = &mut self.space else { return (vec![], false) };
        let view = s.view;
        let (mut at, mut out, mut whole) = (0, vec![], s.round.hurried.is_some_and(|t| t.elapsed().as_millis() < 300));
        match s.round.open.take() {
            Some((was, box_, many, next, done)) if (was, box_, many) == (now, view, n) => (at, out) = (next, done),
            Some(_) => {
                let (cost, rest) = (s.round.cost.max(s.round.spent), s.round.through.map_or(f64::MAX, |t| t.elapsed().as_secs_f64() * 1e3));
                s.round.spent = 0.0;
                if cost < 300.0 || rest > 4.0 * cost { (whole, s.round.hurried) = (true, Some(start)) } else { s.round.hurried = None; whole = false }
            }
            None => s.round.spent = 0.0,
        }
        // (shapes for another box can't be shown in this one)
        whole |= s.round.last.as_ref().is_some_and(|l| l.0 != view);
        let until = start + std::time::Duration::from_secs_f64(most.min(1e6) / 1e3);
        self.space.as_mut().unwrap().round.until = (!whole).then_some(until);
        while at < n {
            let one = self.body(at);
            let stopped = std::mem::take(&mut self.space.as_mut().unwrap().round.stopped);
            out.extend(one);
            at += !stopped as usize;
            if stopped || !whole && at < n && start.elapsed().as_secs_f64() * 1e3 > most {
                let round = &mut self.space.as_mut().unwrap().round;
                (round.until, round.spent) = (None, round.spent + start.elapsed().as_secs_f64() * 1e3);
                let shown = round.last.as_ref().map_or_else(|| out.clone(), |l| l.1.clone());
                round.open = Some((now, view, n, at, out));
                return (shown, true);
            }
        }
        let round = &mut self.space.as_mut().unwrap().round;
        (round.until, round.cost, round.through) = (None, round.spent + start.elapsed().as_secs_f64() * 1e3, Some(Instant::now()));
        if whole && start.elapsed().as_secs_f64() * 1e3 > most && round.hurried.is_some() { round.hurried = Some(Instant::now()) }
        round.last = Some((view, out.clone()));
        (out, false)
    }

    /// is a shape still coarse?
    pub fn coarse(&self) -> bool {
        self.space.as_ref().is_some_and(|s| s.known.iter().any(|(&i, k)| k.finer.is_some() && self.items.get(i).is_some_and(|e| !(e.hidden || e.start || e.label_only))))
    }
    /// some more of a fine shape, as long as there is time in this picture; once it is done it takes the place of the coarse one
    fn finer(&mut self, i: usize, known: &mut Known) {
        let Some(finer) = &mut known.finer else { return };
        let Some(Form::Pillar(how)) = self.space.as_ref().and_then(|s| s.forms.get(&i)).map(|d| d.form.clone()) else { return };
        let (start, left) = (Instant::now(), self.space.as_ref().unwrap().left);
        let mut time = || start.elapsed().as_secs_f64() * 1e3 < left;
        let (view, functions) = (known.view, &mut finer.functions);
        let mut done = true;
        for (k, net) in finer.nets.iter_mut().enumerate() {
            done = net.go_on(&mut |x, y| functions.conditions(self, k, &how, &view, [x, y, &vec![0.0; x.len()]]), &mut time);
            if !done { break }
        }
        if done {
            let ink = self.inks(i, &Look::of(&self.options));
            let mut out = Body { paint: known.body.paint.clone(), ..Default::default() };
            for (k, net) in finer.nets.iter().enumerate() { net.show(&mut out, ink(k)) }
            (known.id, known.body, known.finer) = (number(), Arc::new(out), None);
        }
        self.space.as_mut().unwrap().left -= start.elapsed().as_secs_f64() * 1e3;
    }

    fn make_body(&mut self, i: usize, used: &mut Vec<u32>) -> Option<Body> {
        for part in ["colorLatex", "lineWidth", "pointSize", "from", "to", "uFrom", "uTo", "vFrom", "vTo"] {
            used.extend(self.part(i, part));
        }
        let mut out = Body::default();
        let look = Look::of(&self.options);
        let ink = self.inks(i, &look);
        let sizes = |g: &mut Graph, part: &str, or: f64| { let v = g.part_value(i, part); move |k: usize| match &v { Some(Val::Nums(l)) => l.get(k).map_or(f64::NAN, |n| n.v()), Some(Val::Num(n)) => n.v(), _ => or } };
        let wide = sizes(self, "lineWidth", LINE);
        let large = sizes(self, "pointSize", POINT);
        let e = &self.items[i].json;
        let (lines, points) = (e["lines"] != false, e["points"] != false);
        let joined = e["lines"] == true;
        let s = self.space.as_ref()?;
        let (view, unit) = (s.view, s.unit());
        let place = |p: P3| -> P3 { [0, 1, 2].map(|k| 2.0 * (p[k] - view[2 * k]) / (view[2 * k + 1] - view[2 * k]) - 1.0) };
        if let Some(form) = s.forms.get(&i).map(|d| d.form.clone()) {
            // the switch for the lines hides sheets too
            if !lines {
                return None;
            }
            let mut f = self.functions_in_space(i, used)?;
            for k in 0..f.many {
                self.form(i, &form, &mut f, k, ink(k), wide(k), &mut out, used);
            }
            if form != Form::Path { out.paint = self.paint(i, used) }
            return Some(out);
        }
        if self.items[i].curve.is_some() {
            self.flat_curve(i, &ink, &wide, lines, &mut out, used);
            if out.rods.is_empty() && !out.triangles.is_empty() && !lines_only(self, i) { out.paint = self.paint(i, used) }
            return Some(out);
        }
        if self.items[i].kind != Kind::Formula {
            return None;
        }
        let d = self.items[i].def?;
        if self.defs[d as usize].params.is_some() {
            return None;
        }
        self.ready(d);
        used.push(d);
        let ty = self.defs[d as usize].ty;
        if !matches!(ty.element(), Ty::Point | Ty::Segment | Ty::Thing(Thing::Vector | Thing::Space | Thing::Stick | Thing::Arrow | Thing::Triangle | Thing::Globe)) {
            return None;
        }
        let until = self.space.as_ref()?.round.until;
        match until {
            Some(until) if !self.fresh_until(d, until) => {
                self.space.as_mut()?.round.stopped = true;
                return None;
            }
            Some(_) => {}
            None => self.fresh(d),
        }
        if self.defs[d as usize].failed.is_some() || self.defs[d as usize].error.is_some() {
            return None;
        }
        let v = self.defs[d as usize].val.clone();
        let many = if ty.is_list() { v.len() } else { 1 };
        if ty.element() == Ty::Thing(Thing::Globe) { out.paint = self.paint(i, used) }
        let mut last: Option<(usize, P3)> = None;
        for k in 0..many {
            let one = if ty.is_list() { v.at(k) } else { v.clone() };
            let n: Vec<f64> = match &one {
                // on the plane
                _ if matches!(ty.element(), Ty::Segment | Ty::Thing(Thing::Vector)) => crate::shapes::points(&one).iter().flat_map(|p| [p[0].v(), p[1].v(), 0.0]).collect(),
                Val::Point(p) => vec![p[0].v(), p[1].v(), 0.0],
                Val::Thing(d) => (0..size_of_solid(ty.element())).map(|j| d.fact(j).v()).collect(),
                _ => continue,
            };
            if !n.iter().all(|x| x.is_finite()) {
                continue;
            }
            let at = |j: usize| place([n[3 * j], n[3 * j + 1], n[3 * j + 2]]);
            match ty.element() {
                Ty::Segment | Ty::Thing(Thing::Stick) if lines => rod(&mut out, at(0), at(1), [wide(k) * UNIT; 2], ink(k)),
                Ty::Thing(Thing::Arrow | Thing::Vector) if lines => arrow(&mut out, at(0), at(1), wide(k), ink(k)),
                Ty::Thing(Thing::Triangle) if lines => {
                    let p = [at(0), at(1), at(2)];
                    let normal = single(cross(minus(p[1], p[0]), minus(p[2], p[0])));
                    let from = out.corners.len() as u32;
                    out.corners.extend(p.map(|p| Corner { at: single(p), normal, ink: ink(k) }));
                    out.triangles.extend([from, from + 1, from + 2]);
                }
                Ty::Thing(Thing::Globe) if lines && n[3] != 0.0 => out.balls.push(Ball { center: single(at(0)), size: single(unit.map(|u| u * n[3].abs())), ink: ink(k) }),
                Ty::Point | Ty::Thing(Thing::Space) => {
                    let p = at(0);
                    if let Some((_, q)) = last.filter(|l| joined && l.0 + 1 == k) {
                        rod(&mut out, q, p, [wide(k) * UNIT; 2], ink(k));
                    }
                    last = Some((k, p));
                    if points && large(k) > 0.0 {
                        out.balls.push(Ball { center: single(p), size: [(large(k) * UNIT) as f32; 3], ink: ink(k) });
                    }
                }
                _ => {}
            }
        }
        Some(out)
    }

    fn inks(&mut self, i: usize, look: &Look) -> impl Fn(usize) -> Ink {
        let byte = |c: [f32; 3]| { let [r, g, b] = c.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8); [r, g, b, 255] };
        let own = self.items[i].json["color"].as_str().and_then(|c| look.palette(c)).map_or([0, 0, 0, 255], |c| byte([c[0], c[1], c[2]]));
        let v = self.part_value(i, "colorLatex");
        let one = move |c: &crate::value::Color| byte([0, 1, 2].map(|k| (c[k].v() / 255.0) as f32));
        move |k| match &v {
            Some(Val::Color(c)) => one(c),
            Some(Val::Colors(l)) if !l.is_empty() => one(&l[k.min(l.len() - 1)]),
            _ => own,
        }
    }

    /// curves and areas without a height lie on the xy plane
    fn flat_curve(&mut self, i: usize, ink: &impl Fn(usize) -> Ink, wide: &impl Fn(usize) -> f64, lines: bool, out: &mut Body, used: &mut Vec<u32>) {
        let Some(s) = &self.space else { return };
        let v = s.view;
        // as if that part of the plane were the paper
        let before = (self.viewport, self.size, std::mem::replace(&mut self.live, false));
        (self.viewport, self.size) = ([v[0], v[1], v[2], v[3]], (600.0, 600.0));
        self.kept.remove(&i);
        let all = self.curves(i, used);
        self.kept.remove(&i);
        (self.viewport, self.size, self.live) = before;
        let Some(all) = all else { return };
        let s = self.space.as_ref().unwrap();
        let equation = self.items[i].curve.as_ref().is_some_and(|c| c.parts.iter().all(|p| p.1 == Cmp::Eq));
        for d in all.iter() {
            let k = d.index as usize;
            for t in &d.area {
                let from = out.corners.len() as u32;
                out.corners.extend(t.iter().map(|p| Corner { at: single(s.place([p[0], p[1], 0.0])), normal: [0.0, 0.0, 1.0], ink: ink(k) }));
                out.triangles.extend([from, from + 1, from + 2]);
            }
            if lines && equation {
                for l in &d.lines {
                    for piece in within(l, &v, if s.shows.cube { 2.0 * wide(k) * UNIT * (v[1] - v[0]).max(v[3] - v[2]) } else { 0.0 }) {
                        tube(out, &piece.iter().map(|p| s.place([p[0], p[1], 0.0])).collect::<Vec<_>>(), wide(k) * UNIT, ink(k));
                    }
                }
            }
        }
    }

    fn functions_in_space(&mut self, i: usize, used: &mut Vec<u32>) -> Option<Functions> {
        let parts = self.space.as_ref()?.forms.get(&i)?.parts.clone();
        let mut codes = vec![];
        let (mut many, mut vars) = (None, 0);
        let before = self.begin_reading();
        for n in parts {
            let params = self.defs[n as usize].params.clone().unwrap();
            vars = params.len();
            let made = self.instance(n, &params, &vec![Ty::Num; vars], &[]).ok().filter(|m| m.1.element() == Ty::Num);
            let Some((code, ty)) = made else { self.end_reading(before, used); return None };
            let code = self.codes[code as usize].clone();
            if ty.is_list() {
                let n = self.run_with(&code, &[0.0; 3][..vars]).len();
                many = Some(many.unwrap_or(usize::MAX).min(n));
            }
            codes.push((code, ty));
        }
        let many = many.unwrap_or(1);
        let maker = self.maker_in_space(&codes.iter().map(|c| c.0.clone()).collect::<Vec<_>>(), vars, many);
        self.end_reading(before, used);
        Some(Functions { codes, maker, many, vars })
    }

    #[allow(clippy::too_many_arguments)]
    fn form(&mut self, i: usize, form: &Form, f: &mut Functions, k: usize, ink: Ink, wide: f64, out: &mut Body, used: &mut Vec<u32>) {
        let s = self.space.as_ref().unwrap();
        let (view, cut) = (s.view, s.shows.cube);
        let turn = if self.degrees { PI / 180.0 } else { 1.0 };
        let limits = |g: &mut Graph, names: [&str; 2], or: [f64; 2]| [0, 1].map(|k| match g.part_value(i, names[k]) { Some(Val::Num(n)) if n.v().is_finite() => n.v(), _ => or[k] });
        let put = |p: P3| -> P3 { [0, 1, 2].map(|k| 2.0 * (p[k] - view[2 * k]) / (view[2 * k + 1] - view[2 * k]) - 1.0) };
        let whole = 2.0 * PI / turn;
        let before = self.begin_reading();
        match form {
            Form::Over(up, by) => {
                let sides = [view[2 * by[0]], view[2 * by[0] + 1], view[2 * by[1]], view[2 * by[1] + 1]];
                sheet(out, ink, false, sides, &mut |a, b| f.values(self, k, &[a, b]).chunks_exact(1).enumerate().map(|(n, c)| { let mut p = [0.0; 3]; (p[by[0]], p[by[1]], p[*up]) = (a[n], b[n], c[0]); put(p) }).collect());
            }
            Form::Polar => {
                let [from, to] = limits(self, ["from", "to"], [0.0, whole]);
                // as far as the farthest side, no farther than the corners
                let reach = [0, 1, 2, 3].map(|k| view[k].abs()).into_iter().fold(0.0, f64::max);
                let [near, far] = limits(self, ["uFrom", "uTo"], [0.0, reach]);
                sheet(out, ink, false, [near, far, from, to], &mut |r, a| f.values(self, k, &[r, a]).iter().enumerate().map(|(n, z)| { let (s, c) = (a[n] * turn).sin_cos(); put([r[n] * c, r[n] * s, *z]) }).collect());
            }
            Form::Tube => {
                let [from, to] = limits(self, ["from", "to"], [0.0, whole]);
                sheet(out, ink, false, [from, to, view[4], view[5]], &mut |a, z| f.values(self, k, &[a, z]).iter().enumerate().map(|(n, r)| { let (s, c) = (a[n] * turn).sin_cos(); put([r * c, r * s, z[n]]) }).collect());
            }
            Form::Globe => {
                let [from, to] = limits(self, ["from", "to"], [0.0, whole]);
                let [low, high] = limits(self, ["vFrom", "vTo"], [0.0, whole / 2.0]);
                sheet(out, ink, false, [from, to, low, high], &mut |a, b| f.values(self, k, &[a, b]).iter().enumerate().map(|(n, r)| { let ((s, c), (sp, cp)) = ((a[n] * turn).sin_cos(), (b[n] * turn).sin_cos()); put([r * c * sp, r * s * sp, r * cp]) }).collect());
            }
            Form::Sheet => {
                let [a, b] = limits(self, ["uFrom", "uTo"], [0.0, 1.0]);
                let [c, d] = limits(self, ["vFrom", "vTo"], [0.0, 1.0]);
                sheet(out, ink, true, [a, b, c, d], &mut |u, v| f.values(self, k, &[u, v]).chunks_exact(3).map(|p| put([p[0], p[1], p[2]])).collect());
            }
            Form::Path => {
                let [a, b] = limits(self, ["from", "to"], [0.0, 1.0]);
                for piece in path([a, b], &mut |t| f.values(self, k, &[t]).chunks_exact(3).map(|p| put([p[0], p[1], p[2]])).collect()) {
                    tube(out, &piece, wide * UNIT, ink);
                }
            }
            Form::Pillar(how) => {
                let start = Instant::now();
                let (patient, left) = (!self.live, self.space.as_ref().unwrap().left);
                let mut net = Net::new(if patient { FINE } else { FINE / 8 });
                let mut of = |x: &[f64], y: &[f64]| f.conditions(self, k, how, &view, [x, y, &vec![0.0; x.len()]]);
                net.go_on(&mut of, &mut || true);
                // a window gets a coarse one first, if the fine one takes too long (`finer`)
                let took = start.elapsed().as_secs_f64() * 1e3;
                if !patient && took * 64.0 < left {
                    net = Net::new(FINE);
                    net.go_on(&mut of, &mut || true);
                }
                net.show(out, ink);
                let s = self.space.as_mut().unwrap();
                s.left -= start.elapsed().as_secs_f64() * 1e3;
                s.coarse |= net.n < FINE;
            }
            Form::Equal | Form::Inside(_) => {
                let how: &[Cmp] = if let Form::Inside(how) = form { how } else { &[Cmp::Eq] };
                let mut inside = |x: &[f64], y: &[f64], z: &[f64]| f.conditions(self, k, how, &view, [x, y, z]);
                // (one that ends at the box is worked out inside of it; an ellipsoid is known by its equation, and whole)
                if let (Form::Equal, false, Some((middle, radii))) = (form, cut, ellipsoid(&view, &mut inside)) {
                    sheet(out, ink, false, [0.0, 2.0 * PI, 0.0, PI], &mut |u, v| u.iter().zip(v).map(|(u, v)| put([middle[0] + radii[0] * v.sin() * u.cos(), middle[1] + radii[1] * v.sin() * u.sin(), middle[2] + radii[2] * v.cos()])).collect());
                } else { surface(out, ink, matches!(form, Form::Inside(_)), &mut inside) }
            }
        }
        self.end_reading(before, used);
    }
}

/// a curve that covers no area
fn lines_only(g: &Graph, i: usize) -> bool {
    g.items[i].curve.as_ref().is_some_and(|c| c.parts.iter().all(|p| p.1 == Cmp::Eq))
}
/// one that nothing else in space has
pub fn number() -> u64 {
    static NUMBER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}
/// what an item says about its looks besides its formulas
fn looks(e: &Json) -> Json {
    ["color", "lines", "points", "hidden"].iter().map(|k| e[*k].clone()).collect()
}
/// how many numbers such a thing is made of
pub fn size_of_solid(ty: Ty) -> usize {
    match ty { Ty::Thing(Thing::Space) => 3, Ty::Thing(Thing::Globe) => 4, Ty::Thing(Thing::Stick | Thing::Arrow) => 6, Ty::Thing(Thing::Triangle) => 9, _ => 0 }
}

/// functions of up to three variables, as steps for many places at once, or for the evaluator
struct Functions {
    codes: Vec<(Rc<Code>, Ty)>,
    maker: Option<Maker>,
    many: usize,
    vars: usize,
}
impl Functions {
    /// at places in halves of the box: of several conditions the one that is furthest from being met, above zero if it is
    fn conditions(&mut self, g: &mut Graph, k: usize, how: &[Cmp], view: &[f64; 6], at: [&[f64]; 3]) -> Vec<f64> {
        let back = |p: f64, k: usize| view[2 * k] + (p + 1.0) / 2.0 * (view[2 * k + 1] - view[2 * k]);
        let at = [0, 1, 2].map(|k| at[k].iter().map(|&p| back(p, k)).collect::<Vec<f64>>());
        let sign = |c: &Cmp| if matches!(c, Cmp::Lt | Cmp::Le) { -1.0 } else { 1.0 };
        self.values(g, k, &[&at[0], &at[1], &at[2]]).chunks_exact(how.len()).map(|c| c.iter().zip(how).fold(f64::INFINITY, |a, (b, s)| if b.is_nan() || a.is_nan() { f64::NAN } else { a.min(b * sign(s)) })).collect()
    }
    /// of element k: the values of all functions at the first place, at the second ...
    fn values(&mut self, g: &mut Graph, k: usize, at: &[&[f64]]) -> Vec<f64> {
        let n = at[0].len();
        let mut out = Vec::with_capacity(n * self.codes.len());
        if let Some(m) = &self.maker {
            let plan = m.plan(k);
            let ks = vec![k as f64; n];
            let mut all = at.to_vec();
            all.push(&ks);
            plan.all(&mut plan.desk(), &all, &mut out);
            return out;
        }
        for p in 0..n {
            let args: Vec<f64> = at.iter().map(|a| a[p]).collect();
            for (code, ty) in &self.codes {
                let v = g.run_with(code, &args[..self.vars]);
                out.push(if ty.is_list() { v.at(k) } else { v }.num().v());
            }
        }
        out
    }
}

// ---------------------------------------------------------------- shapes

fn single(p: P3) -> V {
    p.map(|x| x as f32)
}
fn minus(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn long(a: P3) -> f64 {
    dot(a, a).sqrt()
}
fn times(a: P3, k: f64) -> P3 {
    a.map(|x| x * k)
}
fn plus(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn rod(out: &mut Body, a: P3, b: P3, radii: [f64; 2], ink: Ink) {
    if radii.iter().any(|r| *r > 0.0) && a != b {
        out.rods.push(Rod { from: single(a), to: single(b), radii: radii.map(|r| r as f32), ink });
    }
}
/// a line with a head; one that is shorter than its head is only that
fn arrow(out: &mut Body, a: P3, b: P3, wide: f64, ink: Ink) {
    let way = minus(b, a);
    let (all, r) = (long(way), wide * UNIT);
    if !(all > 0.0) || !(r > 0.0) {
        return;
    }
    let head = (r * 6.0).min(all);
    let neck = minus(b, times(way, head / all));
    rod(out, a, neck, [r; 2], ink);
    rod(out, neck, b, [r * 1.97 * head / (r * 6.0), 0.0], ink);
}

/// a line that is round, also where it turns; its ends are flat
fn tube(out: &mut Body, line: &[P3], r: f64, ink: Ink) {
    const ROUND: usize = 16;
    let mut p: Vec<P3> = vec![];
    for q in line {
        if p.last().is_none_or(|l| long(minus(*q, *l)) > 1e-6) { p.push(*q) }
    }
    if !(r > 0.0) || p.is_empty() {
        return;
    }
    let closed = p.len() > 3 && long(minus(p[0], p[p.len() - 1])) < 2e-3;
    if !closed {
    }
    if p.len() < 2 {
        return;
    }
    let n = p.len();
    let one = |a: P3| { let l = long(a); if l > 0.0 { times(a, 1.0 / l) } else { a } };
    let ways: Vec<P3> = (0..n).map(|k| {
        let (a, b) = if closed && (k == 0 || k == n - 1) { (p[n - 2], p[1]) } else { (p[k.saturating_sub(1)], p[(k + 1).min(n - 1)]) };
        one(plus(one(minus(p[k], a)), one(minus(b, p[k]))))
    }).collect();
    let mut aside = one(cross(ways[0], if ways[0][2].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] }));
    let from = out.corners.len() as u32;
    let mut ends = vec![];
    for k in 0..n {
        // carried along without turning round the line
        aside = one(minus(aside, times(ways[k], dot(aside, ways[k]))));
        let up = cross(ways[k], aside);
        if !closed && (k == 0 || k == n - 1) { ends.push((p[k], aside, up, ways[k])) }
        for j in 0..=ROUND {
            let (s, c) = (2.0 * PI * j as f64 / ROUND as f64).sin_cos();
            let o = plus(times(aside, c), times(up, s));
            out.corners.push(Corner { at: single(plus(p[k], times(o, r))), normal: single(o), ink });
            if k + 1 < n && j < ROUND {
                let a = from + (k * (ROUND + 1) + j) as u32;
                let b = a + ROUND as u32 + 1;
                out.triangles.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
    for (p, aside, up, way) in ends {
        let from = out.corners.len() as u32;
        out.corners.extend((0..ROUND).map(|j| { let (s, c) = (2.0 * PI * j as f64 / ROUND as f64).sin_cos(); Corner { at: single(plus(p, times(plus(times(aside, c), times(up, s)), r))), normal: single(way), ink } }));
        for k in 2..ROUND as u32 { out.triangles.extend([from, from + k - 1, from + k]) }
    }
}

/// the pieces of a line that lie in the box
fn within(l: &[[f64; 2]], v: &[f64; 6], past: f64) -> Vec<Vec<[f64; 2]>> {
    let mut out: Vec<Vec<[f64; 2]>> = vec![];
    let mut open = false;
    for w in l.windows(2) {
        let ([ax, ay], [bx, by_]) = (w[0], w[1]);
        let (mut from, mut to) = (0.0f64, 1.0f64);
        for (a, b, low, high) in [(ax, bx, v[0], v[1]), (ay, by_, v[2], v[3])] {
            let d = b - a;
            if d == 0.0 {
                if a < low || a > high { to = -1.0 }
                continue;
            }
            let (p, q) = ((low - a) / d, (high - a) / d);
            (from, to) = (from.max(p.min(q)), to.min(p.max(q)));
        }
        if !(from < to) {
            open = false;
            continue;
        }
        // it goes on a little past the box: the card cuts it there
        let more = |t: f64, by: f64| if t > 0.0 && t < 1.0 { t + by * past / (bx - ax).hypot(by_ - ay).max(1e-300) } else { t };
        let at = |t: f64| [ax + (bx - ax) * t, ay + (by_ - ay) * t];
        if !open || from > 0.0 { out.push(vec![at(more(from, -1.0))]) }
        out.last_mut().unwrap().push(at(more(to, 1.0)));
        open = to >= 1.0;
    }
    out
}

/// A curve given by a number: more places where it bends, none where it isn't defined, apart where it jumps.
fn path([from, to]: [f64; 2], f: &mut dyn FnMut(&[f64]) -> Vec<P3>) -> Vec<Vec<P3>> {
    if !(to >= from) {
        return vec![];
    }
    const FIRST: usize = 400;
    let mut t: Vec<f64> = (0..=FIRST).map(|k| from + (to - from) * k as f64 / FIRST as f64).collect();
    let mut p = f(&t);
    let good = |p: &P3| p.iter().all(|x| x.is_finite());
    let bends = |a: P3, b: P3, c: P3| { let (u, v) = (minus(b, a), minus(c, b)); let l = long(u) * long(v); l > 1e-12 && dot(u, v) < 0.998 * l && long(u).max(long(v)) > 2e-3 };
    for _ in 0..8 {
        let n = t.len();
        let mut cut = vec![false; n];
        for k in 0..n - 1 {
            cut[k] = good(&p[k]) != good(&p[k + 1]) || good(&p[k]) && good(&p[k + 1]) && (long(minus(p[k], p[k + 1])) > 0.08 || k > 0 && good(&p[k - 1]) && bends(p[k - 1], p[k], p[k + 1]) || k + 2 < n && good(&p[k + 2]) && bends(p[k], p[k + 1], p[k + 2]));
        }
        let new: Vec<f64> = (0..n - 1).filter(|&k| cut[k]).map(|k| (t[k] + t[k + 1]) / 2.0).collect();
        if new.is_empty() || n + new.len() > 20_000 {
            break;
        }
        let mut all = f(&new).into_iter().zip(new);
        let (old_t, old_p) = (std::mem::take(&mut t), std::mem::take(&mut p));
        for (k, (a, b)) in old_t.into_iter().zip(old_p).enumerate() {
            t.push(a);
            p.push(b);
            if cut[k] { let (q, s) = all.next().unwrap(); t.push(s); p.push(q) }
        }
    }
    let mut out: Vec<Vec<P3>> = vec![];
    let mut last: Option<(P3, f64)> = None;
    let step = (to - from) / FIRST as f64;
    for (q, t) in p.into_iter().zip(t) {
        if !good(&q) {
            last = None;
            continue;
        }
        // still far apart after all that: a jump
        if last.is_none_or(|(l, s)| long(minus(q, l)) > 0.06 && t - s < step / 200.0) { out.push(vec![]) }
        out.last_mut().unwrap().push(q);
        last = Some((q, t));
    }
    out
}

/// Is it nothing but squares of x, y and z, all with the same sign, and what is linear in them? The middle and the radii of that ellipsoid.
/// (f takes places in halves of the box)
fn ellipsoid(view: &[f64; 6], f: &mut dyn FnMut(&[f64], &[f64], &[f64]) -> Vec<f64>) -> Option<(P3, P3)> {
    let axis = |k: usize, by: f64| { let mut p = [0.0; 3]; p[k] = by; p };
    let mut at = vec![[0.0; 3]];
    at.extend((0..3).flat_map(|k| [axis(k, 1.0), axis(k, -1.0)]));
    at.extend([[0.7, -0.4, 0.3], [-0.9, 0.8, 0.5], [0.2, 0.6, -0.8], [-0.3, -0.7, -0.6], [2.0, 3.0, -1.5]]);
    let of = |k: usize| at.iter().map(|p| p[k]).collect::<Vec<_>>();
    let v = f(&of(0), &of(1), &of(2));
    let (squares, linear): (Vec<f64>, Vec<f64>) = (0..3).map(|k| ((v[1 + 2 * k] + v[2 + 2 * k]) / 2.0 - v[0], (v[1 + 2 * k] - v[2 + 2 * k]) / 2.0)).unzip();
    let most = v.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    let said = |p: &P3| v[0] + (0..3).map(|k| (squares[k] * p[k] + linear[k]) * p[k]).sum::<f64>();
    let same = squares.iter().all(|s| s * squares[0] > 0.0) && at.iter().zip(&v).all(|(p, v)| (said(p) - v).abs() <= 1e-9 * most);
    let level = (0..3).map(|k| linear[k] * linear[k] / (4.0 * squares[k])).sum::<f64>() - v[0];
    if !same || level * squares[0] <= 0.0 {
        return None;
    }
    let wide = [0, 1, 2].map(|k| (view[2 * k + 1] - view[2 * k]) / 2.0);
    Some(([0, 1, 2].map(|k| view[2 * k] + wide[k] * (1.0 - linear[k] / (2.0 * squares[k]))), [0, 1, 2].map(|k| wide[k] * (level / squares[k]).sqrt())))
}

/// A sheet over two numbers, each between its ends: squares that are cut into smaller ones along the edges of where it is defined and where it jumps.
fn sheet(out: &mut Body, ink: Ink, named: bool, [a, b, c, d]: [f64; 4], f: &mut dyn FnMut(&[f64], &[f64]) -> Vec<P3>) {
    if !(b > a) || !(d > c) || ![a, b, c, d].iter().all(|x| x.is_finite()) {
        return;
    }
    const DEEP: u32 = 4;
    // is it flat everywhere? Then two triangles do.
    let odd: Vec<(f64, f64)> = (0..13 * 11).map(|k| ((k % 13) as f64 / 12.0, (k / 13) as f64 / 10.0)).map(|(u, v)| (u + 0.031 * (17.0 * v).sin() * u * (1.0 - u) * 4.0, v + 0.027 * (23.0 * u).sin() * v * (1.0 - v) * 4.0)).collect();
    let probe = f(&odd.iter().map(|p| a + (b - a) * p.0).collect::<Vec<_>>(), &odd.iter().map(|p| c + (d - c) * p.1).collect::<Vec<_>>());
    let (p0, pu, pv) = (probe[0], probe[12], probe[13 * 10]);
    let flat = probe.iter().zip(&odd).all(|(p, (u, v))| (0..3).all(|k| (p[k] - (p0[k] + (pu[k] - p0[k]) * u + (pv[k] - p0[k]) * v)).abs() < 1e-9));
    let first: u32 = if flat { 1 } else { 128 };
    let fine = first << DEEP;
    let at = |i: u32, j: u32| (a + (b - a) * i as f64 / fine as f64, c + (d - c) * j as f64 / fine as f64);
    let mut known: HashMap<(u32, u32), u32> = HashMap::new();
    // place, how it goes on along both numbers
    let mut all: Vec<(P3, P3, P3)> = vec![];
    let (hu, hv) = ((b - a) * 1e-5, (d - c) * 1e-5);
    let good = |p: &P3| p.iter().all(|x| x.is_finite() && x.abs() < 1e4);
    let mut cells: Vec<(u32, u32, u32)> = (0..first).flat_map(|j| (0..first).map(move |i| (i << DEEP, j << DEEP, 1 << DEEP))).collect();
    let mut whole: Vec<[u32; 4]> = vec![];
    // the smallest squares across an edge of where it is defined
    let mut parted: Vec<(u32, u32)> = vec![];
    while !cells.is_empty() {
        let mut new: Vec<(u32, u32)> = vec![];
        for &(i, j, w) in &cells {
            for q in [(i, j), (i + w, j), (i, j + w), (i + w, j + w)] {
                known.entry(q).or_insert_with(|| { new.push(q); (all.len() + new.len() - 1) as u32 });
            }
        }
        if all.len() + new.len() > 400_000 {
            break;
        }
        let (mut us, mut vs) = (Vec::with_capacity(new.len() * 3), Vec::with_capacity(new.len() * 3));
        for &(i, j) in &new {
            let (u, v) = at(i, j);
            // towards the middle, so that the ends are never left
            let (su, sv) = (if i * 2 > fine { -hu } else { hu }, if j * 2 > fine { -hv } else { hv });
            us.extend([u, u + su, u]);
            vs.extend([v, v, v + sv]);
        }
        let got = f(&us, &vs);
        for (q, (i, j)) in got.chunks_exact(3).zip(&new) {
            let (su, sv) = (if i * 2 > fine { -1.0 } else { 1.0 }, if j * 2 > fine { -1.0 } else { 1.0 });
            all.push((q[0], times(minus(q[1], q[0]), su / 1e-5), times(minus(q[2], q[0]), sv / 1e-5)));
        }
        let mut next = vec![];
        for (i, j, w) in cells {
            let q = [(i, j), (i + w, j), (i, j + w), (i + w, j + w)].map(|q| known[&q]);
            let there = q.map(|n| good(&all[n as usize].0));
            let part = w as f64 / fine as f64;
            // a step that is longer than the slopes at both ends allow, or goes the other way
            let jumps = |a: u32, b: u32, along: bool| {
                let (p, q) = (&all[a as usize], &all[b as usize]);
                let way = minus(q.0, p.0);
                let (s, t) = if along { (p.1, q.1) } else { (p.2, q.2) };
                let l = long(way);
                let steep = |x: P3| if x.iter().all(|x| x.is_finite()) { long(x) * part } else { f64::INFINITY };
                l > 0.004 && (l > 4.0 * steep(s).min(steep(t)) + 0.002 || l > 0.1 && dot(way, s) < 0.0 && dot(way, t) < 0.0)
            };
            let broken = there.iter().all(|t| *t) && (jumps(q[0], q[1], true) || jumps(q[2], q[3], true) || jumps(q[0], q[2], false) || jumps(q[1], q[3], false));
            if there.iter().all(|t| *t) && !broken {
                whole.push(q);
            } else if w > 1 && there.iter().any(|t| *t) {
                let h = w / 2;
                next.extend([(i, j, h), (i + h, j, h), (i, j + h, h), (i + h, j + h, h)]);
            } else if !broken && there.iter().any(|t| *t) {
                parted.push((i, j));
            }
        }
        cells = next;
    }
    // Between a corner that is there and one that isn't: closer and closer to the edge.
    let mut edges: HashMap<(u32, u32), usize> = HashMap::new();
    let mut ways: Vec<([f64; 2], [f64; 2], P3, u32)> = vec![];
    let mut pieces: Vec<Vec<(bool, u32)>> = vec![];
    for (i, j) in parted {
        let ring = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|q| (q, known[&q]));
        let is = ring.map(|r| good(&all[r.1 as usize].0));
        let mut piece = vec![];
        for k in 0..4 {
            let n = (k + 1) % 4;
            if is[k] { piece.push((true, ring[k].1)) }
            if is[k] != is[n] {
                let (g, b) = if is[k] { (ring[k], ring[n]) } else { (ring[n], ring[k]) };
                let e = *edges.entry((g.1, b.1)).or_insert_with(|| { let (p, q) = (at(g.0.0, g.0.1), at(b.0.0, b.0.1)); ways.push(([p.0, p.1], [q.0, q.1], all[g.1 as usize].0, g.1)); ways.len() - 1 });
                piece.push((false, e as u32));
            }
        }
        pieces.push(piece);
    }
    if !ways.is_empty() {
        for _ in 0..16 {
            let middle: Vec<[f64; 2]> = ways.iter().map(|w| [(w.0[0] + w.1[0]) / 2.0, (w.0[1] + w.1[1]) / 2.0]).collect();
            let got = f(&middle.iter().map(|m| m[0]).collect::<Vec<_>>(), &middle.iter().map(|m| m[1]).collect::<Vec<_>>());
            for ((w, m), p) in ways.iter_mut().zip(middle).zip(got) {
                if good(&p) { (w.0, w.2) = (m, p) } else { w.1 = m }
            }
        }
    }
    let first_edge = all.len() as u32;
    // it lies there as it does at the corner beside it
    all.extend(ways.iter().map(|w| { let c = &all[w.3 as usize]; (w.2, c.1, c.2) }).collect::<Vec<_>>());
    let pieces: Vec<Vec<u32>> = pieces.into_iter().map(|p| p.into_iter().map(|(corner, n)| if corner { n } else { first_edge + n }).collect()).collect();
    // At a pole one of the slopes is nothing: what is beside it says how the sheet lies.
    let normal = |q: &(P3, P3, P3)| cross(q.1, q.2);
    let lost: Vec<((u32, u32), u32)> = known.iter().filter(|(_, n)| all.get(**n as usize).is_some_and(|q| { let c = long(normal(q)); good(&q.0) && !(c > 1e-7 * (long(q.1).powi(2) + long(q.2).powi(2)) && c.is_finite() && c > 0.0) })).map(|(q, n)| (*q, *n)).collect();
    if !lost.is_empty() {
        let (mut us, mut vs) = (vec![], vec![]);
        for ((i, j), _) in &lost {
            let (u, v) = at(*i, *j);
            let (su, sv) = (if i * 2 > fine { -1.0 } else { 1.0 }, if j * 2 > fine { -1.0 } else { 1.0 });
            let (u, v) = (u + su * (b - a) * 1e-3, v + sv * (d - c) * 1e-3);
            us.extend([u, u + hu * su, u]);
            vs.extend([v, v, v + hv * sv]);
        }
        for (q, ((i, j), n)) in f(&us, &vs).chunks_exact(3).zip(&lost) {
            let (su, sv) = (if i * 2 > fine { -1.0 } else { 1.0 }, if j * 2 > fine { -1.0 } else { 1.0 });
            let one = &mut all[*n as usize];
            (one.1, one.2) = (times(minus(q[1], q[0]), su / 1e-5), times(minus(q[2], q[0]), sv / 1e-5));
        }
    }
    let mut spots = vec![[0.0f32; 3]; if named { all.len() } else { 0 }];
    if named {
        for (&(i, j), &n) in &known { let p = at(i, j); if let Some(s) = spots.get_mut(n as usize) { *s = [p.0 as f32, p.1 as f32, 0.0] } }
        for (k, w) in ways.iter().enumerate() { spots[first_edge as usize + k] = [w.0[0] as f32, w.0[1] as f32, 0.0] }
    }
    let mut place = vec![u32::MAX; all.len()];
    let from = out.triangles.len();
    let mut lost = vec![];
    let mut corner = |o: u32, out: &mut Body| {
        let o = o as usize;
        if place[o] == u32::MAX {
            place[o] = out.corners.len() as u32;
            let c = normal(&all[o]);
            let l = long(c);
            let fine = l > 0.0 && l.is_finite();
            if !fine { lost.push(place[o]) }
            if named { out.spots.push(spots[o]) }
            out.corners.push(Corner { at: single(all[o].0), normal: single(if fine { times(c, 1.0 / l) } else { [0.0; 3] }), ink });
        }
        place[o]
    };
    for q in &whole {
        let n = q.map(|o| corner(o, out));
        out.triangles.extend([n[0], n[1], n[2], n[2], n[1], n[3]]);
    }
    for p in &pieces {
        let n: Vec<u32> = p.iter().map(|o| corner(*o, out)).collect();
        for k in 2..n.len() { out.triangles.extend([n[0], n[k - 1], n[k]]) }
    }
    // where the slopes say nothing the triangles do
    if !lost.is_empty() {
        let lost: HashSet<u32> = lost.into_iter().collect();
        for t in from / 3..out.triangles.len() / 3 {
            let t = [0, 1, 2].map(|k| out.triangles[3 * t + k]);
            if !t.iter().any(|n| lost.contains(n)) { continue }
            let [a, b, c] = t.map(|n| out.corners[n as usize].at.map(|x| x as f64));
            let side = cross(minus(b, a), minus(c, a));
            for n in t.iter().filter(|n| lost.contains(n)) {
                let o = &mut out.corners[*n as usize].normal;
                let before = o.map(|x| x as f64);
                *o = single(times(if dot(before, side) < 0.0 { minus(before, side) } else { plus(before, side) }, 1.0)).map(|x| x);
            }
        }
        for n in lost {
            let o = &mut out.corners[n as usize].normal;
            let l = (o[0] * o[0] + o[1] * o[1] + o[2] * o[2]).sqrt();
            *o = if l > 0.0 { o.map(|x| x / l) } else { [0.0, 0.0, 1.0] };
        }
    }
}

/// Where a function of x, y and z in the box is zero; with `solid` also the sides of the box where it is above.
fn surface(out: &mut Body, ink: Ink, solid: bool, f: &mut dyn FnMut(&[f64], &[f64], &[f64]) -> Vec<f64>) {
    const N: usize = 64;
    const M: usize = N + 1;
    let side = |i: usize| -1.0 + 2.0 * i as f64 / N as f64;
    let mut value: Vec<f64> = Vec::with_capacity(M * M * M);
    let line: Vec<f64> = (0..M).map(side).collect();
    let (mut xs, mut ys) = (Vec::with_capacity(M * M), Vec::with_capacity(M * M));
    for y in &line {
        xs.extend_from_slice(&line);
        ys.extend(std::iter::repeat_n(*y, M));
    }
    for z in &line {
        value.extend(f(&xs, &ys, &vec![*z; M * M]));
    }
    let number = |i: usize, j: usize, k: usize| i + M * (j + M * k);
    let above = |v: f64| v > 0.0;
    // each cube in six pieces round one of its diagonals: they fit those of the cubes beside it
    const PIECES: [[usize; 4]; 6] = [[0, 1, 3, 7], [0, 1, 5, 7], [0, 2, 3, 7], [0, 2, 6, 7], [0, 4, 5, 7], [0, 4, 6, 7]];
    let mut crossed: HashMap<(u32, u32), u32> = HashMap::new();
    let mut ends: Vec<(u32, u32)> = vec![];
    let mut triangles: Vec<[u32; 3]> = vec![];
    for k in 0..N {
        for j in 0..N {
            for i in 0..N {
                let n: [usize; 8] = std::array::from_fn(|c| number(i + (c & 1), j + (c >> 1 & 1), k + (c >> 2)));
                let up = n.map(|n| above(value[n]));
                if up.iter().all(|u| *u) || !up.iter().any(|u| *u) || !solid && n.iter().any(|&n| value[n].is_nan()) {
                    continue;
                }
                for piece in PIECES {
                    let t = piece.map(|c| n[c] as u32);
                    let (high, low): (Vec<u32>, Vec<u32>) = t.iter().partition(|&&n| above(value[n as usize]));
                    let mut cut = |a: u32, b: u32| { let key = (a.min(b), a.max(b)); *crossed.entry(key).or_insert_with(|| { ends.push(key); ends.len() as u32 - 1 }) };
                    match (&high[..], &low[..]) {
                        ([a], [b, c, d]) | ([b, c, d], [a]) => triangles.push([cut(*a, *b), cut(*a, *c), cut(*a, *d)]),
                        ([a, b], [c, d]) => {
                            let q = [cut(*a, *c), cut(*a, *d), cut(*b, *c), cut(*b, *d)];
                            triangles.extend([[q[0], q[1], q[2]], [q[2], q[1], q[3]]]);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    // closer and closer to the place between the two ends
    let at = |n: u32| -> P3 { let n = n as usize; [side(n % M), side(n / M % M), side(n / M / M)] };
    let mut low: Vec<(P3, f64)> = ends.iter().map(|e| (at(e.0), value[e.0 as usize])).collect();
    let mut high: Vec<(P3, f64)> = ends.iter().map(|e| (at(e.1), value[e.1 as usize])).collect();
    let mut middle: Vec<P3> = vec![[0.0; 3]; ends.len()];
    let ask = |p: &[P3], f: &mut dyn FnMut(&[f64], &[f64], &[f64]) -> Vec<f64>| -> Vec<f64> {
        let [x, y, z] = [0, 1, 2].map(|k| p.iter().map(|p| p[k]).collect::<Vec<f64>>());
        f(&x, &y, &z)
    };
    let mut off = vec![f64::INFINITY; ends.len()];
    if !ends.is_empty() {
        for round in 0..9 {
            for (m, (a, b)) in middle.iter_mut().zip(low.iter().zip(&high)) {
                // where a straight line between them is zero, every third time the half
                let part = a.1.abs() / (a.1.abs() + b.1.abs());
                let part = if round % 3 == 2 || !part.is_finite() { 0.5 } else { part.clamp(0.02, 0.98) };
                *m = plus(a.0, times(minus(b.0, a.0), part));
            }
            let v = ask(&middle, f);
            for k in 0..v.len() {
                off[k] = v[k].abs();
                if above(v[k]) == above(low[k].1) { low[k] = (middle[k], v[k]) } else { high[k] = (middle[k], v[k]) }
            }
        }
    }
    // beside a pole the values grow instead
    let real: Vec<bool> = ends.iter().zip(&off).map(|(e, o)| { let (a, b) = (value[e.0 as usize].abs(), value[e.1 as usize].abs()); solid || *o <= a.max(b) * 0.5 + 1e-300 }).collect();
    const H: f64 = 1e-4;
    let slopes: Vec<P3> = if ends.is_empty() { vec![] } else {
        let six = |k: usize, s: f64| middle.iter().map(|p| { let mut p = *p; p[k] += s; p }).collect::<Vec<_>>();
        let d = [0, 1, 2].map(|k| { let (a, b) = (ask(&six(k, H), f), ask(&six(k, -H), f)); a.into_iter().zip(b).map(|(a, b)| a - b).collect::<Vec<f64>>() });
        (0..ends.len()).map(|n| [d[0][n], d[1][n], d[2][n]]).collect()
    };
    let from = out.corners.len() as u32;
    // where the slope says nothing, the triangles do
    let mut other = vec![[0.0; 3]; ends.len()];
    for t in &triangles {
        let c = cross(minus(middle[t[1] as usize], middle[t[0] as usize]), minus(middle[t[2] as usize], middle[t[0] as usize]));
        for n in t { let o = &mut other[*n as usize]; *o = if dot(*o, c) < 0.0 { minus(*o, c) } else { plus(*o, c) } }
    }
    out.corners.extend(middle.iter().zip(&slopes).zip(&other).map(|((p, s), o)| {
        let (s, l) = if long(*s).is_finite() && long(*s) > 0.0 { (*s, long(*s)) } else { (*o, long(*o)) };
        Corner { at: single(*p), normal: single(if l > 0.0 { times(s, 1.0 / l) } else { [0.0, 0.0, 1.0] }), ink }
    }));
    out.triangles.extend(triangles.iter().filter(|t| t.iter().all(|n| real[*n as usize])).flatten().map(|n| from + n));
    if solid {
        walls(out, ink, &value, M);
    }
}
/// A part of the plane that goes through the box from the bottom to the top: a net of squares over it. It can be worked out bit by bit.
struct Net {
    n: usize,
    value: Vec<f64>,
    /// where the edge crosses the sides of the squares: for each corner the side to the right of it and the one above
    found: Vec<[u32; 2]>,
    low: Vec<[f64; 2]>,
    high: Vec<[f64; 2]>,
    /// those whose place isn't known well enough yet; so many of them are through this time, and so often were they gone through
    open: Vec<usize>,
    halved: (usize, u32),
}
/// squares along a side: as fine as can be seen
const FINE: usize = 512;
type OnPlane<'a> = dyn FnMut(&[f64], &[f64]) -> Vec<f64> + 'a;
impl Net {
    fn new(n: usize) -> Net {
        Net { n, value: Vec::with_capacity((n + 1) * (n + 1)), found: vec![], low: vec![], high: vec![], open: vec![], halved: (0, 0) }
    }
    fn side(&self, i: usize) -> f64 {
        -1.0 + 2.0 * i as f64 / self.n as f64
    }
    /// some more of it, as long as `time` says so; true: it is done
    fn go_on(&mut self, f: &mut OnPlane, time: &mut dyn FnMut() -> bool) -> bool {
        let (n, m) = (self.n, self.n + 1);
        if self.value.len() < m * m {
            let line: Vec<f64> = (0..m).map(|i| self.side(i)).collect();
            while self.value.len() < m * m {
                if !time() { return false }
                self.value.extend(f(&line, &vec![self.side(self.value.len() / m); m]));
            }
            let above = |n: usize| self.value[n] > 0.0;
            let at = |n: usize| [self.side(n % m), self.side(n / m)];
            let (mut found, mut low, mut high) = (vec![[u32::MAX; 2]; m * m], vec![], vec![]);
            for j in 0..m {
                for i in 0..m {
                    let a = i + m * j;
                    for (k, (there, b)) in [(i < n, a + 1), (j < n, a + m)].into_iter().enumerate() {
                        if there && above(a) != above(b) {
                            found[a][k] = low.len() as u32;
                            let (l, h) = if above(a) { (b, a) } else { (a, b) };
                            low.push(at(l));
                            high.push(at(h));
                        }
                    }
                }
            }
            self.open = (0..low.len()).collect();
            (self.found, self.low, self.high) = (found, low, high);
        }
        // Where a smooth function crosses zero is known from its values on both sides and one between them.
        while self.halved.1 == 0 {
            if self.halved.0 < self.low.len() {
                if !time() { return false }
                let part = self.halved.0..(self.halved.0 + 512).min(self.low.len());
                let near = |p: [f64; 2]| { let k = |x: f64| ((x + 1.0) / 2.0 * n as f64).round() as usize; self.value[k(p[0]) + m * k(p[1])] };
                let on = |a: [f64; 2], b: [f64; 2], t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                let ends: Vec<[f64; 2]> = part.clone().map(|k| [near(self.low[k]), near(self.high[k])]).collect();
                let smooth = |e: &[f64; 2]| (e[1] - e[0]).is_finite();
                let (x, y): (Vec<f64>, Vec<f64>) = part.clone().zip(&ends).map(|(k, e)| { let p = on(self.low[k], self.high[k], if smooth(e) { e[0] / (e[0] - e[1]) } else { 0.5 }); (p[0], p[1]) }).unzip();
                let v = f(&x, &y);
                for (c, k) in part.clone().enumerate() {
                    let (p, v, e) = ([x[c], y[c]], v[c], ends[c]);
                    // (nearer to zero than both sides, or it is a jump)
                    let settled = smooth(&e) && v.abs() <= ((e[1] - e[0]) / 8.0).min(e[1].min(-e[0]) / 2.0);
                    if v > 0.0 { self.high[k] = if settled { on(self.low[k], p, e[0] / (e[0] - v)) } else { p } }
                    else if settled { self.high[k] = on(p, self.high[k], v / (v - e[1])) }
                    else { self.low[k] = p }
                    if settled { self.low[k] = [f64::NAN; 2] }
                }
                self.halved.0 = part.end;
                continue;
            }
            let low = &self.low;
            self.open.retain(|&k| !low[k][0].is_nan());
            self.halved = (0, 1);
        }
        // So many that they are everywhere have no direction that could be seen: a quarter of a square is enough.
        let most = if self.open.len() > 32 * n { 3 } else { 8 };
        // closer and closer to the edge
        while self.halved.1 < most {
            while self.halved.0 < self.open.len() {
                if !time() { return false }
                let part = self.halved.0..(self.halved.0 + 512).min(self.open.len());
                let (x, y): (Vec<f64>, Vec<f64>) = self.open[part.clone()].iter().map(|&k| ((self.low[k][0] + self.high[k][0]) / 2.0, (self.low[k][1] + self.high[k][1]) / 2.0)).unzip();
                let v = f(&x, &y);
                for (c, &k) in self.open[part.clone()].iter().enumerate() { *(if v[c] > 0.0 { &mut self.high[k] } else { &mut self.low[k] }) = [x[c], y[c]] }
                self.halved.0 = part.end;
            }
            self.halved = (0, self.halved.1 + 1);
        }
        true
    }
    /// whole squares side by side are one piece
    fn show(&self, out: &mut Body, ink: Ink) {
        let (n_all, m) = (self.n, self.n + 1);
        let cut = |a: usize, b: usize| { let (a, b) = (a.min(b), a.max(b)); self.high[self.found[a][(b - a == m) as usize] as usize] };
        let side = |i: usize| self.side(i);
        let above = |n: usize| self.value[n] > 0.0;
        let at = |n: usize| [side(n % m), side(n / m)];
        let flat = |out: &mut Body, p: &[[f64; 2]]| {
            for z in [-1.0, 1.0] {
                let from = out.corners.len() as u32;
                out.corners.extend(p.iter().map(|p| Corner { at: single([p[0], p[1], z]), normal: [0.0, 0.0, z as f32], ink }));
                for k in 2..p.len() as u32 { out.triangles.extend([from, from + k - 1, from + k]) }
            }
        };
        let wall = |out: &mut Body, a: [f64; 2], b: [f64; 2]| {
            let (x, y) = (b[0] - a[0], b[1] - a[1]);
            let l = x.hypot(y);
            if !(l > 0.0) { return }
            let from = out.corners.len() as u32;
            let normal = [(y / l) as f32, (-x / l) as f32, 0.0];
            out.corners.extend([(a, -1.0), (b, -1.0), (b, 1.0), (a, 1.0)].map(|(p, z)| Corner { at: single([p[0], p[1], z]), normal, ink }));
            out.triangles.extend([from, from + 1, from + 2, from, from + 2, from + 3]);
        };
        for j in 0..n_all {
            let mut start = None;
            for i in 0..=n_all {
                let n = i + m * j;
                let whole = i < n_all && [n, n + 1, n + m, n + m + 1].into_iter().all(above);
                if whole { start.get_or_insert(i); continue }
                if let Some(s) = start.take() { flat(out, &[[side(s), side(j)], [side(i), side(j)], [side(i), side(j + 1)], [side(s), side(j + 1)]]) }
                if i == n_all { continue }
                let t = [n, n + 1, n + m + 1, n + m];
                let is = t.map(above);
                if is == [false; 4] { continue }
                if is[0] == is[2] && is[1] == is[3] {
                    // two corners across from each other, each for itself
                    for k in (0..4).filter(|&k| is[k]) {
                        let (away, back) = (cut(t[k], t[(k + 1) % 4]), cut(t[(k + 3) % 4], t[k]));
                        flat(out, &[at(t[k]), away, back]);
                        wall(out, away, back);
                    }
                    continue;
                }
                let (mut p, mut away, mut back) = ([[0.0; 2]; 5], [0.0; 2], [0.0; 2]);
                let mut many = 0;
                for k in 0..4 {
                    let (a, b) = (t[k], t[(k + 1) % 4]);
                    if is[k] { p[many] = at(a); many += 1 }
                    if is[k] != is[(k + 1) % 4] { let c = cut(a, b); p[many] = c; many += 1; if is[k] { away = c } else { back = c } }
                }
                flat(out, &p[..many]);
                wall(out, away, back);
            }
        }
        // the four sides of the box
        for (first, step) in [(0, 1), (n_all, m), (m * m - 1, usize::MAX), (n_all * m, usize::MAX - m + 1)] {
            let mut start: Option<[f64; 2]> = None;
            for k in 0..m {
                let n = first.wrapping_add(step.wrapping_mul(k));
                let last = n.wrapping_sub(step);
                if k > 0 && above(n) != above(last) {
                    let c = cut(n, last);
                    if above(n) { start = Some(c) } else if let Some(s) = start.take() { wall(out, s, c) }
                } else if k == 0 && above(n) { start = Some(at(n)) }
                if k == n_all { if let Some(s) = start.take() { wall(out, s, at(n)) } }
            }
        }
    }
}
/// the parts of the six sides of the box where a function is above zero
fn walls(out: &mut Body, ink: Ink, value: &[f64], m: usize) {
    let side = |i: usize| -1.0 + 2.0 * i as f64 / (m - 1) as f64;
    for axis in 0..3 {
        for end in [0, m - 1] {
            let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
            let number = |i: usize, j: usize| { let mut n = [0; 3]; (n[axis], n[a], n[b]) = (end, i, j); n[0] + m * (n[1] + m * n[2]) };
            let place = |i: f64, j: f64| { let mut p = [0.0; 3]; (p[axis], p[a], p[b]) = (side(end), -1.0 + 2.0 * i / (m - 1) as f64, -1.0 + 2.0 * j / (m - 1) as f64); p };
            let mut normal = [0.0f32; 3];
            normal[axis] = if end == 0 { -1.0 } else { 1.0 };
            for j in 0..m - 1 {
                for i in 0..m - 1 {
                    for t in [[(i, j), (i + 1, j), (i + 1, j + 1)], [(i, j), (i + 1, j + 1), (i, j + 1)]] {
                        // the part of the triangle that is above
                        let mut p: Vec<P3> = vec![];
                        for k in 0..3 {
                            let (q, r) = (t[k], t[(k + 1) % 3]);
                            let (u, v) = (value[number(q.0, q.1)], value[number(r.0, r.1)]);
                            if u > 0.0 { p.push(place(q.0 as f64, q.1 as f64)) }
                            if (u > 0.0) != (v > 0.0) && !u.is_nan() && !v.is_nan() {
                                let s = u / (u - v);
                                p.push(place(q.0 as f64 + (r.0 as f64 - q.0 as f64) * s, q.1 as f64 + (r.1 as f64 - q.1 as f64) * s));
                            }
                        }
                        let from = out.corners.len() as u32;
                        out.corners.extend(p.iter().map(|p| Corner { at: single(*p), normal, ink }));
                        for k in 2..p.len() as u32 { out.triangles.extend([from, from + k - 1, from + k]) }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::graph::Graph;
    use crate::value::Val;
    use serde_json::{json, Value as Json};

    /// what the page counts as drawn although nothing can be seen of it, values in place of a height, and a function whose message changes from
    /// one visit to the next
    const KNOWN: [&str; 18] = ["\\left\\{1>2\\right\\}s", "\\left\\{1>2:s\\right\\}", "w\\times w", "\\left\\{0>1:w\\right\\}", "\\rho=2", "z=1", "z=\\left[1,2\\right]", "\\rho=\\left[1,2\\right]", "z=\\left(1,2\\right)", "x=x", "z=z",
        "z=\\operatorname{segment}\\left(\\left(1,1,1\\right),\\left(1,2,3\\right)\\right)", "y=\\left(1,2\\right)", "z=\\left[\\right]", "z=1/0", "z=\\operatorname{rgb}\\left(1,2,3\\right)", "x=z^2+x", "z=\\infty x"];
    /// messages, values and what is drawn, as the page has them (tools/space-says.mjs)
    #[test]
    fn says_what_the_page_says() {
        let all: Json = serde_json::from_str(include_str!("../tests/space-says.json")).unwrap();
        let (mut bad, mut count) = (vec![], 0);
        for group in all.as_array().unwrap() {
            let setup = group["setup"].as_array().unwrap();
            for part in group["said"].as_array().unwrap().chunks(30) {
                let list: Vec<Json> = setup.iter().chain(part.iter().map(|p| &p[0])).enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l, "color": "#c74440" })).collect();
                let view = json!({ "xmin": -5, "xmax": 5, "ymin": -5, "ymax": 5, "zmin": -5, "zmax": 5 });
                let mut g = Graph::load(&json!({ "version": 11, "expressions": { "list": list }, "graph": { "viewport": view, "product": "graphing-3d" } }), (1000.0, 600.0)).unwrap();
                for (k, p) in part.iter().enumerate() {
                    if KNOWN.contains(&p[0].as_str().unwrap()) || p[1].as_str().is_some_and(|e| e.starts_with("Function 'vector' requires")) { continue }
                    count += 1;
                    let i = setup.len() + k;
                    let said = g.says(i).error;
                    let drawn = said.is_none() && g.body(i).is_some();
                    let value = g.value_shown(i).map(|v| crate::print::to_json(&v.1));
                    let near = |a: &Json, b: &Json| match (a.as_f64(), b.as_f64()) { (Some(a), Some(b)) => (a - b).abs() <= 1e-12 * b.abs(), _ => a == b };
                    let worth = match (&value, &p[3]) { (_, Json::Null) => true, (Some(Json::Array(a)), Json::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| near(a, b)), (Some(a), b) => near(a, b), _ => false };
                    if json!(said) != p[1] || drawn != p[2] || !worth {
                        bad.push(format!("{}\n    page:   {} {} {}\n    engine: {} {drawn} {}", p[0].as_str().unwrap(), p[1], p[2], p[3], json!(said), json!(value).to_string().chars().take(100).collect::<String>()));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} of {count} differ:\n{}", bad.len(), bad.join("\n"));
    }

    /// points in space are worked out by many at a time, and come out as the evaluator says (but for the last digit of a sine, waves.rs)
    #[test]
    fn many_points_in_space_at_a_time() {
        let setup = ["A=(1,-2,0.5)", "q=[1,2,3]", "R(P)=(P.x\\cos(0.3)-P.y\\sin(0.3),P.x\\sin(0.3)+P.y\\cos(0.3),P.z)", "N(P)=\\frac{P}{P\\cdot P+1}", "W=[(1,2,3),(3,1,0)]"];
        let cases = [
            "R((\\cos t,\\sin t,t))", "(R((\\sin(kt),t,\\cos(t+k)))\\operatorname{for}k=[0...4])", "N((t,t^{2},1))\\cdot 3-A", "(t,1,2)\\times A+(0,0,t)", "\\left\\{t>0.5:(t,0,1),(0,t,A\\cdot(t,t,1))\\right\\}",
            "(\\sin(u)\\cos(v),\\sin(u)\\sin(v),\\cos(u))", "q(u,v,uv)+A", "R(R((u,v,u-v)))", "\\left\\{u>0.5:(u,v,1)\\right\\}", "W[1]t+(0,t,0)", "W+(0,t,0)", "(t\\cos(0.3),t\\sin(0.3),\\cos(t))", "(\\cos(t)\\cos(0.3)-\\sin(t)\\sin(0.3),\\cos(t)\\cos(0.3),\\sin(t)\\sin(0.3))", "(t,2t)",
        ];
        let list: Vec<Json> = setup.iter().chain(&cases).enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l, "color": "#c74440" })).collect();
        let view = json!({ "xmin": -5, "xmax": 5, "ymin": -5, "ymax": 5, "zmin": -5, "zmax": 5 });
        let mut g = Graph::load(&json!({ "version": 11, "expressions": { "list": list }, "graph": { "viewport": view, "product": "graphing-3d" } }), (1000.0, 600.0)).unwrap();
        for (n, case) in cases.iter().enumerate() {
            let i = setup.len() + n;
            g.body(i);
            let mut f = g.functions_in_space(i, &mut vec![]).unwrap_or_else(|| panic!("{case}: {:?}", g.says(i).error));
            assert!(f.maker.is_some(), "{case}: one by one");
            let at: Vec<Vec<f64>> = (0..f.vars).map(|v| (0..300).map(|k| ((k * (7 + 6 * v)) % 311) as f64 / 97.0 - 0.8).collect()).collect();
            let at: Vec<&[f64]> = at.iter().map(|a| &a[..]).collect();
            for k in 0..f.many {
                let quick = f.values(&mut g, k, &at);
                let maker = f.maker.take();
                let slow = f.values(&mut g, k, &at);
                f.maker = maker;
                assert_eq!(quick.len(), slow.len());
                for (n, (a, b)) in quick.iter().zip(&slow).enumerate() { assert!((a - b).abs() <= 1e-14 * (1.0 + b.abs()) || a.is_nan() && b.is_nan() || a == b, "{case}, element {k}, number {n}: {a} and {b}") }
            }
        }
    }

    /// Items that take long come over several pictures, and in the end it is what it would be at once.
    #[test]
    fn many_items_over_several_pictures() {
        let list: Vec<Json> = ["a=1", "(1,2,a)", "(a,2,1)", "x^2+y^2+z^2=a", "(1,1,1)a"].iter().enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l, "color": "#c74440" })).collect();
        let load = || Graph::load(&json!({ "version": 11, "expressions": { "list": list }, "graph": { "product": "graphing-3d" } }), (1000.0, 600.0)).unwrap();
        let (mut still, mut live) = (load(), load());
        let at_once = |g: &mut Graph| -> Vec<std::sync::Arc<crate::solid::Body>> { (0..5).filter_map(|i| g.body(i)).map(|b| b.1).collect() };
        let same = |a: &[(u64, std::sync::Arc<crate::solid::Body>)], b: &[std::sync::Arc<crate::solid::Body>]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.1.balls.iter().map(|b| b.center).eq(b.balls.iter().map(|b| b.center)) && a.1.corners.len() == b.corners.len());
        // in a new graph what is there is shown
        let right = at_once(&mut still);
        let seen: Vec<(usize, bool)> = (0..5).map(|_| { let (b, left) = live.bodies(0.0); (b.len(), left) }).collect();
        assert_eq!(seen, [(0, true), (1, true), (2, true), (3, true), (4, false)]);
        let first = live.bodies(1e9).0;
        assert!(same(&first, &right));
        // another value: as before until all of them have it
        let a = still.items[0].def.unwrap();
        for g in [&mut still, &mut live] { g.write(vec![(a, Val::Num(crate::num::float(0.5)))]) }
        let right = at_once(&mut still);
        for _ in 0..4 {
            let (b, left) = live.bodies(0.0);
            assert!(left && b.iter().zip(&first).all(|(a, b)| a.0 == b.0));
        }
        let (b, left) = live.bodies(0.0);
        assert!(!left && same(&b, &right));
        // and again while it isn't through: at once
        for (k, whole) in [(0.25, false), (0.75, true), (0.5, true)] {
            for g in [&mut still, &mut live] { g.write(vec![(a, Val::Num(crate::num::float(k)))]) }
            let (b, left) = live.bodies(0.0);
            assert!(left != whole && same(&b, &at_once(&mut still)) == whole, "{k}");
        }
    }

    /// A part of the plane is coarse in the first picture of a window, and in the end what it is without one. (With its own switch for that it goes
    /// through the whole box.)
    #[test]
    fn a_part_of_the_plane_gets_finer() {
        // the places on the edge: smooth ones, one that jumps, one that isn't defined outside, and corners
        type F = fn(f64, f64) -> f64;
        let all: [(F, F); 5] = [(|x, y| 0.49 - x * x - y * y, |x, y| (x.hypot(y) - 0.7).abs()), (|x, y| (9.0 * x).sin() * y.exp(), |x, _| { let k = 9.0 * x / std::f64::consts::PI; (k - k.round()).abs() / 9.0 * std::f64::consts::PI }),
            (|x, y| if 3.0 * x + y < 0.123 { 1.0 } else { -7.0 }, |x, y| (3.0 * x + y - 0.123).abs() / 3.0), (|x, y| (0.3 - x * y - y).sqrt(), |x, y| (0.3 - x * y - y).abs()),
            (|x, y| (0.37 - x.abs()).min(0.61 - y.abs()), |x, y| ((0.37 - x.abs()).min(0.61 - y.abs())).abs())];
        for (i, (f, far)) in all.iter().enumerate() {
            let mut net = super::Net::new(super::FINE);
            assert!(net.go_on(&mut |x, y| x.iter().zip(y).map(|(x, y)| f(*x, *y)).collect(), &mut || true) && net.high.len() > 600);
            let worst = net.high.iter().map(|p| far(p[0], p[1])).fold(0.0, f64::max);
            assert!(worst < 2.0 / 512.0 / 100.0, "{i}: {worst}");
        }
        let deep = ["F(p)=(p.x^2-p.y^2+x,2p.xp.y+y)", "G(p)=F(F(F(F(F(F(F(F(p))))))))", "\\left|G(G(G(G(G(G(G(G((x,y)))))))))\\right|<2", "x^2+y^2<4"];
        let list: Vec<Json> = deep.iter().enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l, "color": "#c74440", "extendTo3D": true })).collect();
        let view = json!({ "xmin": -2, "xmax": 2, "ymin": -2, "ymax": 2, "zmin": -2, "zmax": 2 });
        let load = || Graph::load(&json!({ "version": 11, "expressions": { "list": list }, "graph": { "viewport": view, "product": "graphing-3d" } }), (1000.0, 600.0)).unwrap();
        let (mut still, mut live) = (load(), load());
        live.live = true;
        for i in [2, 3] {
            let right = still.body(i).unwrap().1;
            // no time at all is left for it
            live.space.as_mut().unwrap().left = 0.0;
            let (first, coarse) = live.body(i).unwrap();
            assert!(live.coarse() && coarse.corners.len() * 2 < right.corners.len(), "{i}: {} of {} corners", coarse.corners.len(), right.corners.len());
            let (mut pictures, mut last) = (0, (first, coarse));
            while live.coarse() {
                live.space.as_mut().unwrap().left = 2.0;
                last = live.body(i).unwrap();
                pictures += 1;
                assert!(pictures < 10_000, "{i}: never ready");
            }
            assert!(last.0 != first && last.1.triangles == right.triangles, "{i}: another shape after {pictures} pictures");
            assert!(last.1.corners.iter().zip(&right.corners).all(|(a, b)| a.at == b.at && a.ink == b.ink), "{i}: other corners");
        }
    }
}
