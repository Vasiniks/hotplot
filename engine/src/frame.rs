//! What is on the screen: pictures, polygons and points in the order they are drawn, and which of them a click meets.
//! Only what is shown is worked out: a picture without a center is never asked for its size.
use crate::graph::{Graph, Kind};
use crate::grips::{Rewritten, Way};
use crate::num::ONE;
use crate::parse::Ast;
use crate::value::{Color, Point, Thing, Ty, Val};
use serde_json::{json, Value as Json};
use std::rc::Rc;

pub type Corners = Rc<Vec<Point>>;

/// one picture of an item; `index` counts from 0 in the item's lists
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub index: u32,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// in radians
    pub angle: f64,
    pub opacity: f64,
}

pub enum Mask {
    None,
    /// the same for every picture of the item
    One(Corners),
    /// one for each, by index
    Each(Rc<Vec<Corners>>),
}
impl Mask {
    pub fn of(&self, index: u32) -> Option<&Corners> {
        match self {
            Mask::None => None,
            Mask::One(p) => Some(p),
            Mask::Each(l) => l.get(index as usize),
        }
    }
}

/// what an item puts on the screen
pub enum What {
    Nothing,
    Pictures(Vec<Place>, Mask),
    Polygons(Vec<(u32, Corners)>),
    Points(Vec<(u32, [f64; 2])>),
    Curves(std::sync::Arc<Vec<crate::curves::Drawn>>),
    /// of the geometry calculator (objects.rs)
    Objects(Rc<Vec<crate::scene::objects::Object>>),
}

pub struct Shown {
    pub what: What,
    /// the tick it was put together in, from which definitions
    pub built: u64,
    pub used: Vec<u32>,
}

/// Desmos takes a click this close to a point or an outline, in pixels
const REACH: f64 = 10.0;

impl Graph {
    /// the parts of an item that decide where it is
    pub fn part(&self, i: usize, name: &str) -> Option<u32> {
        self.items[i].parts.iter().find(|p| p.0 == name).map(|p| p.1)
    }

    /// bring what item i shows up to date; true if it changed
    pub fn show(&mut self, i: usize) -> bool {
        if let Some(s) = &mut self.shown[i] {
            let (built, used) = (s.built, std::mem::take(&mut s.used));
            // in the order they were asked for: the first change decides whether the others are needed at all
            let stale = self.changed(&used, built);
            self.shown[i].as_mut().unwrap().used = used;
            if !stale {
                return false;
            }
        }
        let mut used = vec![];
        let what = if self.items[i].hidden || self.items[i].start { What::Nothing } else { self.look_at(i, &mut used).unwrap_or(What::Nothing) };
        let what = if self.items[i].label_only && !matches!(what, What::Points(_)) { What::Nothing } else { what };
        self.shown[i] = Some(Shown { what, built: self.now, used });
        true
    }

    /// whether one of these definitions has another value than at that time
    pub fn changed(&mut self, used: &[u32], built: u64) -> bool {
        used.iter().any(|&d| {
            // another graph was opened
            if d as usize >= self.defs.len() {
                return true;
            }
            self.fresh(d);
            self.defs[d as usize].changed > built
        })
    }
    /// the value of a part; None if the item has none or it is in error
    pub fn part_value(&mut self, i: usize, name: &str) -> Option<Val> {
        let d = self.part(i, name)?;
        self.ask(d, &mut vec![]).map(|v| v.1)
    }
    /// a part that is a number, for one element
    fn part_number(&mut self, i: usize, name: &str, index: u32, or: f64) -> f64 {
        match self.part_value(i, name) {
            Some(Val::Nums(l)) => l.get(index as usize).map_or(or, |n| n.v()),
            Some(Val::Num(n)) => n.v(),
            _ => or,
        }
    }

    /// the value of a part; None if it is in error
    fn ask(&mut self, d: u32, used: &mut Vec<u32>) -> Option<(Ty, Val)> {
        self.fresh(d);
        used.push(d);
        let d = &self.defs[d as usize];
        (d.error.is_none() && d.failed.is_none()).then(|| (d.ty, d.val.clone()))
    }

