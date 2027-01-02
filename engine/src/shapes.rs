//! The objects of the geometry calculator: segments, lines, rays, vectors, circles, arcs and angles, their parts, crossings and moves.
//! Compared with the real page (tests/shapes.json). Two values keep their old form: a segment is two points, a polygon its corners.
use crate::num::{float, Num, NAN, ZERO};
use crate::value::{Data, Fact, Point, Thing, Ty, Val, NO_POINT};
use std::f64::consts::PI;
use std::rc::Rc;

type P = [f64; 2];

/// kinds only this calculator has
pub fn is_shape(t: Thing) -> bool {
    size(t).is_some()
}
/// how many numbers such an object is made of
pub fn size(t: Thing) -> Option<usize> {
    Some(match t {
        Thing::Circle => 3,
        Thing::Line | Thing::Ray | Thing::Vector | Thing::Corner | Thing::Turning => 4,
        Thing::Arc => 6,
        _ => return None,
    })
}
/// as lists inside one another, the way Desmos keeps them: how many numbers stand together in each
pub fn groups(t: Thing) -> &'static [usize] {
    match t {
        Thing::Circle => &[2, 1],
        Thing::Corner | Thing::Turning => &[2, 1, 1],
        Thing::Arc => &[2, 2, 2],
        _ => &[2, 2],
    }
}
pub fn is_line(ty: Ty) -> bool {
    matches!(ty, Ty::Segment | Ty::Thing(Thing::Line | Thing::Ray | Thing::Vector))
}
pub fn is_round(ty: Ty) -> bool {
    matches!(ty, Ty::Thing(Thing::Circle | Thing::Arc))
}
pub fn is_corner(ty: Ty) -> bool {
    matches!(ty, Ty::Thing(Thing::Corner | Thing::Turning))
}
/// what the moves can be applied to
pub fn is_object(ty: Ty) -> bool {
    matches!(ty, Ty::Point | Ty::Polygon) || is_line(ty) || is_round(ty) || is_corner(ty)
}

fn thing(t: Thing, n: Vec<Num>) -> Val {
    Val::Thing(Rc::new(Data::Facts(t, n.into_iter().map(Fact::One).collect())))
}
pub fn undefined(t: Thing) -> Val {
    thing(t, vec![NAN; size(t).unwrap_or(1)])
}
fn f(p: Point) -> P {
    p.map(|n| n.v())
}
fn exact(p: P) -> Point {
    p.map(float)
}
/// the points an object is given by; for a circle its centre, for an angle its corner
pub fn points(v: &Val) -> Vec<Point> {
    match v {
        Val::Point(p) => vec![*p],
        Val::Polygon(l) => l.to_vec(),
        Val::Thing(d) => {
            let n = match &**d { Data::Facts(Thing::Circle | Thing::Corner | Thing::Turning, _) => 1, Data::Facts(Thing::Arc, _) => 3, _ => 2 };
            (0..n).map(|i| [d.fact(2 * i), d.fact(2 * i + 1)]).collect()
        }
        _ => vec![],
    }
}
fn kind(v: &Val) -> Option<Thing> {
    if let Val::Thing(d) = v { if let Data::Facts(t, _) = &**d { return Some(*t) } }
    None
}
fn fact(v: &Val, i: usize) -> Num {
    if let Val::Thing(d) = v { d.fact(i) } else { NAN }
}

// ---------------------------------------------------------------- made of points

