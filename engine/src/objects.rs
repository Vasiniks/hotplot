//! How the objects of the geometry calculator look: segments, lines, rays, vectors, circles, arcs and the marks of angles, with their labels.
//! Every number here was measured on the real page (tools/shapes-paper.mjs shows both beside each other).
use super::{dashes, faint, Dash, Label, Scene, Sheet, View};
use crate::curves::Shape;
use crate::frame::What;
use crate::graph::Graph;
use crate::labels;
use crate::shapes::{self, Arc};
use crate::value::{Thing, Ty, Val};
use crate::words::Text;
use std::f64::consts::PI;

type P = [f64; 2];
type Lines = Vec<Vec<P>>;

/// the folder the tools of the page put everything into
pub const FOLDER: &str = "**dcg_geo_folder**";
/// how large the mark of an angle is, how long its sides are, and how far from its corner a label begins: beside an arc, beside a right angle
const MARK: f64 = 20.0;
const SIDE: f64 = 30.0;
const BESIDE: [f64; 2] = [24.0, 27.3];
/// from a segment to its label
const OFF: f64 = 5.0;

/// one object of an item; `index` counts from 0 in its list
pub struct Object {
    pub index: u32,
    /// None: a segment
    pub kind: Option<Thing>,
    pub val: Val,
}

impl Object {
    pub fn name(&self) -> &'static str {
        match self.kind {
            Some(Thing::Line) => "line",
            Some(Thing::Ray) => "ray",
            Some(Thing::Vector) => "vector",
            Some(Thing::Circle) => "circle",
            Some(Thing::Arc) => "arc",
            Some(Thing::Corner) => "angle",
            Some(Thing::Turning) => "directed angle",
            _ => "segment",
        }
    }
}

/// what an item with objects shows; None: it has none, or they are undefined
pub fn of(ty: Ty, v: &Val) -> Option<Vec<Object>> {
    let kind = match ty {
        Ty::Segment | Ty::Segments => None,
        Ty::Thing(t) | Ty::Things(t) if shapes::is_shape(t) => Some(t),
        _ => return None,
    };
    let one = |k: usize, v: Val| {
        let whole = match &v {
            Val::Thing(d) => (0..kind.and_then(shapes::size).unwrap_or(0)).all(|i| d.fact(i).v().is_finite()),
            v => shapes::points(v).iter().flatten().all(|n| n.v().is_finite()),
        };
        // a line through one point twice goes nowhere
        let p = shapes::points(&v);
        let nowhere = matches!(kind, Some(Thing::Line | Thing::Ray)) && p[0] == p[1];
        (whole && !nowhere).then_some(Object { index: k as u32, kind, val: v })
    };
    Some(match v {
        Val::Polygons(_) | Val::Things(_) => (0..v.len()).filter_map(|k| one(k, v.at(k))).collect(),
        v => one(0, v.clone()).into_iter().collect(),
    })
}

/// In the page's folder areas lie below lines, lines below the marks of angles, points on top; everything else is in the order of the list, below them.
fn layer(g: &mut Graph, i: usize) -> u8 {
    if g.items[i].json["folderId"] != FOLDER {
        return 0;
    }
    g.show(i);
    match g.shown[i].as_ref().map(|s| &s.what) {
        Some(What::Polygons(_)) => 1,
        Some(What::Objects(l)) if l.first().is_none_or(|o| !is_mark(o.kind)) => 2,
        Some(What::Objects(_)) => 3,
        _ => 4,
    }
}
pub fn order(g: &mut Graph) -> Vec<usize> {
    let mut all = g.order();
    if !g.names.geometry {
        return all;
    }
    all.sort_by_cached_key(|&i| layer(g, i));
    all
}

fn is_mark(t: Option<Thing>) -> bool {
    matches!(t, Some(Thing::Corner | Thing::Turning))
}
/// half of the way up, as browsers' Math.round
fn whole(x: f64) -> f64 {
    (x + 0.5).floor()
}
fn along(p: P, angle: f64, far: f64) -> P {
    [p[0] + far * angle.cos(), p[1] + far * angle.sin()]
}