    fn look_at(&mut self, i: usize, used: &mut Vec<u32>) -> Option<What> {
        if self.items[i].kind == Kind::Image {
            return self.pictures(i, used);
        }
        if self.items[i].kind != Kind::Formula && self.items[i].curve.is_none() {
            return None;
        }
        if self.items[i].curve.is_some() {
            return self.curves(i, used).map(What::Curves);
        }
        let d = self.items[i].def?;
        if self.defs[d as usize].params.is_some() {
            return None;
        }
        self.ready(d);
        if self.defs[d as usize].ty == Ty::Action {
            return None;
        }
        used.push(d);                                                          // its kind can change
        let ty = self.defs[d as usize].ty;
        if self.names.geometry && (matches!(ty, Ty::Segment | Ty::Segments) || matches!(ty, Ty::Thing(t) | Ty::Things(t) if crate::shapes::is_shape(t))) {
            used.clear();
            let (ty, v) = self.ask(d, used)?;
            return crate::scene::objects::of(ty, &v).map(|l| What::Objects(Rc::new(l)));
        }
        if !matches!(ty, Ty::Polygon | Ty::Polygons | Ty::Point | Ty::Points | Ty::Thing(Thing::Complex) | Ty::Things(Thing::Complex)) {
            return None;
        }
        used.clear();
        let (_, v) = self.ask(d, used)?;
        let v = crate::complex::plainly(v, true);
        let whole = |p: &Corners| !p.is_empty() && p.iter().flatten().all(|n| n.v().is_finite());
        let at = |p: &Point| [p[0].v(), p[1].v()];
        Some(match v {
            Val::Polygon(p) if whole(&p) => What::Polygons(vec![(0, p)]),
            Val::Polygons(l) => What::Polygons(l.iter().enumerate().filter(|(_, p)| whole(p)).map(|(i, p)| (i as u32, p.clone())).collect()),
            Val::Point(p) if at(&p).iter().all(|x| x.is_finite()) => What::Points(vec![(0, at(&p))]),
            Val::Points(l) => What::Points(l.iter().map(at).enumerate().filter(|(_, p)| p.iter().all(|x| x.is_finite())).map(|(i, p)| (i as u32, p)).collect()),
            _ => return None,
        })
    }

    /// as many pictures as the shortest list among the parts; one with an undefined part isn't there
    fn pictures(&mut self, i: usize, used: &mut Vec<u32>) -> Option<What> {
        // an empty field isn't a missing one: Desmos shows nothing then
        if ["center", "width", "height"].iter().any(|k| self.items[i].json[*k] == "") {
            return None;
        }
        let mut count: Option<usize> = None;
        let mut limit = |v: &Val, ty: Ty| {
            if ty.is_list() || ty == Ty::Empty {
                count = Some(count.unwrap_or(usize::MAX).min(v.len()));
            }
            count
        };
        let centers = match self.part(i, "center") {
            Some(d) => {
                let (ty, v) = self.ask(d, used)?;
                if !matches!(ty, Ty::Point | Ty::Points) || limit(&v, ty) == Some(0) || matches!(&v, Val::Point(p) if !v.is_defined() || !p[0].v().is_finite()) {
                    return None;
                }
                v
            }
            None => Val::Point([crate::num::ZERO; 2]),
        };
        let mut numbers = [Val::Num(crate::num::int(10)), Val::Num(crate::num::int(10)), Val::Num(crate::num::ZERO), Val::Num(ONE)];
        for (k, name) in ["width", "height", "angle", "opacity"].into_iter().enumerate() {
            if let Some(d) = self.part(i, name) {
                let (ty, v) = self.ask(d, used)?;
                if !matches!(ty, Ty::Num | Ty::Nums) || limit(&v, ty) == Some(0) {
                    return None;
                }
                numbers[k] = v;
            }
        }
        let mask = match self.part(i, "mask") {
            None => Mask::None,
            Some(d) => {
                let (ty, v) = self.ask(d, used)?;
                limit(&v, ty);
                match v {
                    Val::Polygon(p) => Mask::One(p),
                    Val::Polygons(l) => Mask::Each(l),
                    _ => return None,
                }
            }
        };
        let one = |v: &Val, k: usize| match v {
            Val::Nums(l) => l.get(k).map_or(f64::NAN, |n| n.v()),
            v => v.num().v(),
        };
        let mut out = Vec::with_capacity(count.unwrap_or(1));
        let turn = if self.degrees { std::f64::consts::PI / 180.0 } else { 1.0 };
        for k in 0..count.unwrap_or(1) {
            let c = if let Val::Points(l) = &centers { l[k] } else { centers.point() };
            let p = Place { index: k as u32, x: c[0].v(), y: c[1].v(), width: one(&numbers[0], k), height: one(&numbers[1], k), angle: one(&numbers[2], k) * turn, opacity: one(&numbers[3], k) };
            let whole = [p.x, p.y, p.width, p.height, p.angle].iter().all(|x| x.is_finite());
            let masked = mask.of(p.index).is_none_or(|m| !m.is_empty() && m.iter().flatten().all(|n| n.v().is_finite()));
            if whole && masked {
                out.push(p);
            }
        }
        Some(if out.is_empty() { What::Nothing } else { What::Pictures(out, mask) })
    }