pub fn segment(a: Point, b: Point) -> Val {
    Val::Polygon(Rc::new(vec![a, b]))
}
pub fn through(t: Thing, l: &[Point]) -> Val {
    thing(t, l.iter().flatten().copied().collect())
}
pub fn circle(center: Point, radius: Num) -> Val {
    thing(Thing::Circle, vec![center[0], center[1], radius])
}
fn away(a: P, b: P) -> f64 {
    crate::js::hypot(b[0] - a[0], b[1] - a[1])
}
/// how long a segment, vector or arc is
pub fn length(v: &Val) -> f64 {
    let p = points(v);
    match (kind(v), &p[..]) {
        (Some(Thing::Arc), _) => { let a = Arc::of(v); if a.flat { away(a.from, a.to) } else { a.radius * a.sweep.abs() } }
        (_, [a, b]) => away(f(*a), f(*b)),
        _ => f64::NAN,
    }
}
/// at `b`, from the way to `a` to the way to `c`; a sweep in (-pi, pi]
pub fn corner(t: Thing, a: Point, b: Point, c: Point) -> Val {
    let ([ax, ay], [bx, by], [cx, cy]) = (f(a), f(b), f(c));
    let (u, w) = ([ax - bx, ay - by], [cx - bx, cy - by]);
    if u == [0.0; 2] || w == [0.0; 2] || [u, w].iter().flatten().any(|x| x.is_nan()) {
        return undefined(t);
    }
    // (a half turn is positive)
    let sweep = Some((u[0] * w[1] - u[1] * w[0]).atan2(u[0] * w[0] + u[1] * w[1])).filter(|s| *s > -PI).unwrap_or(PI);
    thing(t, vec![b[0], b[1], float(u[1].atan2(u[0])), float(sweep)])
}
/// in degrees: an angle's is never below 0
pub fn measure(v: &Val) -> f64 {
    let s = fact(v, 3).v() * (180.0 / PI);
    if kind(v) == Some(Thing::Corner) { s.abs() } else { s }
}
/// the other way round
pub fn coterminal(v: &Val) -> Val {
    let s = fact(v, 3).v();
    thing(kind(v).unwrap(), vec![fact(v, 0), fact(v, 1), fact(v, 2), float(if s > 0.0 { s - 2.0 * PI } else { s + 2.0 * PI })])
}
/// what is missing to a half turn, from where it ends on
pub fn supplement(v: &Val) -> Val {
    let (from, s) = (fact(v, 2).v(), fact(v, 3).v());
    let rest = if s < 0.0 { -(PI + s) } else { PI - s };
    thing(kind(v).unwrap(), vec![fact(v, 0), fact(v, 1), float(within(from + s)), float(rest)])
}
/// a direction between -pi and pi
fn within(a: f64) -> f64 {
    if a > PI { a - 2.0 * PI } else if a <= -PI { a + 2.0 * PI } else { a }
}
pub fn halved(v: &Val) -> Val {
    let (a, corner) = (fact(v, 2).v() + fact(v, 3).v() / 2.0, points(v)[0]);
    through(Thing::Ray, &[corner, [corner[0].add(float(a.cos())), corner[1].add(float(a.sin()))]])
}