/// the part of a line that lies in a box: between which parts of the way from a to b
fn within(a: P, b: P, (mut from, mut to): (f64, f64), [left, top, right, bottom]: [f64; 4]) -> Option<[P; 2]> {
    let d = [b[0] - a[0], b[1] - a[1]];
    for k in 0..2 {
        let (low, high) = ([left, top][k], [right, bottom][k]);
        if d[k] == 0.0 {
            if a[k] < low || a[k] > high { return None }
            continue;
        }
        let (x, y) = ((low - a[k]) / d[k], (high - a[k]) / d[k]);
        (from, to) = (from.max(x.min(y)), to.min(x.max(y)));
    }
    let at = |t: f64| [a[0] + d[0] * t, a[1] + d[1] * t];
    (from <= to).then(|| [at(from), at(to)])
}

/// round about a centre, on the screen: `sweep` positive with the clock. Only what comes near the box, in steps too small to be seen.
fn round(center: P, r: f64, start: f64, sweep: f64, b: [f64; 4]) -> Lines {
    let mut out: Lines = vec![vec![along(center, start, r)]];
    // a step whose bow is a fiftieth of a pixel high
    let fine = if r > 0.02 { 2.0 * (1.0 - 0.02 / r).acos() } else { PI };
    let mut todo = vec![(start, sweep)];
    while let Some((from, by)) = todo.pop() {
        if by.abs() > PI / 4.0 {
            todo.extend([(from + by / 2.0, by / 2.0), (from, by / 2.0)]);
            continue;
        }
        let (p, q) = (along(center, from, r), along(center, from + by, r));
        let bow = r * (1.0 - (by / 2.0).cos());
        let away = (0..2).any(|k| p[k].min(q[k]) - bow > b[k + 2] || p[k].max(q[k]) + bow < b[k]);
        if away {
            if out.last().is_some_and(|l| l.len() == 1) { out.pop(); }
            out.push(vec![q]);
        } else if by.abs() > fine {
            todo.extend([(from + by / 2.0, by / 2.0), (from, by / 2.0)]);
        } else {
            out.last_mut().unwrap().push(q);
        }
    }
    if out.len() > 1 && out.last().is_some_and(|l| l.len() == 1) { out.pop(); }
    out
}

/// two nested triangles, so that wide lines leave no hole: `back` is the direction from the tip into the arrow
fn arrow(tip: P, back: f64, long: f64, less: f64) -> Lines {
    let one = |open: f64, long: f64| vec![tip, along(tip, back - open, long), along(tip, back + open, long), tip];
    vec![one(PI / 9.0, long), one(PI / 18.0, (long - less).max(0.0))]
}

/// an object on the screen, in pixels
#[derive(Default)]
struct Look {
    /// where dashes are cut, if there are any
    lines: Lines,
    /// the same width and opacity, never dashed
    solid: Lines,
    /// the area and the sides of an angle, faint
    area: Vec<P>,
    sides: Lines,
}