    /// The items in the order they are drawn: pictures behind the graph paper, then formulas and pictures in front of it, last the folders in
    /// front of everything.
    pub fn order(&self) -> Vec<usize> {
        let mut all: Vec<usize> = (0..self.items.len()).collect();
        all.sort_by_key(|&i| { let i = &self.items[i]; if i.over { 2 } else { (i.kind != Kind::Image || i.front) as u8 } });
        all
    }

    // ---------------------------------------------------------------- clicks

    /// The item and element (from 1) a click at a point of the graph lands on, if that can be clicked now.
    ///
    /// As observed: a picture takes every click inside its frame and mask, seen or not, and also keeps it from what lies below; a polygon
    /// only when its action does something. Points come before the polygons and lines of their layer.
    pub fn hit(&mut self, x: f64, y: f64) -> Option<(usize, u32)> {
        let v = self.viewport;
        if !(v[0]..=v[1]).contains(&x) || !(v[2]..=v[3]).contains(&y) {
            return None;
        }
        let order = crate::scene::objects::order(self);
        let mut layer = vec![];
        for &i in order.iter().rev() {
            if self.items[i].kind != Kind::Image {
                self.show(i);
                if self.items[i].label_only && self.part(i, "click").is_none() {
                    continue; // only its label is there, and that lets clicks through
                }
                layer.push(i);
                continue;
            }
            self.show(i);
            let Some(Shown { what: What::Pictures(places, mask), .. }) = &self.shown[i] else { continue };
            let Some(p) = places.iter().rev().find(|p| covers(p, mask.of(p.index), x, y)).copied() else { continue };
            return match self.in_layer(&layer, x, y) {
                Some(found) => found,
                None => self.pressed(i, p.index),
            };
        }
        self.in_layer(&layer, x, y).flatten()
    }
    fn pressed(&mut self, i: usize, index: u32) -> Option<(usize, u32)> {
        let d = self.part(i, "click")?;
        self.can_act(d).then_some((i, index + 1))
    }
    /// among formulas, topmost first; Some(None): something lies there that takes the click and does nothing with it
    fn in_layer(&mut self, layer: &[usize], x: f64, y: f64) -> Option<Option<(usize, u32)>> {
        let unit = self.size.0 / (self.viewport[1] - self.viewport[0]);
        let mut nearest: Option<(f64, usize, u32)> = None;
        for &i in layer {
            if !matches!(&self.shown[i], Some(Shown { what: What::Points(_), .. })) {
                continue;
            }
            let reach = (self.part_number(i, "pointSize", 0, 8.0) / 2.0).max(REACH) + 0.5;
            let Some(Shown { what: What::Points(points), .. }) = &self.shown[i] else { continue };
            for (index, p) in points.iter().rev() {
                let off = (p[0] - x).hypot(p[1] - y) * unit;
                if off <= reach && nearest.is_none_or(|n| off < n.0 - 1e-6) {
                    nearest = Some((off, i, *index));
                }
            }
        }
        if let Some((_, i, index)) = nearest {
            return Some(self.pressed(i, index));
        }
        let view = crate::scene::View::new(self, 1.0);
        // first what is really pointed at: inside, or on a line and 3 pixels beside it; then lines nearby
        for nearby in [false, true] {
            for &i in layer {
                if let Some(Shown { what: What::Objects(all), .. }) = &self.shown[i] {
                    let all = all.clone();
                    let width = self.part_number(i, "lineWidth", 0, 2.5);
                    let reach = if nearby { REACH } else { width / 2.0 + 3.0 };
                    if !crate::scene::objects::is_drawn(&self.items[i].json) { continue }
                    let Some(index) = all.iter().rev().find(|o| crate::scene::objects::touches(o, &view, width, view.pixel([x, y]), reach)).map(|o| o.index) else { continue };
                    if let Some(found) = self.pressed(i, index) {
                        return Some(Some(found));
                    }
                    continue;
                }
                if !matches!(&self.shown[i], Some(Shown { what: What::Polygons(_) | What::Curves(_), .. })) {
                    continue;
                }
                if matches!(&self.shown[i], Some(Shown { what: What::Curves(_), .. })) && self.part(i, "click").is_none() {
                    continue;
                }
                let width = self.part_number(i, "lineWidth", 0, 2.5);
                let here = self.curves_at(i, [x, y], 16.0);
                if let Some(Shown { what: What::Curves(all), .. }) = &self.shown[i] {
                    let all = here.as_ref().unwrap_or(all);
                    // its line, or anywhere in its area
                    let reach = if nearby { REACH } else { width / 2.0 + 3.0 };
                    let within = |t: &[[f64; 2]; 3]| { let s = [0, 1, 2].map(|k| { let (a, b) = (t[k], t[(k + 1) % 3]); (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]) }); s != [0.0; 3] && (s.iter().all(|s| *s >= 0.0) || s.iter().all(|s| *s <= 0.0)) };
                    let on = |d: &crate::curves::Drawn| !nearby && d.area.iter().any(within) || crate::mouse::to_line(&view, &d.lines, view.pixel([x, y])).is_some_and(|b| b.0 <= reach);
                    let Some(index) = all.iter().rev().find(|d| on(d)).map(|d| d.index) else { continue };
                    if let Some(found) = self.pressed(i, index) {
                        return Some(Some(found));
                    }
                    continue;
                }
                let Some(Shown { what: What::Polygons(all), .. }) = &self.shown[i] else { continue };
                let e = &self.items[i].json;
                let (fill, lines) = (e["fill"] != false && !nearby, e["lines"] != false);
                let reach = if nearby { REACH + 0.5 } else { width / 2.0 + 3.0 };
                let on = |p: &Corners| fill && inside(p, x, y) || lines && distance(p, x, y) * unit <= reach;
                let Some(index) = all.iter().rev().find(|p| on(&p.1)).map(|p| p.0) else { continue };
                if let Some(found) = self.pressed(i, index) {
                    return Some(Some(found));
                }
            }
        }
        None
    }

    // ---------------------------------------------------------------- dragging points

    /// Which coordinates of a point can be dragged, and what that writes. As in Desmos: a coordinate that is a multiple of a plain number with
    /// something added moves that number; a number that was typed moves when the point has a name, or when it was told to (`dragMode`).
    pub fn holds(&self, i: usize) -> Option<Hold> {
        let item = &self.items[i];
        let d = item.def.filter(|_| item.kind == Kind::Formula && item.curve.is_none() && !item.hidden && !item.label_only)?;
        let def = &self.defs[d as usize];
        if def.ty != Ty::Point || def.params.is_some() {
            return None;
        }
        if self.names.geometry && self.slides(i) {
            return Some(Hold::Slides);
        }
        let mode = item.json["dragMode"].as_str().unwrap_or("AUTO");
        let may = [matches!(mode, "X" | "XY" | "AUTO"), matches!(mode, "Y" | "XY" | "AUTO")];
        let sides = match def.ast.as_deref() {
            _ if def.fixed => None,
            Some(Ast::Group(l)) if l.len() == 2 => Some(l),
            _ => return None,
        };
        let named = !self.names.list[d as usize].ends_with(' ');
        if sides.is_none_or(|l| l.iter().all(crate::grips::is_typed)) {
            return (mode != "AUTO" || named).then_some(Hold::Whole(d, may)).filter(|_| may != [false; 2]);
        }
        let ways = self.both_ways(sides?, may, &mut vec![]).map(|w| if w == Way::Typed && mode == "AUTO" && !named { Way::Fixed } else { w });
        if ways != [Way::Fixed; 2] {
            return Some(Hold::Sides(ways));
        }
        // no coordinate obeys, but one number alone moves the point: it goes along its line
        let mut names = vec![];
        for a in sides? {
            crate::graph::names_in_order(a, &mut vec![], &mut |n| if self.plain_number(n) && !names.contains(&n) { names.push(n) });
        }
        (names.len() == 1 && if mode == "AUTO" { named } else { mode != "NONE" }).then(|| Hold::Along(names[0]))
    }

    /// can a point be moved to the side, and up and down?
    pub fn moves(&self, i: usize) -> [bool; 2] {
        match self.holds(i) {
            Some(Hold::Sides(w)) => w.map(|w| w != Way::Fixed),
            Some(Hold::Whole(_, may)) => may,
            Some(Hold::Along(_) | Hold::Slides) => [true; 2],
            None => [false; 2],
        }
    }
    /// the point that can be dragged under a place, if nothing lies over it
    pub fn grab(&mut self, x: f64, y: f64) -> Option<usize> {
        let v = self.viewport;
        if !(v[0]..=v[1]).contains(&x) || !(v[2]..=v[3]).contains(&y) {
            return None;
        }
        let unit = self.size.0 / (v[1] - v[0]);
        let mut nearest: Option<(f64, usize)> = None;
        for i in self.order().into_iter().rev() {
            self.show(i);
            match &self.shown[i].as_ref()?.what {
                What::Points(l) if !(self.items[i].label_only && self.part(i, "click").is_none()) => {
                    let l = l.clone();
                    let reach = (self.part_number(i, "pointSize", 0, 8.0) / 2.0).max(REACH) + 0.5;
                    for (_, p) in l {
                        let off = (p[0] - x).hypot(p[1] - y) * unit;
                        if off <= reach && nearest.is_none_or(|n| off < n.0 - 1e-6) {
                            nearest = Some((off, i));
                        }
                    }
                }
                _ => {}
            }
        }
        nearest.map(|n| n.1).filter(|&i| self.holds(i).is_some())
    }
    /// where a point is now
    pub fn point_at(&mut self, i: usize) -> Option<[f64; 2]> {
        self.show(i);
        match &self.shown[i].as_ref()?.what {
            What::Points(l) => l.first().map(|p| p.1),
            _ => None,
        }
    }
    /// Put a point somewhere else, as far as it can go there. The numbers get as few digits as half a pixel allows (as Desmos writes them).
    /// What it says now where a number was typed is given back.
    pub fn drag(&mut self, i: usize, to: [f64; 2]) -> Vec<Rewritten> {
        if self.carried.as_ref().is_some_and(|c| c.item == i) {
            return self.carry(to);
        }
        let Some(hold) = self.holds(i) else { return vec![] };
        let v = self.viewport;
        // in the geometry calculator a point stays on the paper
        let to = if self.names.geometry && self.carried.is_none() { [to[0].clamp(v[0], v[1]), to[1].clamp(v[2], v[3])] } else { to };
        let half = [(self.viewport[1] - self.viewport[0]) / self.size.0 / 2.0, (self.viewport[3] - self.viewport[2]) / self.size.1 / 2.0];
        match hold {
            Hold::Sides(ways) => self.put_point(i, "latex", ways, to, |g| g.point_at(i)),
            Hold::Slides => self.slide_to(i, to),
            Hold::Along(n) => {
                self.along(i, n, to);
                vec![]
            }
            Hold::Whole(d, may) => {
                let Some(now) = self.point_at(i) else { return vec![] };
                let one = |k: usize| crate::print::literal_or_float(if may[k] { short(to[k], half[k]) } else { now[k] });
                self.write(vec![(d, Val::Point([one(0), one(1)]))]);
                vec![]
            }
        }
    }

    /// A point whose coordinates hang on one number, each in its own way, like (3sin(b),b^2): the number becomes the one that brings it nearest to
    /// a place. Of several that do so equally well (to half a pixel) it is the one nearest to the present.
    fn along(&mut self, i: usize, n: u32, to: [f64; 2]) {
        self.fresh(n);
        let now = self.defs[n as usize].val.num().v();
        let half = self.half_pixel();
        // in half pixels
        let far = |g: &mut Graph, v: f64| -> (f64, f64) {
            let v = g.fitting(n, v);
            g.write(vec![(n, Val::Num(v))]);
            let off = g.point_at(i).map_or(f64::INFINITY, |p| ((p[0] - to[0]) / half[0]).hypot((p[1] - to[1]) / half[1]));
            (if off.is_nan() { f64::INFINITY } else { off }, v.v())
        };
        if !now.is_finite() {
            return;
        }
        // steps that grow with the way from here
        let size = now.abs().max(1.0);
        let mut all = vec![(0.0, far(self, now))];
        for side in [-1.0, 1.0] {
            let mut step = 0.002;
            while step < 40.0 {
                all.push((side * step, far(self, now + side * step * size)));
                step *= 1.06;
            }
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        // every place from which it is further on both sides, looked at closely
        let mut best: Option<(f64, f64)> = None;
        for k in 0..all.len() {
            let near = |j: Option<usize>| j.and_then(|j| all.get(j)).map_or(f64::INFINITY, |a| a.1.0);
            if !all[k].1.0.is_finite() || near(k.checked_sub(1)) < all[k].1.0 || near(Some(k + 1)) < all[k].1.0 {
                continue;
            }
            let (mut a, mut b) = (all[k.saturating_sub(1)].0, all[(k + 1).min(all.len() - 1)].0);
            let mut found = all[k].1;
            for _ in 0..40 {
                let (l, r) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
                let (x, y) = (far(self, now + l * size), far(self, now + r * size));
                if x.0 < y.0 { b = r } else { a = l }
                for q in [x, y] { if q.0 < found.0 { found = q } }
            }
            let nearer = best.is_none_or(|b| if (found.0 - b.0).abs() <= 1.0 { (found.1 - now).abs() < (b.1 - now).abs() } else { found.0 < b.0 });
            if nearer { best = Some(found) }
        }
        let v = match best {
            Some((_, v)) => {
                // no more digits than can be seen
                let fine = 1e-4 * size;
                let (a, b) = (far(self, v - fine).0, far(self, v + fine).0);
                self.fitting(n, if a.is_finite() && b.is_finite() { short(v, fine / 2.0) } else { v })
            }
            None => crate::print::literal_or_float(now),
        };
        self.write(vec![(n, Val::Num(v))]);
    }

    /// a number as the slider of its name takes it
    pub fn fitting(&mut self, n: u32, v: f64) -> crate::num::Num {
        let i = self.defs[n as usize].item;
        match self.slider(i) {
            Some(s) => s.fit(v),
            None => crate::print::literal_or_float(v),
        }
    }

    // ---------------------------------------------------------------- sliders

    /// The slider of an item that is just a number. As in Desmos: ends count only when they are hard; else it goes from -10 to 10, or as far as the
    /// number.
    pub fn slider(&mut self, i: usize) -> Option<Slider> {
        let item = self.items.get(i)?;
        // y=2 and x=2 are lines with a slider; they have no name an action could write
        // (3D has no such lines: there y=2 can only be extended)
        let wide = if self.space.is_some() { 5.0 } else { 10.0 };
        let line = item.json["latex"].as_str().filter(|_| item.curve.is_some() && self.space.is_none()).and_then(|l| l.trim().strip_prefix(['x', 'y', 'r'])?.trim_start().strip_prefix('=')?.trim().parse::<f64>().ok()).filter(|v| v.is_finite() && item.def.is_none_or(|d| self.names.list[d as usize] != "r"));
        let d = match line {
            Some(_) => u32::MAX,
            None => item.def.filter(|&d| self.plain_number(d) && !self.names.list[d as usize].ends_with(' '))?,
        };
        let now = line.unwrap_or_else(|| { self.fresh(d); self.defs[d as usize].val.num().v() });
        let mut used = if line.is_some() { vec![] } else { vec![d] };
        let mut read = |g: &mut Graph, key: &str| -> Option<f64> {
            let l = g.items[i].json["slider"][key].as_str().filter(|l| !l.trim().is_empty())?.to_string();
            if let Ok(x) = l.trim().parse() {
                return Some(x);
            }
            let n = g.beside(&format!("slider {i} {key}"), &l);
            g.fresh(n);
            used.push(n);
            let v = g.defs[n as usize].val.num().v();
            v.is_finite().then_some(v)
        };
        let hard = |g: &Graph, key: &str| g.items[i].json["slider"][key] == true;
        let hard = [hard(self, "hardMin"), hard(self, "hardMax")];
        let step = read(self, "step").filter(|s| *s > 0.0);
        let least = if hard[0] { read(self, "min") } else { None };
        // an end that isn't set is a whole number of steps away: counted from the least value, or from 0
        let end = |from: f64, by: f64| step.map_or(by * wide, |s| { let y = from + by * ((wide - by * from) / s - 1e-9).ceil() * s; (y * 1e10).round() / 1e10 });
        let to = if hard[1] { read(self, "max").unwrap_or(wide) } else { now.max(end(least.unwrap_or(0.0), 1.0)).max(least.unwrap_or(f64::MIN)) };
        let from = if hard[0] { least.unwrap_or(-wide) } else { now.min(end(0.0, -1.0)).min(if hard[1] { to } else { f64::MAX }) };
        Some(Slider { def: d, now, from, to, hard, step, used })
    }
}

