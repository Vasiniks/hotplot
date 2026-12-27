//! What is on the screen: pictures, polygons and points in the order they are drawn, and which of them a click meets.
//! Only what is shown is worked out: a picture without a center is never asked for its size.
use crate::graph::{Graph, Kind};
use crate::num::ONE;
use crate::value::{Color, Point, Ty, Val};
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
    Curves(Vec<crate::curves::Drawn>),
}

pub struct Shown {
    pub what: What,
    /// the tick it was put together in, from which definitions
    pub built: u64,
    used: Vec<u32>,
}

/// Desmos takes a click this close to a point or an outline, in pixels
const REACH: f64 = 10.0;

impl Graph {
    /// the parts of an item that decide where it is
    fn part(&self, i: usize, name: &str) -> Option<u32> {
        self.items[i].parts.iter().find(|p| p.0 == name).map(|p| p.1)
    }

    /// bring what item i shows up to date; true if it changed
    pub fn show(&mut self, i: usize) -> bool {
        if let Some(s) = &mut self.shown[i] {
            let (built, used) = (s.built, std::mem::take(&mut s.used));
            // in the order they were asked for: the first change decides whether the others are needed at all
            let stale = used.iter().any(|&d| {
                self.fresh(d);
                self.defs[d as usize].changed > built
            });
            self.shown[i].as_mut().unwrap().used = used;
            if !stale {
                return false;
            }
        }
        let mut used = vec![];
        let what = if self.items[i].hidden { What::Nothing } else { self.look_at(i, &mut used).unwrap_or(What::Nothing) };
        let what = if self.items[i].label_only && !matches!(what, What::Points(_)) { What::Nothing } else { what };
        self.shown[i] = Some(Shown { what, built: self.now, used });
        true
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
        if self.items[i].kind != Kind::Formula {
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
        if !matches!(self.defs[d as usize].ty, Ty::Polygon | Ty::Polygons | Ty::Point | Ty::Points) {
            return None;
        }
        used.clear();
        let (_, v) = self.ask(d, used)?;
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
        for k in 0..count.unwrap_or(1) {
            let c = if let Val::Points(l) = &centers { l[k] } else { centers.point() };
            let p = Place { index: k as u32, x: c[0].v(), y: c[1].v(), width: one(&numbers[0], k), height: one(&numbers[1], k), angle: one(&numbers[2], k), opacity: one(&numbers[3], k) };
            let whole = [p.x, p.y, p.width, p.height, p.angle].iter().all(|x| x.is_finite()) && p.width != 0.0 && p.height != 0.0;
            let masked = mask.of(p.index).is_none_or(|m| !m.is_empty() && m.iter().flatten().all(|n| n.v().is_finite()));
            if whole && masked {
                out.push(p);
            }
        }
        Some(if out.is_empty() { What::Nothing } else { What::Pictures(out, mask) })
    }

    /// The items in the order they are drawn: pictures behind the graph paper, then formulas and pictures in front of it.
    pub fn order(&self) -> Vec<usize> {
        let behind = |i: &usize| self.items[*i].kind == Kind::Image && !self.items[*i].front;
        let all = 0..self.items.len();
        all.clone().filter(|i| behind(i)).chain(all.filter(|i| !behind(i))).collect()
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
        let order = self.order();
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
        // first what is really pointed at: inside, or on a line and 3 pixels beside it; then lines nearby
        for nearby in [false, true] {
            for &i in layer {
                if !matches!(&self.shown[i], Some(Shown { what: What::Polygons(_), .. })) {
                    continue;
                }
                let width = self.part_number(i, "lineWidth", 0, 2.5);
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

    // ---------------------------------------------------------------- out

    /// everything on the screen, in order, for programs
    pub fn frame(&mut self) -> Json {
        let mut out = vec![];
        for i in self.order() {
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
            };
            let mut j = json!({ "item": self.items[i].id, "kind": match &self.shown[i].as_ref().unwrap().what { What::Pictures(..) => "picture", What::Polygons(_) => "polygon", What::Curves(_) => "curve", _ => "point" }, "shapes": shapes });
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
fn covers(p: &Place, mask: Option<&Corners>, x: f64, y: f64) -> bool {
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
