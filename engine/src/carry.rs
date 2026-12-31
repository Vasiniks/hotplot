//! Dragging in the geometry calculator: a point that slides on an object, and objects that take the points they are made from along.
//! Watched on the real page (tools/shapes-drag.mjs, tests/shapes-drag.json).
use crate::frame::{short, Hold, What};
use crate::graph::{names_in_order, Graph};
use crate::grips::{with_numbers, Rewritten};
use crate::parse::Ast;
use crate::print::literal_or_float;
use crate::scene::{objects, View};
use crate::shapes::{self, Arc};
use crate::value::{Thing, Ty, Val};
use std::f64::consts::PI;

type P = [f64; 2];

/// what goes along with the mouse: the item that was taken, and the points with their places before
#[derive(Clone, Debug, Default)]
pub struct Carried {
    pub item: usize,
    points: Vec<(usize, P)>,
}

/// Desmos takes the mouse this near to a point or a line, in pixels
const REACH: f64 = 10.0;

impl Graph {
    /// is the item a point on an object, at a number that was typed or that a slider has?
    pub fn slides(&self, i: usize) -> bool {
        self.slider_of(i).is_some()
    }
    /// the number that says where on its object a point is: Some(None) if it was typed there, otherwise the name it has
    fn slider_of(&self, i: usize) -> Option<Option<u32>> {
        let item = &self.items[i];
        let d = &self.defs[item.def.filter(|_| self.names.geometry && !item.hidden && !item.label_only)? as usize];
        let last = match d.ast.as_deref() {
            Some(Ast::Extra(k, l)) if crate::extra::ALL[*k].name == "glider" => l.last(),
            Some(Ast::Foreign(w, l)) if w == "glider" => l.last(),
            _ => None,
        }?;
        if d.ty != Ty::Point || d.fixed || item.json["dragMode"] == "NONE" {
            return None;
        }
        match last {
            Ast::Name(n) if self.plain_number(*n) => Some(Some(*n)),
            _ => crate::grips::is_typed(last).then_some(None),
        }
    }

    /// Bring the point as near to a place as its object lets it, with as few digits as half a pixel allows. Where that would be out of sight it stays.
    pub fn slide_to(&mut self, i: usize, to: P) -> Vec<Rewritten> {
        let v = self.viewport;
        let to = [to[0].clamp(v[0], v[1]), to[1].clamp(v[2], v[3])];
        let latex = self.items[i].json["latex"].as_str().unwrap_or("").to_string();
        let Some(object) = first_part(&latex) else { return vec![] };
        let n = self.beside(&format!("slides on {object}"), object);
        self.fresh(n);
        let object = self.defs[n as usize].val.clone();
        let Some((t, long)) = nearest(&object, to) else { return vec![] };
        let t = literal_or_float(short(t, self.half_pixel()[0] / long));
        let there = shapes::glider(&object, t);
        let there = if matches!(self.defs[n as usize].ty, Ty::Polygon) { corner_point(&object, t.v()) } else { there.map(|n| n.v()) };
        if !(v[0]..=v[1]).contains(&there[0]) || !(v[2]..=v[3]).contains(&there[1]) {
            return vec![];
        }
        if let Some(Some(n)) = self.slider_of(i) {
            let t = self.fitting(n, t.v());
            self.write(vec![(n, Val::Num(t))]);
            return vec![];
        }
        let Some(text) = with_numbers(&latex, [None, Some(t)]) else { return vec![] };
        self.type_in(i, "latex", &text);
        vec![(i, "latex", text)]
    }