/// limits of a slider that can't be: `min`, `max`, `step`
#[derive(Default)]
pub struct Wrong {
    pub which: Vec<&'static str>,
    pub text: Option<String>,
    /// names in them that nobody defines
    pub names: Vec<String>,
    /// what this hangs on
    pub used: Vec<u32>,
}
impl Graph {
    fn itself_reads(&self, n: u32, name: u32) -> bool {
        let mut yes = false;
        if let Some(a) = &self.defs[n as usize].ast {
            crate::graph::names_in_order(a, &mut vec![], &mut |x| yes |= x == name);
        }
        yes
    }
    pub fn wrong_limits(&mut self, i: usize) -> Wrong {
        let mut out = Wrong::default();
        let s = self.items[i].json["slider"].clone();
        let own = self.items[i].def;
        let mut ends = [None; 2];
        for (k, (key, on)) in [("min", s["hardMin"] == true), ("max", s["hardMax"] == true), ("step", true)].into_iter().enumerate() {
            let l = s[key].as_str().unwrap_or("").trim().to_string();
            if l.is_empty() || !on {
                continue;
            }
            let mut v = l.parse::<f64>().ok();
            if v.is_none() {
                let n = self.beside(&format!("slider {i} {key} {l}"), &l);
                out.used.push(n);
                if own.is_some_and(|d| self.itself_reads(n, d)) {
                    out.which.push(key);
                    let name = &self.names.list[own.unwrap() as usize];
                    out.text.get_or_insert(format!("Slider limits cannot depend on the slider variable '{name}'."));
                    continue;
                }
                self.fresh(n);
                let d = &self.defs[n as usize];
                v = match &d.val {
                    _ if d.error.is_some() => None,
                    Val::Num(x) => Some(x.v()),
                    Val::Nums(l) if l.len() == 1 => Some(l[0].v()),
                    _ => None,
                }.filter(|v| !v.is_nan());
                if v.is_none() {
                    for name in crate::rows::names_unknown(self, n, &l) {
                        if !out.names.contains(&name) { out.names.push(name) }
                    }
                }
            }
            match v {
                None => {
                    out.which.push(key);
                    out.text.get_or_insert(format!("Invalid slider {key}. Try using any number."));
                }
                Some(_) if k < 2 => ends[k] = v,
                _ => {}
            }
        }
        if let [Some(a), Some(b)] = ends {
            if a > b {
                out.which.extend(["min", "max"]);
                out.text.get_or_insert("Invalid slider limits. Min should be less than max.".into());
            }
        }
        out
    }
}