fn look(o: &Object, v: &View, width: f64, scale: f64) -> Look {
    let b = [-width, -width, v.width + width, v.height + width];
    let p: Vec<P> = shapes::points(&o.val).iter().map(|p| v.pixel(p.map(|n| n.v()))).collect();
    let fact = |k: usize| if let Val::Thing(d) = &o.val { d.fact(k).v() } else { f64::NAN };
    let cut = |t: (f64, f64)| within(p[0], p[1], t, b).map(|l| l.to_vec()).into_iter().collect::<Lines>();
    let mut out = Look::default();
    match o.kind {
        Some(Thing::Line) => out.lines = cut((f64::NEG_INFINITY, f64::INFINITY)),
        Some(Thing::Ray) => out.lines = cut((0.0, f64::INFINITY)),
        Some(Thing::Vector) => {
            out.lines = cut((0.0, 1.0));
            let back = (p[0][1] - p[1][1]).atan2(p[0][0] - p[1][0]);
            if p[0] != p[1] {
                out.solid = arrow(p[1], back, 5.2 * width, 2.0 * scale);
            }
        }
        Some(Thing::Circle) => out.lines = round(p[0], (fact(2).abs() * v.unit).max(0.001), 0.0, 2.0 * PI, b),
        Some(Thing::Arc) => {
            let a = Arc::of(&o.val);
            out.lines = if a.flat || !a.radius.is_finite() { within(p[0], p[2], (0.0, 1.0), b).map(|l| l.to_vec()).into_iter().collect() } else { round(v.pixel(a.center), a.radius * v.unit, -a.start, -a.sweep, b) };
        }
        Some(Thing::Corner | Thing::Turning) => {
            // on the screen up is less: angles go the other way
            let (c, from, sweep) = (p[0], -fact(2), -fact(3));
            let (r, side) = (MARK * scale, SIDE * scale);
            out.sides = vec![vec![along(c, from, side), c, along(c, from + sweep, side)]];
            if o.kind == Some(Thing::Corner) && is_right(fact(3)) {
                let (a, z) = (along(c, from, r), along(c, from + sweep, r));
                out.solid = vec![vec![a, [a[0] + z[0] - c[0], a[1] + z[1] - c[1]], z]];
            } else {
                out.solid = round(c, r, from, sweep, [f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY]);
            }
            if o.kind == Some(Thing::Corner) {
                out.area = std::iter::once(c).chain(out.solid[0].iter().copied()).collect();
            } else {
                // the arrow leans to the inside
                let way = if sweep < 0.0 { 1.0 } else { -1.0 };
                let long = (0.625 * MARK * sweep.abs()).clamp(5.0, 10.0) * scale;
                let end = from + sweep;
                out.solid.extend(arrow(along(c, end, r), end + way * (PI / 2.0 + 0.25), long, 2.0 * scale));
            }
        }
        _ => {
            out.lines = cut((0.0, 1.0));
            // a point drawn as a segment is still there
            if p[0] == p[1] && out.lines.len() == 1 { out.lines = vec![vec![p[0], [p[0][0] + 0.001, p[0][1]]]]; }
        }
    }
    out
}
fn is_right(sweep: f64) -> bool {
    (sweep.abs() - PI / 2.0).abs() < 1e-9
}
fn screen(l: &Lines) -> Vec<Vec<[f32; 2]>> {
    l.iter().map(|l| l.iter().map(|p| p.map(|x| x.clamp(-1e6, 1e6) as f32)).collect()).collect()
}

/// a number with at most so many digits behind the point; half is rounded up, as `toFixed` does
fn short(x: f64, digits: usize) -> String {
    let by = 10f64.powi(digits as i32);
    let exact = format!("{:.60}", x.abs());
    let (from, rest) = exact.split_at(exact.find('.').unwrap() + 1 + digits);
    let mut n = from.replace('.', "").parse::<f64>().unwrap_or(f64::NAN);
    if rest.as_bytes()[0] >= b'5' { n += 1.0; }
    let s = format!("{:.digits$}", n / by);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if x < 0.0 && s != "0" { format!("-{s}") } else { s.to_string() }
}
/// what stands beside an angle if nothing else was written
pub fn measured(v: &Val, degrees: bool) -> String {
    let a = shapes::measure(v);
    if degrees { format!("{}°", short(a, 1)) } else { short(a * (PI / 180.0), 2) }
}