    /// The free points an object is made from, over any number of steps. None: something in between can't be carried, like a sum of points.
    fn made_from(&self, d: u32, out: &mut Vec<usize>, deep: u32) -> Option<()> {
        let def = &self.defs[d as usize];
        if deep > 64 || def.error.is_some() || def.item == usize::MAX {
            return None;
        }
        if def.params.is_none() {
            let free = self.slides(def.item) || (self.holds(def.item).is_some() && self.moves(def.item) == [true; 2]) || self.typed_point(d);
            if free && self.items[def.item].def == Some(d) {
                if !out.contains(&def.item) { out.push(def.item) }
                return Some(());
            }
            if self.plain_number(d) {
                return Some(());
            }
        }
        let a = def.ast.clone()?;
        let mut names = vec![];
        let mut bound = def.params.clone().unwrap_or_default().to_vec();
        names_in_order(&a, &mut bound, &mut |n| names.push(n));
        if !names.is_empty() && !matches!(*a, Ast::Extra(..) | Ast::Foreign(..) | Ast::Fn(..) | Ast::Call(..) | Ast::Called(..) | Ast::Dot(..)) {
            return None;
        }
        // a parallel goes along with its point only, not with the line it is parallel to
        let beside = match &*a {
            Ast::Extra(k, _) => crate::extra::ALL[*k].name,
            Ast::Foreign(w, _) => w,
            _ => "",
        };
        if matches!(beside, "parallel" | "perpendicular") && names.len() == 2 {
            names.remove(0);
        }
        names.into_iter().try_for_each(|n| self.made_from(n, out, deep + 1))
    }
    /// a point of two typed numbers, also one that is hidden
    fn typed_point(&self, d: u32) -> bool {
        let d = &self.defs[d as usize];
        d.ty == Ty::Point && matches!(d.ast.as_deref(), Some(Ast::Group(l)) if l.len() == 2 && l.iter().all(crate::grips::is_typed)) && self.items[d.item].json["dragMode"].as_str().is_none_or(|m| matches!(m, "AUTO" | "XY"))
    }

    /// the object on top under a place, if it can be carried
    pub fn carries(&mut self, x: f64, y: f64) -> Option<Carried> {
        if !self.names.geometry {
            return None;
        }
        let i = self.on_top(x, y)?;
        let mut from = vec![];
        self.made_from(self.items[i].def?, &mut from, 0)?;
        let points: Vec<(usize, P)> = from.into_iter().filter_map(|i| { let d = self.items[i].def?; self.fresh(d); let p = self.defs[d as usize].val.point(); Some((i, p.map(|n| n.v()))) }).collect();
        (!points.is_empty()).then_some(Carried { item: i, points })
    }
    /// points come before the rest, then what is pointed at, then what is near
    fn on_top(&mut self, x: f64, y: f64) -> Option<usize> {
        let v = self.viewport;
        if !(v[0]..=v[1]).contains(&x) || !(v[2]..=v[3]).contains(&y) {
            return None;
        }
        let view = View::new(self, 1.0);
        let at = view.pixel([x, y]);
        let mut order = objects::order(self);
        order.reverse();
        let mut nearest: Option<(f64, usize)> = None;
        for &i in &order {
            self.show(i);
            let Some(What::Points(l)) = self.shown[i].as_ref().map(|s| &s.what) else { continue };
            for (_, p) in l {
                let q = view.pixel(*p);
                let off = (q[0] - at[0]).hypot(q[1] - at[1]);
                if off <= REACH + 0.5 && nearest.is_none_or(|n| off < n.0 - 1e-6) { nearest = Some((off, i)) }
            }
        }
        if let Some((_, i)) = nearest {
            return Some(i);
        }
        for near in [false, true] {
            for &i in &order {
                if self.items[i].label_only { continue }
                let width = match self.part_value(i, "lineWidth") { Some(Val::Num(n)) => n.v(), _ => 2.5 };
                let reach = if near { REACH } else { width / 2.0 + 3.0 };
                let e = &self.items[i].json;
                let (fill, lines) = (e["fill"] != false && !near, e["lines"] != false);
                let yes = match self.shown[i].as_ref().map(|s| &s.what) {
                    Some(What::Objects(l)) => objects::is_drawn(e) && l.iter().any(|o| objects::touches(o, &view, width, at, reach)),
                    Some(What::Polygons(l)) => l.iter().any(|(_, p)| crate::frame::meets(p, [x, y], fill, lines.then_some(reach / view.unit))),
                    _ => false,
                };
                if yes { return Some(i) }
            }
        }
        None
    }