pub enum Hold {
    /// each coordinate its own way
    Sides([Way; 2]),
    /// a point on an object of the geometry calculator (carry.rs)
    Slides,
    /// one number moves both, and the point goes along a line
    Along(u32),
    /// the point is written as numbers; which of them may change
    Whole(u32, [bool; 2]),
}

pub struct Slider {
    pub def: u32,
    pub now: f64,
    pub from: f64,
    pub to: f64,
    pub hard: [bool; 2],
    pub step: Option<f64>,
    /// what it hangs on
    pub used: Vec<u32>,
}
impl Slider {
    /// on its steps, between its hard ends
    pub fn fit(&self, v: f64) -> crate::num::Num {
        use crate::print::literal_or_float as number;
        let mut y = number(v);
        if self.hard[1] && v >= self.to || self.hard[0] && v <= self.from {
            // an end that is no step counts too
            y = number(if v >= self.to { self.to } else { self.from });
        } else if let Some(s) = self.step {
            let from = if self.hard[0] { number(self.from) } else { crate::num::ZERO };
            y = y.sub(from).div(number(s)).round().mul(number(s)).add(from);
        }
        if self.hard[1] && y.v() > self.to {
            y = number(self.to);
        }
        if self.hard[0] && y.v() < self.from {
            y = number(self.from);
        }
        y
    }
    /// the value with the knob at a part (0 to 1) of a track of so many pixels
    pub fn at(&self, part: f64, pixels: f64) -> crate::num::Num {
        let v = self.from + (self.to - self.from) * part.clamp(0.0, 1.0);
        if self.step.is_some() {
            return self.fit(v);
        }
        // as Desmos rounds it: the roundest number within a pixel
        let v = short(v, (self.to - self.from).abs() / pixels.max(1.0));
        crate::print::literal_or_float(v.clamp(self.from.min(self.to), self.to.max(self.from)))
    }
}