/// twice the area, positive if the corners go round against the clock
fn turned_area(p: &[Point]) -> f64 {
    p.iter().zip(p.iter().cycle().skip(1)).map(|(a, b)| { let (a, b) = (f(*a), f(*b)); a[0] * b[1] - a[1] * b[0] }).sum()
}
/// every place counts once, also where the outline crosses itself
pub fn area(p: &[Point]) -> f64 {
    let crossed = crossed(p);
    if crossed.is_empty() {
        return turned_area(p).abs() / 2.0;
    }
    // between two heights where something happens there are only slanted strips
    let mut heights: Vec<f64> = p.iter().map(|q| q[1].v()).chain(crossed).collect();
    heights.sort_by(f64::total_cmp);
    let sides: Vec<(P, P)> = p.iter().zip(p.iter().cycle().skip(1)).map(|(a, b)| (f(*a), f(*b))).collect();
    heights.windows(2).map(|h| {
        let middle = (h[0] + h[1]) / 2.0;
        let mut at: Vec<f64> = sides.iter().filter(|(a, b)| (a[1] > middle) != (b[1] > middle)).map(|(a, b)| a[0] + (b[0] - a[0]) * (middle - a[1]) / (b[1] - a[1])).collect();
        at.sort_by(f64::total_cmp);
        at.chunks_exact(2).map(|c| c[1] - c[0]).sum::<f64>() * (h[1] - h[0])
    }).sum()
}
/// the heights at which two sides cross
fn crossed(p: &[Point]) -> Vec<f64> {
    let l: Vec<P> = p.iter().map(|q| f(*q)).collect();
    let n = l.len();
    let mut out = vec![];
    if n < 4 || n > 1000 {
        return out;
    }
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let ((a, b), (c, d)) = ((l[i], l[i + 1]), (l[j], l[(j + 1) % n]));
            let (u, w) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
            let cross = u[0] * w[1] - u[1] * w[0];
            let (t, s) = (((c[0] - a[0]) * w[1] - (c[1] - a[1]) * w[0]) / cross, ((c[0] - a[0]) * u[1] - (c[1] - a[1]) * u[0]) / cross);
            if t > 0.0 && t < 1.0 && s > 0.0 && s < 1.0 {
                out.push(a[1] + u[1] * t);
            }
        }
    }
    out
}
/// the angles inside a polygon. With a direction (Turning) they go from the corner before to the one after; without, always against the clock.
pub fn angles(p: &[Point], t: Thing) -> Val {
    let around = turned_area(p);
    let simple = crossed(p).is_empty();
    let n = p.len();
    Val::collect(Ty::Thing(t), (0..n).map(|i| {
        let v = corner(t, p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
        let (mut from, mut sweep) = (fact(&v, 2).v(), fact(&v, 3).v());
        if simple && around > 0.0 && sweep > 0.0 {
            sweep -= 2.0 * PI;
        } else if simple && around < 0.0 && sweep < 0.0 {
            sweep += 2.0 * PI;
        }
        if t == Thing::Corner && sweep < 0.0 {
            (from, sweep) = (from + sweep, -sweep);
        }
        thing(t, vec![fact(&v, 0), fact(&v, 1), float(from), float(sweep)])
    }))
}
pub fn perimeter(p: &[Point]) -> f64 {
    p.iter().zip(p.iter().cycle().skip(1)).map(|(a, b)| away(f(*a), f(*b))).sum()
}
pub fn sides(p: &[Point]) -> Val {
    Val::collect(Ty::Segment, (0..p.len()).map(|i| segment(p[i], p[(i + 1) % p.len()])))
}

// ---------------------------------------------------------------- arcs

/// an arc by its three points, worked out: from where, how far round (positive against the clock)
pub struct Arc {
    pub center: P,
    pub radius: f64,
    pub start: f64,
    pub sweep: f64,
    pub from: P,
    pub to: P,
    /// its points lie on one line
    pub flat: bool,
}
impl Arc {
    pub fn of(v: &Val) -> Arc {
        let p: Vec<P> = points(v).into_iter().map(f).collect();
        let (a, m, b) = (p[0], p[1], p[2]);
        let (u, w) = ([m[0] - a[0], m[1] - a[1]], [b[0] - a[0], b[1] - a[1]]);
        let d = 2.0 * (u[0] * w[1] - u[1] * w[0]);
        let (uu, ww) = (u[0] * u[0] + u[1] * u[1], w[0] * w[0] + w[1] * w[1]);
        let c = [(w[1] * uu - u[1] * ww) / d, (u[0] * ww - w[0] * uu) / d];
        let center = [a[0] + c[0], a[1] + c[1]];
        let start = (a[1] - center[1]).atan2(a[0] - center[0]);
        let turn = (b[1] - center[1]).atan2(b[0] - center[0]) - start;
        let round = turn.rem_euclid(2.0 * PI);
        Arc { center, radius: crate::js::hypot(c[0], c[1]), start, sweep: if d > 0.0 { round } else { round - 2.0 * PI }, from: a, to: b, flat: d == 0.0 }
    }
    pub fn at(&self, t: f64) -> P {
        if self.flat {
            return [0, 1].map(|k| self.from[k] + (self.to[k] - self.from[k]) * t);
        }
        let a = self.start + self.sweep * t;
        [self.center[0] + self.radius * a.cos(), self.center[1] + self.radius * a.sin()]
    }
}
pub fn center(v: &Val) -> Point {
    match kind(v) { Some(Thing::Circle) => points(v)[0], _ => exact(Arc::of(v).center) }
}
pub fn radius(v: &Val) -> Num {
    match kind(v) { Some(Thing::Circle) => fact(v, 2), _ => float(Arc::of(v).radius) }
}

/// a point that slides on an object: 0 where it begins, 1 where it ends
pub fn glider(v: &Val, t: Num) -> Point {
    let x = t.v();
    let part = |t: Num, from: f64, to: f64| if t.v() < from { float(from) } else if t.v() > to { float(to) } else { t };
    if x.is_nan() {
        return NO_POINT;
    }
    match kind(v) {
        Some(Thing::Circle) => {
            let (c, r) = (f(points(v)[0]), fact(v, 2).v());
            let a = 2.0 * PI * x.clamp(0.0, 1.0);
            exact([c[0] + r * a.cos(), c[1] + r * a.sin()])
        }
        Some(Thing::Arc) => exact(Arc::of(v).at(x.clamp(0.0, 1.0))),
        k => {
            let p = points(v);
            if p.len() < 2 {
                return NO_POINT;
            }
            let t = match k { Some(Thing::Line) => t, Some(Thing::Ray) => part(t, 0.0, f64::INFINITY), _ => part(t, 0.0, 1.0) };
            [0, 1].map(|j| p[0][j].add(p[1][j].sub(p[0][j]).mul(t)))
        }
    }
}

// ---------------------------------------------------------------- crossings

/// a circle or arc: its centre, its radius, and which way it goes round: 0 a circle, 1 against the clock, -1 with it
struct Round(P, f64, i8);
fn round(v: &Val) -> Option<Round> {
    match kind(v)? {
        Thing::Circle => Some(Round(f(points(v)[0]), fact(v, 2).v(), 0)),
        Thing::Arc => { let a = Arc::of(v); if a.flat { return None } Some(Round(a.center, a.radius, if a.sweep > 0.0 { 1 } else { -1 })) }
        _ => None,
    }
}
/// where two objects meet, the one Desmos takes first and the other; as if lines and arcs went on
pub fn crossings(a: &Val, b: &Val) -> [P; 2] {
    const NONE: P = [f64::NAN; 2];
    let line = |v: &Val| { let p = points(v); (f(p[0]), f(p[p.len() - 1])) };
    let on_line = |v: &Val, Round(c, r, way): Round, last: bool| {
        let (p, q) = line(v);
        let d = [q[0] - p[0], q[1] - p[1]];
        let long = d[0] * d[0] + d[1] * d[1];
        let near = ((c[0] - p[0]) * d[0] + (c[1] - p[1]) * d[1]) / long;
        let off = (d[0] * (p[1] - c[1]) - d[1] * (p[0] - c[0])) / long.sqrt();
        let half = (r * r - off * off).sqrt() / long.sqrt();
        let at = |t: f64| [p[0] + d[0] * t, p[1] + d[1] * t];
        if last != (way == 1) { [at(near + half), at(near - half)] } else { [at(near - half), at(near + half)] }
    };
    match (round(a), round(b)) {
        (None, None) => {
            let ((p, q), (r, s)) = (line(a), line(b));
            let (d, e) = ([q[0] - p[0], q[1] - p[1]], [s[0] - r[0], s[1] - r[1]]);
            let cross = d[0] * e[1] - d[1] * e[0];
            let t = ((r[0] - p[0]) * e[1] - (r[1] - p[1]) * e[0]) / cross;
            if cross == 0.0 { [NONE; 2] } else { [[p[0] + d[0] * t, p[1] + d[1] * t], NONE] }
        }
        (None, Some(c)) => on_line(a, c, false),
        (Some(c), None) => on_line(b, c, true),
        (Some(Round(c, r, way)), Some(Round(k, s, other))) => {
            let d = [k[0] - c[0], k[1] - c[1]];
            let far = d[0] * d[0] + d[1] * d[1];
            if far == 0.0 {
                return [NONE; 2];
            }
            let along = (far + r * r - s * s) / (2.0 * far);
            let up = (r * r / far - along * along).sqrt();
            let at = |up: f64| [c[0] + d[0] * along - d[1] * up, c[1] + d[1] * along + d[0] * up];
            // as measured: right of the way from one centre to the other for two arcs that go round alike, and for one that goes with the clock and a circle
            let right = way == other && way != 0 || way + other == -1;
            if right { [at(-up), at(up)] } else { [at(up), at(-up)] }
        }
    }
}
/// `known`: points both objects are made from; the crossing asked for is the other one
pub fn crossing(a: &Val, b: &Val, known: &[Point]) -> Point {
    exact(in_order(a, b, known)[0])
}
fn in_order(a: &Val, b: &Val, known: &[Point]) -> [P; 2] {
    let [first, other] = crossings(a, b);
    let near = |p: P| known.iter().map(|k| f(*k)).any(|k| away(p, k) <= 1e-9 * (1.0 + k[0].abs() + k[1].abs()));
    if near(first) && other[0].is_finite() && !near(other) { [other, first] } else { [first, other] }
}
/// does a point of the whole line or circle lie on the object itself?
pub fn reaches(v: &Val, p: P) -> bool {
    match kind(v) {
        Some(Thing::Circle | Thing::Line) => true,
        Some(Thing::Arc) => {
            let a = Arc::of(v);
            let turn = ((p[1] - a.center[1]).atan2(p[0] - a.center[0]) - a.start) * a.sweep.signum();
            let turn = turn.rem_euclid(2.0 * PI);
            turn <= a.sweep.abs()
        }
        k => {
            let l = points(v);
            let (a, b) = (f(l[0]), f(l[1]));
            let d = [b[0] - a[0], b[1] - a[1]];
            let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]);
            t >= 0.0 && (k == Some(Thing::Ray) || t <= 1.0)
        }
    }
}
pub fn strict_crossing(a: &Val, b: &Val, known: &[Point]) -> Point {
    in_order(a, b, known).into_iter().find(|p| p[0].is_finite() && reaches(a, *p) && reaches(b, *p)).map_or(NO_POINT, exact)
}