    /// Everything goes as far as the mouse has gone. One point alone doesn't leave the paper; several may.
    pub fn carry(&mut self, by: P) -> Vec<Rewritten> {
        let Some(c) = self.carried.clone() else { return vec![] };
        let (half, v) = (self.half_pixel(), self.viewport);
        let alone = c.points.len() == 1;
        let mut out = vec![];
        for (i, p) in c.points {
            let to = [p[0] + by[0], p[1] + by[1]];
            if self.slides(i) {
                out.extend(self.slide_to(i, to));
                continue;
            }
            if matches!(self.holds(i), Some(Hold::Sides(_))) {
                out.extend(self.drag(i, to));
                continue;
            }
            let to = if alone { [to[0].clamp(v[0], v[1]), to[1].clamp(v[2], v[3])] } else { to };
            let Some(d) = self.items[i].def else { continue };
            self.write(vec![(d, Val::Point([0, 1].map(|k| literal_or_float(short(to[k], half[k])))))]);
        }
        out
    }
}

/// what stands before the last comma in the brackets of glider(...)
fn first_part(latex: &str) -> Option<&str> {
    let open = latex.find('(')? + 1;
    let (mut deep, mut comma) = (0, None);
    for (k, c) in latex[open..].char_indices() {
        match c {
            ')' if deep == 0 => break,
            '(' | '[' | '{' => deep += 1,
            ')' | ']' | '}' => deep -= 1,
            ',' if deep == 0 => comma = Some(open + k),
            _ => {}
        }
    }
    comma.map(|k| &latex[open..k])
}
fn corner_point(v: &Val, t: f64) -> P {
    let p: Vec<P> = shapes::points(v).iter().map(|p| p.map(|n| n.v())).collect();
    let (k, part) = (t.floor() as usize, t - t.floor());
    let (a, b) = (p[k % p.len()], p[(k + 1) % p.len()]);
    [a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part]
}