/// the number with the fewest digits that is no further than `half` away
pub fn short(v: f64, half: f64) -> f64 {
    if !v.is_finite() || !(half > 0.0) {
        return v;
    }
    let most = v.abs().max(half).log10().floor() as i32 + 1;
    for places in -most..=17 {
        let y = if places > 0 { format!("{v:.*}", places as usize).parse().unwrap_or(v) } else { let p = 10f64.powi(-places); (v / p).round() * p };
        if (y - v).abs() <= half {
            return y;
        }
    }
    v
}

impl Graph {
    // ---------------------------------------------------------------- out

    /// everything on the screen, in order, for programs
    pub fn frame(&mut self) -> Json {
        let mut out = vec![];
        for i in crate::scene::objects::order(self) {
            self.show(i);
            let corners = |p: &Corners| p.iter().map(|p| json!([p[0].v(), p[1].v()])).collect::<Json>();
            let shapes = match &self.shown[i].as_ref().unwrap().what {
                What::Nothing => continue,
                What::Pictures(places, mask) => places.iter().map(|p| {
                    let mut j = json!({ "index": p.index + 1, "center": [p.x, p.y], "width": p.width, "height": p.height, "angle": p.angle, "opacity": if p.opacity.is_finite() { p.opacity } else { 0.0 } });
                    if let Some(m) = mask.of(p.index) {
                        j["mask"] = corners(m);
                    }
                    j
                }).collect::<Vec<_>>(),
                What::Polygons(l) => l.iter().map(|(k, p)| json!({ "index": k + 1, "corners": corners(p) })).collect(),
                What::Points(l) => l.iter().map(|(k, p)| json!({ "index": k + 1, "at": p })).collect(),
                What::Curves(l) => l.iter().map(|d| json!({ "index": d.index + 1, "lines": d.lines, "triangles": d.area.len() })).collect(),
                What::Objects(l) => l.iter().map(|o| json!({ "index": o.index + 1, "of": crate::print::to_json(&o.val) })).collect(),
            };
            let mut j = json!({ "item": self.items[i].id, "kind": match &self.shown[i].as_ref().unwrap().what { What::Pictures(..) => "picture", What::Polygons(_) => "polygon", What::Curves(_) => "curve", What::Objects(l) => l.first().map_or("segment", |o| o.name()), _ => "point" }, "shapes": shapes });
            if self.items[i].kind == Kind::Image {
                j["name"] = self.items[i].json["name"].clone();
                j["behind"] = json!(!self.items[i].front);
            } else {
                j["style"] = self.style(i);
                if self.items[i].label_only {
                    j["label only"] = json!(true);
                }
            }
            out.push(j);
        }
        json!({ "viewport": self.viewport, "size": [self.size.0, self.size.1], "items": out })
    }