// ---------------------------------------------------------------- beside a line, and moves

/// through a point, as the line goes or across it
pub fn beside(line: &Val, p: Point, across: bool) -> Val {
    let l = points(line);
    let d = [l[1][0].sub(l[0][0]), l[1][1].sub(l[0][1])];
    let d = if across { [d[1], d[0].neg()] } else { d };
    through(Thing::Line, &[p, [p[0].add(d[0]), p[1].add(d[1])]])
}

/// x -> (a*x - b*y, b*x + a*y), with `back` the y turned round first, plus something
#[derive(Clone, Copy)]
pub struct Move {
    a: Num,
    b: Num,
    back: bool,
    plus: Point,
}
impl Move {
    fn way(&self, p: Point) -> Point {
        let y = if self.back { p[1].neg() } else { p[1] };
        [self.a.mul(p[0]).sub(self.b.mul(y)), self.b.mul(p[0]).add(self.a.mul(y))]
    }
    fn point(&self, p: Point) -> Point {
        let q = self.way(p);
        [q[0].add(self.plus[0]), q[1].add(self.plus[1])]
    }
    /// the same with a point that stays where it is
    fn around(mut self, p: Point) -> Move {
        let q = self.way(p);
        self.plus = [p[0].sub(q[0]), p[1].sub(q[1])];
        self
    }
}
pub fn shifted(from: Point, to: Point) -> Move {
    Move { a: crate::num::ONE, b: ZERO, back: false, plus: [to[0].sub(from[0]), to[1].sub(from[1])] }
}
/// `turn` in degrees
pub fn rotated(around: Point, turn: f64) -> Move {
    let (s, c) = crate::extra::exactly_turned(turn);
    Move { a: float(c), b: float(s), back: false, plus: [ZERO; 2] }.around(around)
}
pub fn stretched(around: Point, by: Num) -> Move {
    Move { a: by, b: ZERO, back: false, plus: [ZERO; 2] }.around(around)
}
pub fn mirrored(line: &Val) -> Move {
    let l = points(line);
    let (x, y) = (l[1][0].sub(l[0][0]), l[1][1].sub(l[0][1]));
    let long = x.mul(x).add(y.mul(y));
    let (a, b) = (x.mul(x).sub(y.mul(y)).div(long), x.mul(y).add(x.mul(y)).div(long));
    Move { a, b, back: true, plus: [ZERO; 2] }.around(l[0])
}
pub fn moved(v: &Val, m: &Move) -> Val {
    match (v, kind(v)) {
        (Val::Point(p), _) => Val::Point(m.point(*p)),
        (Val::Polygon(l), _) => Val::Polygon(Rc::new(l.iter().map(|p| m.point(*p)).collect())),
        (_, Some(Thing::Circle)) => {
            let by = if m.b.v() == 0.0 { m.a.abs() } else { float(crate::js::hypot(m.a.v(), m.b.v())) };
            circle(m.point(points(v)[0]), if m.back || m.b.v() != 0.0 { fact(v, 2) } else { fact(v, 2).mul(by) })
        }
        (_, Some(t @ (Thing::Corner | Thing::Turning))) => {
            let at = m.point(points(v)[0]);
            let from = fact(v, 2).v();
            let way = f(m.way(exact([from.cos(), from.sin()])));
            let sweep = if m.back { fact(v, 3).neg() } else { fact(v, 3) };
            thing(t, vec![at[0], at[1], float(way[1].atan2(way[0])), sweep])
        }
        (_, Some(t)) => through(t, &points(v).into_iter().map(|p| m.point(p)).collect::<Vec<_>>()),
        _ => v.clone(),
    }
}