/// Is something of the object this near to a place (pixels)? For an angle its area counts, too.
pub fn touches(o: &Object, v: &View, width: f64, at: P, reach: f64) -> bool {
    let l = look(o, v, width, 1.0);
    let near = |a: P, b: P| {
        let d = [b[0] - a[0], b[1] - a[1]];
        let long = d[0] * d[0] + d[1] * d[1];
        let t = if long > 0.0 { (((at[0] - a[0]) * d[0] + (at[1] - a[1]) * d[1]) / long).clamp(0.0, 1.0) } else { 0.0 };
        (a[0] + t * d[0] - at[0]).hypot(a[1] + t * d[1] - at[1]) <= reach
    };
    let inside = l.area.iter().enumerate().filter(|&(k, a)| { let b = l.area[(k + 1) % l.area.len()]; (a[1] > at[1]) != (b[1] > at[1]) && at[0] < a[0] + (at[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) }).count() % 2 == 1;
    inside || l.lines.iter().chain(&l.solid).any(|l| l.windows(2).any(|p| near(p[0], p[1])))
}

/// is it drawn at all?
pub fn is_drawn(e: &serde_json::Value) -> bool {
    e["lines"] != false || e["fill"] == true
}

impl Scene {
    pub(super) fn objects(&mut self, g: &mut Graph, i: usize, v: &View, sheet: &mut Sheet, all: &[Object]) {
        if !is_drawn(&g.items[i].json) {
            return;
        }
        let color = self.colors(g, i);
        let (outer, width) = (self.number(g, i, "lineOpacity", 1.0), self.number(g, i, "lineWidth", 2.5));
        let how = Dash::of(&g.items[i].json);
        for o in all {
            let k = o.index as usize;
            let w = width.at(k) * self.look.wide() * self.scale;
            if !(w > 0.0) {
                continue;
            }
            let mark = is_mark(o.kind);
            let l = look(o, v, if how == Dash::Dotted && !mark { 2.0 * w } else { w }, self.scale);
            let l = if how == Dash::Dotted && o.kind == Some(Thing::Vector) { Look { solid: look(o, v, w, self.scale).solid, ..l } } else { l };
            if mark {
                let area: Vec<[f32; 2]> = l.area.iter().map(|p| p.map(|x| x as f32)).collect();
                if area.len() > 2 {
                    self.shape(&area, sheet, faint(color(k), 0.4));
                }
            }
            let c = faint(color(k), if mark { 1.0 } else { outer.at(k) });
            if let (Some(held), false) = (self.lit(i, o.index), mark) {
                self.under(&screen(&l.lines), v, w, held, sheet, c);
            }
            let mut pieces = screen(&l.lines);
            let mut wide = w as f32;
            if how != Dash::Solid && !pieces.is_empty() {
                (pieces, wide) = dashes(pieces, how, w, Shape::Path, v, self.scale, 0.0);
            }
            if wide == w as f32 {
                pieces.extend(screen(&l.solid));
            } else if !l.solid.is_empty() {
                self.drawn(&screen(&l.solid), v, w as f32, sheet, c);
            }
            if !pieces.is_empty() {
                self.drawn(&pieces, v, wide, sheet, c);
            }
            if mark {
                let all: Lines = l.solid.into_iter().chain(l.sides).collect();
                self.drawn(&screen(&all), v, (1.5 * self.look.wide() * self.scale) as f32, sheet, faint(color(k), 0.2));
            }
        }
    }

    /// Segments with a label carry it on their right side, or above; without words it is their length. An angle always shows how wide it is, unless
    /// that was switched off. The other objects have none.
    pub(super) fn object_labels(&mut self, g: &mut Graph, i: usize, v: &View) -> Vec<Label> {
        let e = &g.items[i].json;
        let (shown, written) = (e["showLabel"] == true, e["label"].as_str().unwrap_or("").to_string());
        let angles = e["showAngleLabel"] != false;
        if !is_drawn(e) || g.items[i].hidden {
            return vec![];
        }
        let around = if e["suppressTextOutline"] == true { 0.0 } else { (3.0 * self.scale) as f32 };
        let degrees = g.degrees || g.graph["measureAnglesInDegrees"] == true;
        let Some(What::Objects(all)) = g.shown[i].as_ref().map(|s| &s.what) else { return vec![] };
        let all = all.clone();
        let (size, turn, color) = (self.number(g, i, "labelSize", 1.0), self.number(g, i, "labelAngle", 0.0), self.colors(g, i));
        let mut out = vec![];
        for o in all.iter() {
            let (k, mark) = (o.index as usize, is_mark(o.kind));
            if !(mark && angles || o.kind.is_none() && shown) {
                continue;
            }
            let text = if shown && !written.is_empty() { g.label_text(&written, k) } else if mark { measured(&o.val, degrees) } else { short(shapes::length(&o.val), 2) };
            let size = Some(size.at(k)).filter(|s| !s.is_nan()).unwrap_or(1.0) * 17.6 * self.look.letters * if self.look.projector { 1.2 } else { 1.0 };
            if !(size > 0.0) || text.trim().is_empty() {
                continue;
            }
            let [w, h] = labels::round_size_of(&text, size);
            let p: Vec<P> = shapes::points(&o.val).iter().map(|p| v.pixel(p.map(|n| n.v())).map(|x| x / self.scale)).collect();
            let screen = [v.width / self.scale, v.height / self.scale];
            // where the label hangs, and from there to its middle
            let (at, middle) = if mark {
                let Val::Thing(d) = &o.val else { continue };
                beside_corner(p[0], [d.fact(2).v(), d.fact(3).v()], [w, h])
            } else {
                beside_segment(p[0], p[1], [w, h], screen)
            };
            if !(-w - h..=screen[0] + w + h).contains(&at[0]) || !(-w - h..=screen[1] + w + h).contains(&at[1]) {
                continue;
            }
            let angle = Some(turn.at(k)).filter(|a| a.is_finite()).unwrap_or(0.0);
            let halo = [self.look.paper[0], self.look.paper[1], self.look.paper[2]];
            out.push(Label { who: (i, k as u64), x: at[0], y: at[1], w, h, some: vec![(middle[0], middle[1])], text: Text { text, size: size as f32, angle: angle as f32, color: color(k), around, halo, math: false, part: [0; 2] }, field: false });
        }
        out
    }
}

/// the upper left corner, and from there to the middle
fn beside_corner(c: P, [start, sweep]: P, [w, h]: P) -> (P, P) {
    let near = BESIDE[is_right(sweep) as usize];
    let t = start + sweep / 2.0;
    let far = near + (w / 2.0).hypot(h / 2.0);
    let up = (-far * t.sin()).clamp(-near - h / 2.0, near + h / 2.0);
    ([whole(c[0] + far * t.cos() - w / 2.0), whole(c[1] + up - h / 2.0)], [w / 2.0, h / 2.0])
}
/// the place on the segment, and from there to the middle
fn beside_segment(a: P, b: P, [w, h]: P, screen: P) -> (P, P) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let (flat, steep) = (d[1].abs() < 0.05 * d[0].abs(), d[0].abs() < 0.5 * d[1].abs());
    let long = d[0].hypot(d[1]);
    // to its right side
    let n = if long > 0.0 { [-d[1] / long, d[0] / long] } else { [0.0, 1.0] };
    let middle = if flat {
        [0.0, -(OFF * n[1].abs() + w / 2.0 * (n[0] / n[1]).abs() + h / 2.0)]
    } else if steep {
        [OFF * n[0].abs() + h / 2.0 * (n[1] / n[0]).abs() + w / 2.0, 0.0]
    } else {
        // a level or upright one has no corner of the label beside it
        let side = |n: f64, long: f64| OFF * n + if n < 0.0 { -long / 2.0 } else { long / 2.0 };
        [side(n[0], w), side(n[1], h)]
    };
    // in the middle of the segment, or elsewhere if the label isn't on the screen there
    let at = |t: f64| [whole(a[0] + d[0] * t), whole(a[1] + d[1] * t)];
    let seen = |t: f64| {
        let p = at(t);
        let part = |k: usize, long: f64| (p[k] + middle[k] + long / 2.0).min(screen[k]) - (p[k] + middle[k] - long / 2.0).max(0.0);
        (part(0, w).clamp(0.0, w) * part(1, h).clamp(0.0, h)) / (w * h)
    };
    let mut best = (0.5, 0.0);
    for t in [0.5, 0.4, 0.6, 0.2, 0.8] {
        let s = seen(t);
        if s > best.1 + 1e-9 { best = (t, s); }
        if s > 1.0 - 1e-9 { break; }
    }
    (at(best.0), middle)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// recorded on the real page with its tools: everything has a value and is drawn, areas first, points last
    #[test]
    fn what_the_tools_make_is_drawn() {
        for (text, kinds) in [(include_str!("../../tests/graphs/geometry-tools.json"), 9), (include_str!("../../tests/graphs/geometry-moves.json"), 4)] {
            let mut g = Graph::load(&serde_json::from_str(text).unwrap(), (1220.0, 606.0)).unwrap();
            let frame = g.frame();
            let drawn = frame["items"].as_array().unwrap();
            for i in 0..g.items.len() {
                let Some(d) = g.items[i].def.map(|d| &g.defs[d as usize]) else { continue };
                assert!(d.error.is_none() && d.failed.is_none(), "{}: {:?}", g.items[i].json["latex"], d.error);
                let function = d.params.is_some();
                assert!(function || drawn.iter().any(|j| j["item"] == g.items[i].id.as_str()) || g.items[i].hidden, "{} is not drawn", g.items[i].json["latex"]);
            }
            let mut seen: Vec<&str> = drawn.iter().map(|j| j["kind"].as_str().unwrap()).collect();
            assert_eq!(seen.last(), Some(&"point"));
            seen.sort();
            seen.dedup();
            assert!(seen.len() >= kinds, "{seen:?}");
        }
    }

    #[test]
    fn numbers_beside_objects() {
        for (x, digits, text) in [(12.345, 2, "12.35"), (1.005, 2, "1"), (0.125, 2, "0.13"), (0.004, 2, "0"), (-57.76, 1, "-57.8"), (-0.02, 1, "0"), (2.5e12, 2, "2500000000000"), (99.999, 2, "100")] {
            assert_eq!(short(x, digits), text);
        }
    }

    /// tests/shapes-labels.json: where the real page puts them, for all directions, sizes and segments partly out of sight
    #[test]
    fn labels_stand_as_in_desmos() {
        let all: Vec<serde_json::Value> = serde_json::from_str(include_str!("../tests/shapes-labels.json")).unwrap();
        let mut bad = vec![];
        for c in &all {
            let n = |k: &str| c[k].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect::<Vec<_>>();
            let px = |x: f64, y: f64| [610.0 + 61.0 * x, 303.0 - 61.0 * y];
            let (p, size, at) = (n("points"), c["size"].as_f64().unwrap(), n("at"));
            let text = c["text"].as_str().unwrap();
            let [w, h] = labels::round_size_of(text, size * 17.6);
            let (a, m) = if c["kind"] == "segment" {
                beside_segment(px(p[0], p[1]), px(p[2], p[3]), [w, h], [1220.0, 606.0])
            } else {
                let turn = (p[5] - p[3]).atan2(p[4] - p[2]);
                let from = (p[1] - p[3]).atan2(p[0] - p[2]);
                let mut s = turn - from;
                if s <= -PI { s += 2.0 * PI }
                if s > PI { s -= 2.0 * PI }
                beside_corner(px(p[2], p[3]), [from, if (s.abs() - PI / 2.0).abs() < 1e-5 { PI / 2.0 * s.signum() } else { s }], [w, h])
            };
            let mine = [a[0] + m[0] - w / 2.0, a[1] + m[1] - h / 2.0];
            if (mine[0] - at[0]).abs() > 0.02 || (mine[1] - at[1]).abs() > 0.02 {
                bad.push(format!("{c}: {mine:?} {w}x{h}"));
            }
        }
        assert!(bad.len() * 50 <= all.len(), "{} of {}\n{}", bad.len(), all.len(), bad.join("\n"));
    }
}