    /// colour, opacities and widths of a formula's shapes: single values, or lists by index
    fn style(&mut self, i: usize) -> Json {
        let e = &self.items[i].json;
        let mut s = json!({ "color": e["color"], "fill": e["fill"] != false, "lines": e["lines"] != false, "fillOpacity": 0.4, "lineOpacity": 1, "lineWidth": 2.5 });
        for (part, key) in [("colorLatex", "color"), ("fillOpacity", "fillOpacity"), ("lineOpacity", "lineOpacity"), ("lineWidth", "lineWidth"), ("pointOpacity", "pointOpacity"), ("pointSize", "pointSize")] {
            let Some(d) = self.part(i, part) else { continue };
            if let Some((_, v)) = self.ask(d, &mut vec![]) {
                let color = |c: &Color| Json::from(c.iter().map(|n| n.v().clamp(0.0, 255.0)).collect::<Vec<_>>());
                s[key] = match &v {
                    Val::Color(c) => color(c),
                    Val::Colors(l) => l.iter().map(color).collect(),
                    v => crate::print::to_json(v),
                };
            }
        }
        s
    }
}

/// is the point in the picture's frame, and in its mask?
pub fn covers(p: &Place, mask: Option<&Corners>, x: f64, y: f64) -> bool {
    let (dx, dy, s, c) = (x - p.x, y - p.y, p.angle.sin(), p.angle.cos());
    let (u, v) = (dx * c + dy * s, dy * c - dx * s);
    u.abs() * 2.0 < p.width.abs() && v.abs() * 2.0 < p.height.abs() && mask.is_none_or(|m| inside(m, x, y))
}