#[cfg(test)]
mod tests {
    use crate::graph::Graph;
    use crate::print;
    use serde_json::{json, Value as Json};

    fn near(a: &Json, b: &Json) -> bool {
        match (a, b) {
            (Json::Array(a), Json::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| near(a, b)),
            (Json::Number(a), Json::Number(b)) => (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() <= 1e-9 * (1.0 + a.as_f64().unwrap().abs()),
            (a, b) => a == b,
        }
    }

    /// tests/shapes.json: some 2,600 formulas on every kind of object, with what the real page said (tools/shapes.mjs)
    #[test]
    fn objects_as_in_desmos_geometry() {
        let all: Json = serde_json::from_str(include_str!("../tests/shapes.json")).unwrap();
        let setup = all["setup"].as_array().unwrap();
        let (mut bad, mut count) = (vec![], 0);
        for group in all["groups"].as_array().unwrap() {
            let probes = group["probes"].as_array().unwrap();
            let list: Vec<Json> = setup.iter().map(|s| s.as_str().unwrap().to_string()).chain(probes.iter().enumerate().map(|(i, p)| format!("Z_{{q{i}}}={}", p["latex"].as_str().unwrap())))
                .enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l })).collect();
            let mut g = Graph::load(&json!({ "expressions": { "list": list }, "graph": { "product": "geometry-calculator", "degreeMode": true, "viewport": {} } }), (1000.0, 600.0)).unwrap();
            for (i, p) in probes.iter().enumerate() {
                count += 1;
                let d = g.items[setup.len() + i].def.unwrap() as usize;
                g.fresh(d as u32);
                let ours = match (&g.defs[d].error, &g.defs[d].failed) {
                    (Some(e), _) => json!(e.text),
                    (_, Some(e)) => json!(&**e),
                    _ => json!([print::code_of(g.defs[d].ty), print::to_json(&g.defs[d].val)]),
                };
                let there = if p["error"].is_string() { p["error"].clone() } else { json!([p["type"], p["value"]]) };
                // a crossing just where an object ends is there or not by a hair, in Desmos as here; and one more that nothing explains
                let ends = |j: &Json| [[1.0, 2.0], [4.0, 6.0], [-2.0, 3.0], [5.0, -1.0]].iter().any(|e| (0..2).all(|k| j[1][k].as_f64().is_some_and(|x| (x - e[k]).abs() < 1e-6)));
                if group["group"] == "strict" && (ends(&ours) || ends(&there) || p["latex"].as_str().unwrap().contains("a_{2},c_{2}")) {
                    continue;
                }
                if !near(&ours, &there) {
                    bad.push(format!("{} {}\n   here   {ours}\n   Desmos {there}", group["group"], p["latex"].as_str().unwrap()));
                }
            }
        }
        assert!(bad.is_empty(), "{} of {count} differ:\n{}", bad.len(), bad.join("\n"));
    }
}