/// which number brings a point on the object nearest to a place, and how long one step of 1 is
fn nearest(v: &Val, to: P) -> Option<(f64, f64)> {
    let kind = if let Val::Thing(d) = v { d.shape() } else { None };
    let p: Vec<P> = shapes::points(v).iter().map(|p| p.map(|n| n.v())).collect();
    let on = |a: P, b: P| {
        let d = [b[0] - a[0], b[1] - a[1]];
        let long = d[0] * d[0] + d[1] * d[1];
        (((to[0] - a[0]) * d[0] + (to[1] - a[1]) * d[1]) / long, long.sqrt())
    };
    let (t, long) = match kind {
        Some(Thing::Circle) => ((to[1] - p[0][1]).atan2(to[0] - p[0][0]).rem_euclid(2.0 * PI) / (2.0 * PI), 2.0 * PI * shapes::radius(v).v().abs()),
        Some(Thing::Arc) => {
            let a = Arc::of(v);
            if a.flat {
                let (t, long) = on(p[0], p[2]);
                (t.clamp(0.0, 1.0), long)
            } else {
                // as far round as the arc goes, or the nearer end
                let turn = (((to[1] - a.center[1]).atan2(to[0] - a.center[0]) - a.start) * a.sweep.signum()).rem_euclid(2.0 * PI);
                let all = a.sweep.abs();
                (if turn <= all { turn / all } else if turn - all < 2.0 * PI - turn { 1.0 } else { 0.0 }, a.radius * all)
            }
        }
        Some(Thing::Line) => on(p[0], p[1]),
        Some(Thing::Ray) => { let (t, long) = on(p[0], p[1]); (t.max(0.0), long) }
        None if p.len() > 2 => {
            let mut best: Option<(f64, f64, f64)> = None;
            for k in 0..p.len() {
                let (a, b) = (p[k], p[(k + 1) % p.len()]);
                let (t, long) = on(a, b);
                let t = t.clamp(0.0, 1.0);
                let off = (a[0] + (b[0] - a[0]) * t - to[0]).hypot(a[1] + (b[1] - a[1]) * t - to[1]);
                if best.is_none_or(|b| off < b.0) { best = Some((off, k as f64 + t, long)) }
            }
            let (_, t, long) = best?;
            (t, long)
        }
        _ if p.len() == 2 => { let (t, long) = on(p[0], p[1]); (t.clamp(0.0, 1.0), long) }
        _ => return None,
    };
    (t.is_finite() && long > 0.0).then_some((t, long))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value as Json};

    /// tests/shapes-drag.json: every kind of object and point on one, dragged four ways on the real page (tools/shapes-drag.mjs)
    #[test]
    fn objects_are_dragged_as_in_desmos() {
        let cases: Vec<Json> = serde_json::from_str(include_str!("../tests/shapes-drag.json")).unwrap();
        let mut bad = vec![];
        for c in &cases {
            let n = |k: &str, i: usize| c[k][i].as_f64().unwrap();
            let high = 10.0 * n("size", 1) / n("size", 0);
            let list: Json = c["list"].as_array().unwrap().iter().enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "color": "#2d70b3", "latex": l, "folderId": if l.as_str().unwrap().contains("token") { objects::FOLDER } else { "" } })).collect();
            let state = json!({ "graph": { "product": "geometry-calculator", "degreeMode": true, "viewport": { "xmin": -10, "xmax": 10, "ymin": -high, "ymax": high } }, "expressions": { "list": list } });
            let mut g = Graph::load(&state, (n("size", 0), n("size", 1))).unwrap();
            let scene = crate::scene::Scene::new(&g, (vec![[None; 3]; g.items.len()], vec![]), 1.0);
            let mut p = crate::mouse::Player::new(scene);
            p.picture(&mut g);
            p.step(&mut g, &json!(["move", n("at", 0), n("at", 1)]));
            let cursor = p.cursor == crate::mouse::Cursor::Move;
            p.step(&mut g, &json!(["down"]));
            for k in 1..=5 {
                p.step(&mut g, &json!(["move", n("at", 0) + n("by", 0) * k as f64 / 5.0, n("at", 1) + n("by", 1) * k as f64 / 5.0]));
            }
            p.step(&mut g, &json!(["up"]));
            // the numbers in all formulas, those of points as they are now
            let numbers = |l: &str| -> Vec<f64> { l.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).filter_map(|w| w.parse().ok()).collect() };
            for (i, want) in c["after"].as_array().unwrap().iter().enumerate() {
                let Some(d) = g.items[i].def else { continue };
                g.fresh(d);
                let mut now = g.items[i].json["latex"].as_str().unwrap().to_string();
                let moved = matches!(g.defs[d as usize].ast.as_deref(), Some(Ast::Group(l)) if l.iter().all(crate::grips::is_typed)) || g.defs[d as usize].fixed;
                if moved {
                    if let Val::Point(p) = &g.defs[d as usize].val { now = format!("{}{}", now.split('=').next().unwrap(), crate::print::latex(&Val::Point(*p))) }
                }
                if let (true, Val::Num(n)) = (g.plain_number(d), &g.defs[d as usize].val) { now = format!("a={}", n.v()) }
                let (a, b) = (numbers(&now), numbers(want.as_str().unwrap()));
                // 30 pixels are 0.4918 here: 2.5082 lies exactly half a pixel from 2.5, and the last bit decides whether that is near enough
                let near = if c["by"][1] == 30 { 0.0101 } else { 1e-9 };
                if a.len() != b.len() || a.iter().zip(&b).any(|(a, b)| (a - b).abs() > near) {
                    bad.push(format!("{} {}: {now}, Desmos {want}", c["name"], c["by"]));
                }
            }
            // (how far depends on how many of the quick steps the page saw)
            if (g.viewport[0] == -10.0) != (c["left"] == -10) {
                bad.push(format!("{} {}: the paper is at {}, Desmos {}", c["name"], c["by"], g.viewport[0], c["left"]));
            }
            if cursor != (c["cursor"] == "move") {
                bad.push(format!("{} {}: the cursor is {:?}, Desmos {}", c["name"], c["by"], p.cursor, c["cursor"]));
            }
        }
        assert!(bad.is_empty(), "{}\n{}", bad.len(), bad.join("\n"));
    }
}