/// inside, also where the outline goes around twice
pub fn inside(p: &[Point], x: f64, y: f64) -> bool {
    let mut turns = 0;
    let Some(last) = p.last() else { return false };
    let mut a = (last[0].v(), last[1].v());
    for q in p {
        let b = (q[0].v(), q[1].v());
        let side = (b.0 - a.0) * (y - a.1) - (x - a.0) * (b.1 - a.1);
        if a.1 <= y && b.1 > y && side > 0.0 {
            turns += 1;
        } else if a.1 > y && b.1 <= y && side < 0.0 {
            turns -= 1;
        }
        a = b;
    }
    turns != 0
}

/// from the point to the outline
/// is a place in a polygon, or this near to its outline?
pub fn meets(p: &[Point], [x, y]: [f64; 2], fill: bool, near: Option<f64>) -> bool {
    fill && inside(p, x, y) || near.is_some_and(|n| distance(p, x, y) <= n)
}
fn distance(p: &[Point], x: f64, y: f64) -> f64 {
    let Some(last) = p.last() else { return f64::INFINITY };
    let mut a = (last[0].v(), last[1].v());
    let mut best = f64::INFINITY;
    for q in p {
        let b = (q[0].v(), q[1].v());
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx * dx + dy * dy;
        let t = if l > 0.0 { (((x - a.0) * dx + (y - a.1) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
        best = best.min((a.0 + t * dx - x).hypot(a.1 + t * dy - y));
        a = b;
    }
    best
}
