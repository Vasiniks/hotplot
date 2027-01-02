//! What the tools of Desmos Geometry made, as its list shows it: a small square for each object, with what it looks like in it. They stand in rows by how
//! many objects lie between them and a point that hangs on nothing; a formula that uses one has the same square in it.
//! Measured on the real page: the sizes, the shades, which way what is in a square points, and what counts as an object.
use crate::doc::Doc;
use crate::glyphs::Ink;
use crate::graph::Graph;
use crate::pen::{ink, rgb, faint, Act, Color, Pen, BLACK, WHITE};
use crate::rows;
use crate::scene::objects::FOLDER;
use crate::shapes;
use crate::value::{Thing, Ty, Val};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

type P = [f64; 2];
/// how wide a square is, and how far the next one is behind it
pub const WIDE: f32 = 26.0;
const STEP: f32 = 31.0;
/// the middle of what is inside of its rim, and how wide that is
const MIDDLE: f64 = 11.0;
const INSIDE: f32 = 22.0;

/// A square: its colour, how much of that is behind the sign, and the sign's parts (as in icons.rs) with their opacity
#[derive(Clone, PartialEq, Debug)]
pub struct Sign {
    pub color: Color,
    dark: bool,
    parts: Vec<(Rc<str>, f32)>,
}

thread_local! {
    /// the squares that stand in formulas, by the number of their token
    static KNOWN: RefCell<HashMap<u32, Rc<Sign>>> = RefCell::new(HashMap::new());
    /// drawings by their number (`Ink::Drawing`), and the number of each; how often they began anew
    static DRAWINGS: RefCell<(Vec<Rc<str>>, HashMap<Rc<str>, u16>, u16)> = RefCell::new((vec![], HashMap::new(), 0));
}

/// something to draw that is no sign of its own, in a square of 90 as in icons.rs
pub fn drawing(text: &Rc<str>, size: f32) -> Ink {
    DRAWINGS.with_borrow_mut(|(all, by, round)| {
        if let Some(&which) = by.get(text) {
            return Ink::Drawing { which, round: *round, size };
        }
        // (an object that is dragged has another one in every picture)
        if all.len() >= 20000 {
            all.clear();
            by.clear();
            *round = round.wrapping_add(1);
        }
        all.push(text.clone());
        by.insert(text.clone(), all.len() as u16 - 1);
        Ink::Drawing { which: all.len() as u16 - 1, round: *round, size }
    })
}
pub fn drawn(which: u16, round: u16) -> Option<Rc<str>> {
    DRAWINGS.with_borrow(|(all, _, now)| all.get(which as usize).filter(|_| *now == round).cloned())
}

// ---------------------------------------------------------------- which

/// the page's folder with all that is in it, by their places in the list
pub fn folder(doc: &Doc) -> Option<Range<usize>> {
    if doc.head["graph"]["product"] != "geometry-calculator" {
        return None;
    }
    let from = doc.find(FOLDER).filter(|&i| doc.kind(i) == "folder")?;
    Some(from..doc.end_of(from))
}
/// the number an item has in the list: what the tools made isn't counted
pub fn number(doc: &Doc, i: usize) -> usize {
    folder(doc).filter(|f| i >= f.end).map_or(i + 1, |f| i + 1 - f.len())
}
/// `\token{12}`: 12
fn token_of(name: &str) -> Option<u32> {
    name.trim().strip_prefix("\\token{")?.strip_suffix('}')?.parse().ok()
}
/// the tokens in a formula
pub fn tokens_in(latex: &str) -> impl Iterator<Item = u32> + '_ {
    latex.split("\\token{").skip(1).filter_map(|t| t.split('}').next()?.trim().parse().ok())
}

/// an object, with the name it has in the list if the tools didn't make it
struct Shown {
    item: usize,
    name: Option<String>,
    /// how many others lie below it
    level: usize,
}

/// what the head of the list counts and the rows of squares show
fn all(g: &mut Graph, doc: &Doc, used: &mut Vec<(u32, bool)>) -> Vec<Shown> {
    let Some(own) = folder(doc) else { return vec![] };
    let mut out = vec![];
    let mut levels: HashMap<u32, usize> = HashMap::new();
    for i in own.clone().chain(0..own.start).chain(own.end..doc.list.len()) {
        let Some(d) = g.items.get(i).and_then(|t| t.def) else { continue };
        let (name, k) = (g.names.list[d as usize].clone(), d as usize);
        if name.ends_with(' ') || g.defs[k].item != i {
            continue;
        }
        let token = token_of(&name).is_some();
        if !token {
            // of the others only what has a place on the paper, and what is wrong
            if g.items[i].curve.is_some() || g.defs[k].params.is_some() { continue }
            g.ready(d);
            used.push((d, false));
            let counts = g.defs[k].error.is_some() || shapes::is_object(g.defs[k].ty);
            if !counts { continue }
        }
        levels.insert(d, 0);
        out.push((d, Shown { item: i, name: (!token).then_some(name), level: 0 }));
    }
    // (a name may be used before it is written: as often as something still rises)
    let reads: Vec<(u32, Vec<u32>)> = out.iter().map(|(d, _)| {
        let known = &g.defs[*d as usize];
        let mut found = std::collections::HashSet::new();
        if let Some(a) = &known.ast { crate::graph::names_in(a, &mut known.params.clone().unwrap_or_default(), &mut found) }
        (*d, found.into_iter().filter(|n| n != d && levels.contains_key(n)).collect())
    }).collect();
    for _ in 0..out.len() {
        let mut rose = false;
        for (d, l) in &reads {
            let level = l.iter().map(|n| levels[n] + 1).max().unwrap_or(0).min(out.len());
            rose |= levels.insert(*d, level) != Some(level);
        }
        if !rose { break }
    }
    // what others are made of stands in the row before the first of them, and what is wrong at the beginning
    let mut first: HashMap<u32, usize> = HashMap::new();
    for (d, l) in &reads {
        if g.defs[*d as usize].error.is_some() { continue }
        for n in l { first.entry(*n).and_modify(|f| *f = levels[d].min(*f)).or_insert(levels[d]); }
    }
    out.into_iter().map(|(d, s)| Shown { level: if g.defs[d as usize].error.is_some() { 0 } else { first.get(&d).map_or(levels[&d], |f| f.saturating_sub(1).max(levels[&d])) }, ..s }).collect()
}
/// how many the button shows; None: there is no button
pub fn count(g: &mut Graph, doc: &Doc) -> Option<usize> {
    if doc.head["graph"]["product"] != "geometry-calculator" { return None }
    Some(all(g, doc, &mut vec![]).len())
}

// ---------------------------------------------------------------- what they look like

fn away(a: P, by: P, far: f64) -> P {
    [a[0] + by[0] * far, a[1] + by[1] * far]
}
/// the way from one to another on the screen, one long
fn way(a: P, b: P) -> P {
    let (x, y) = (b[0] - a[0], a[1] - b[1]);
    let l = x.hypot(y);
    if l > 0.0 && l.is_finite() { [x / l, y / l] } else { [1.0, 0.0] }
}
/// places in the square of 90, up to where the rim begins
fn at(p: P) -> String {
    format!("{:.1} {:.1}", p[0] * 90.0 / INSIDE as f64, p[1] * 90.0 / INSIDE as f64)
}
fn line(a: P, b: P, wide: f64) -> String {
    // what goes on beyond the square ends at its rim
    let (mut from, mut to) = (0.0f64, 1.0f64);
    for k in 0..2 {
        let d = b[k] - a[k];
        if d.abs() < 1e-9 { continue }
        let (s, e) = ((0.0 - a[k]) / d, (INSIDE as f64 - a[k]) / d);
        (from, to) = (from.max(s.min(e)), to.min(s.max(e)));
    }
    let on = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    format!("s{:.1} M{} L{}", wide * 90.0 / INSIDE as f64, at(on(from)), at(on(to.max(from))))
}
fn arc(middle: P, r: f64, from: f64, sweep: f64) -> String {
    let n = (sweep.abs() / 1.6).ceil().max(1.0) as usize;
    let step = sweep / n as f64;
    let k = 4.0 / 3.0 * (step / 4.0).tan() * r;
    let on = |a: f64| [middle[0] + r * a.cos(), middle[1] - r * a.sin()];
    let mut out = format!("M{}", at(on(from)));
    for j in 0..n {
        let (a, b) = (from + step * j as f64, from + step * (j + 1) as f64);
        let (p, q) = (on(a), on(b));
        out += &format!(" C{} {} {}", at([p[0] - k * a.sin(), p[1] - k * a.cos()]), at([q[0] + k * b.sin(), q[1] + k * b.cos()]), at(q));
    }
    out
}
const M: P = [MIDDLE, MIDDLE];

/// the parts of the sign for this value; `how`: the function that made it
fn sign(how: &str, ty: Ty, v: &Val, of: Option<&Val>) -> Vec<(String, f32)> {
    let p: Vec<P> = shapes::points(v).iter().map(|p| p.map(|n| n.v())).collect();
    let arrow = |d: P| {
        let (tip, foot, side) = (away(M, d, 8.5), away(M, d, 2.1), [-d[1], d[0]]);
        vec![(line(away(M, d, -7.5), away(M, d, 3.8), 2.0) + &format!("|f M{} L{} L{} Z", at(tip), at(away(foot, side, 2.85)), at(away(foot, side, -2.85))), 1.0)]
    };
    let ends = |v: &Val| { let p = shapes::points(v); (p.len() == 2).then(|| way(p[0].map(|n| n.v()), p[1].map(|n| n.v()))) };
    match (how, ty) {
        ("translate", _) => return arrow(of.and_then(ends).unwrap_or([1.0, 0.0])),
        ("rotate", _) => return vec![("s4 M75 44 C75 27 61 14 45 14 C28 14 14 28 14 45 C14 62 27 75 45 75|f M58 76 L44 68 L44 83 Z".into(), 1.0)],
        ("dilate", _) => return vec![("s6 M45 34 L45 27 M45 56 L45 63 M34 45 L27 45 M56 45 L63 45|f M45 13 L51 24 L39 24 Z M45 77 L51 66 L39 66 Z M13 45 L24 39 L24 51 Z M77 45 L66 39 L66 51 Z".into(), 1.0)],
        ("reflect", _) => return vec![("s4 M45 13 L45 77".into(), 0.25), ("s6 M24 44 C36 36 54 36 66 44|f M15 48 L23 38 L29 48 Z M75 48 L67 38 L61 48 Z".into(), 1.0)],
        ("intersection", Ty::Point) => return vec![("b8.2 M16 16 L74 74 M74 16 L16 74".into(), 0.6), (dot(), 1.0)],
        ("midpoint" | "glider", Ty::Point) => {
            let half = if how == "glider" { 8.0 } else { 10.0 };
            let bar = format!("f R{} {:.1} {:.1} 0", at([MIDDLE - half, 10.0]), half * 180.0 / INSIDE as f64, 180.0 / INSIDE as f64);
            return vec![(bar, if how == "glider" { 0.7 } else { 0.6 }), (dot(), 1.0)];
        }
        _ => {}
    }
    match ty {
        Ty::Point => vec![(dot(), 1.0)],
        Ty::Polygon if !p.is_empty() => {
            // the whole of it, as large as there is room
            let low = [0, 1].map(|k| p.iter().map(|p| p[k]).fold(f64::MAX, f64::min));
            let high = [0, 1].map(|k| p.iter().map(|p| p[k]).fold(f64::MIN, f64::max));
            let by = 17.6 / (high[0] - low[0]).max(high[1] - low[1]).max(1e-300);
            let on: Vec<String> = p.iter().map(|p| at([MIDDLE + (p[0] - (low[0] + high[0]) / 2.0) * by, MIDDLE - (p[1] - (low[1] + high[1]) / 2.0) * by])).collect();
            let path = format!("M{} Z", on.join(" L"));
            vec![(format!("f {path}"), 0.2), (format!("b6.1 {path}"), 1.0)]
        }
        Ty::Segment => { let d = way(p[0], p[1]); vec![(line(away(M, d, -7.0), away(M, d, 7.0), 2.0), 1.0)] }
        Ty::Thing(Thing::Ray) => { let d = way(p[0], p[1]); vec![(line(away(M, d, -7.0), away(M, d, 14.0), 2.0), 1.0)] }
        Ty::Thing(Thing::Vector) => arrow(way(p[0], p[1])),
        Ty::Thing(Thing::Line) => {
            let d = way(p[0], p[1]);
            let through = |m: P, d: P| line(away(m, d, -14.0), away(m, d, 14.0), 2.0);
            let below = match how {
                "parallel" => Some(through([MIDDLE + 0.55, MIDDLE + 3.95], d)),
                "perpendicular" => Some(through(M, [d[1], -d[0]])),
                _ => None,
            };
            below.map(|l| (l, 0.5)).into_iter().chain([(through(M, d), 1.0)]).collect()
        }
        Ty::Thing(Thing::Circle) => vec![("s8.2 O45 45 28.6".into(), 1.0)],
        Ty::Thing(Thing::Arc) => {
            let a = shapes::Arc::of(v);
            // (one that hardly bends is drawn as a line)
            if a.flat || a.sweep.abs() < 0.41 {
                let d = way(a.from, a.to);
                return vec![(line(away(M, d, -8.5), away(M, d, 8.5), 2.0), 1.0)];
            }
            // as long as there is room, but never rounder than this
            let (sweep, pi) = (a.sweep.abs(), std::f64::consts::PI);
            let r = (17.0 / sweep).max(8.5);
            let half = a.start + a.sweep / 2.0;
            let middle = if sweep > 170f64.to_radians() {
                away(M, [half.cos(), -half.sin()], -r * (pi - sweep).max(0.0).sin())
            } else {
                // its ends and its middle stand in the middle of the square
                let p = [a.start, half, a.start + a.sweep].map(|a| [r * a.cos(), -r * a.sin()]);
                [0, 1].map(|k| MIDDLE - (p.iter().map(|p| p[k]).fold(f64::MAX, f64::min) + p.iter().map(|p| p[k]).fold(f64::MIN, f64::max)) / 2.0)
            };
            vec![(format!("s8.2 {}", arc(middle, r, a.start, a.sweep)), 1.0)]
        }
        Ty::Thing(t @ (Thing::Corner | Thing::Turning)) => {
            let Val::Thing(d) = v else { return vec![] };
            let (from, sweep) = (d.fact(2).v(), d.fact(3).v());
            // its sides are as long as there is room for both
            let (p, q) = ([from.cos(), from.sin()], [(from + sweep).cos(), (from + sweep).sin()]);
            let span = |k: usize| p[k].max(q[k]).max(0.0) - p[k].min(q[k]).min(0.0);
            let long = 16.1 / span(0).max(span(1)).max(1e-9);
            let end = |a: f64| [long * a.cos(), -long * a.sin()];
            let (a, b) = (end(from), end(from + sweep));
            // both sides in the middle of the square
            let o = [0, 1].map(|k| MIDDLE - (a[k].min(b[k]).min(0.0) + a[k].max(b[k]).max(0.0)) / 2.0);
            let sides = format!("s6.1 M{} L{} L{}", at(away(o, a, 1.0)), at(o), at(away(o, b, 1.0)));
            if t == Thing::Corner {
                let round = arc(o, 0.6 * long, from, sweep);
                return vec![(format!("f {round} L{} Z", at(o)), 0.2), (format!("{sides}|s6.1 {round}"), 1.0)];
            }
            // an arrow at its end
            let r = 0.8 * long;
            let e = from + sweep - sweep.signum() * (1.0 / r).min(sweep.abs());
            let tip = [o[0] + r * e.cos(), o[1] - r * e.sin()];
            let back = e - sweep.signum() * (std::f64::consts::FRAC_PI_2 + 0.16);
            let wing = |by: f64| away(tip, [(back + by).cos(), -(back + by).sin()], 3.5);
            vec![(format!("{sides}|s4.1 {}|s4.1 M{} L{} L{}", arc(o, r, from, e - from), at(wing(0.52)), at(tip), at(wing(-0.52))), 1.0)]
        }
        _ => vec![],
    }
}
fn dot() -> String {
    format!("f O{} {:.1}", at([10.75, 11.0]), 3.4 * 90.0 / INSIDE as f64)
}
/// for what isn't there any more, or never was
fn lost() -> Sign {
    let part = |p: &str| (Rc::from(p), 1.0);
    Sign { color: rgb(195, 88, 46), dark: false, parts: vec![part("r4.4 M45 18 L75 71 L15 71 Z|x R41 38 8.3 18 1.5 R41 60.5 8.3 7.5 1.5")] }
}

/// the square of a token, and what it says to those who can't see it
fn sign_of(g: &mut Graph, token: u32, used: &mut Vec<(u32, bool)>) -> (Sign, String) {
    let Some(d) = g.names.find(&format!("\\token{{{token}}}")) else { return (lost(), String::new()) };
    let (k, i) = (d as usize, g.defs[d as usize].item);
    if i >= g.items.len() || g.items[i].def != Some(d) {
        return (lost(), String::new());
    }
    let latex = g.items[i].json["latex"].as_str().unwrap_or("").to_string();
    let how = latex.split_once('=').and_then(|(_, r)| r.strip_prefix("\\operatorname{")?.split_once('}')).map_or("", |(f, _)| f).to_string();
    let color = rows::color(g, i, used);
    used.push((d, true));
    if g.defs[k].params.is_some() {
        // a move: that along two points shows which way it goes
        let ends: Vec<u32> = tokens_in(&latex).skip(1).collect();
        let to = if let ("translate", &[a, b]) = (how.as_str(), &ends[..]) {
            let mut place = |t: u32| { let n = g.names.find(&format!("\\token{{{t}}}"))?; used.push((n, true)); g.ready(n); g.fresh(n); if let Val::Point(p) = g.defs[n as usize].val { Some(p) } else { None } };
            place(a).zip(place(b)).map(|(a, b)| shapes::segment(a, b))
        } else if let ("translate", &[a]) = (how.as_str(), &ends[..]) {
            g.names.find(&format!("\\token{{{a}}}")).map(|n| { used.push((n, true)); g.ready(n); g.fresh(n); g.defs[n as usize].val.clone() })
        } else { None };
        let dark = how == "translate";
        let parts = sign(&how, Ty::Empty, &Val::Num(crate::num::NAN), to.as_ref());
        let name = match &how[..] { "translate" => "Translation", "rotate" => "Rotation", "dilate" => "Dilation", "reflect" => "Reflection", _ => "Transformation" };
        return (Sign { color: if dark { BLACK } else { color }, dark: !dark, parts: parts.into_iter().map(|(t, a)| (t.into(), a)).collect() }, format!("{name} {}", g.items[i].id));
    }
    g.ready(d);
    if g.defs[k].error.is_some() {
        return (lost(), String::new());
    }
    g.fresh(d);
    let (ty, v) = (g.defs[k].ty, g.defs[k].val.clone());
    let whole = shapes::points(&v).iter().flatten().all(|n| n.v().is_finite());
    let parts = if whole { sign(&how, ty, &v, None) } else { vec![] };
    let name = match (&how[..], ty) {
        ("midpoint", Ty::Point) => "Midpoint",
        ("glider", Ty::Point) => "Glider",
        ("intersection", Ty::Point) => "Intersection",
        ("parallel", _) => "Parallel line",
        ("perpendicular", _) => "Perpendicular line",
        (_, Ty::Point) => "Point",
        (_, Ty::Segment) => "Segment",
        (_, Ty::Polygon) => match shapes::points(&v).len() { 3 => "Triangle", 4 => "Quadrilateral", 5 => "Pentagon", _ => "Polygon" },
        (_, Ty::Thing(Thing::Line)) => "Line",
        (_, Ty::Thing(Thing::Ray)) => "Ray",
        (_, Ty::Thing(Thing::Vector)) => "Vector",
        (_, Ty::Thing(Thing::Circle)) => "Circle",
        (_, Ty::Thing(Thing::Arc)) => "Arc",
        (_, Ty::Thing(Thing::Corner)) => "Angle",
        (_, Ty::Thing(Thing::Turning)) => "Directed Angle",
        _ => "Object",
    };
    (Sign { color, dark: false, parts: parts.into_iter().map(|(t, a)| (t.into(), a)).collect() }, format!("{name} {}", g.items[i].id))
}

/// before a row is set: how the tokens in its formulas look now
pub fn learn(g: &mut Graph, latex: &str, used: &mut Vec<(u32, bool)>) {
    for t in tokens_in(latex) {
        let s = Rc::new(sign_of(g, t, used).0);
        KNOWN.with_borrow_mut(|k| k.insert(t, s));
    }
}
pub fn known(token: u32) -> Rc<Sign> {
    KNOWN.with_borrow(|k| k.get(&token).cloned()).unwrap_or_else(|| Rc::new(lost()))
}

impl Sign {
    /// its marks, with the upper left corner of the square there
    pub fn marks(&self, x: f32, y: f32, faded: f32, out: &mut dyn FnMut(f32, f32, Ink, Color)) {
        let r = [4.0; 4];
        out(x, y, Ink::Round { w: WIDE, h: WIDE, r, line: 0.0 }, faint(WHITE, faded));
        out(x, y, Ink::Round { w: WIDE, h: WIDE, r, line: 0.0 }, faint(self.color, 0.25 * faded));
        let color = if self.dark { BLACK } else { self.color };
        for (p, a) in &self.parts {
            out(x + 2.0, y + 2.0, drawing(p, INSIDE), faint(color, a * faded));
        }
        out(x, y, Ink::Round { w: WIDE, h: WIDE, r, line: 2.0 }, faint(self.color, faded));
    }
}

// ---------------------------------------------------------------- the rows of squares

/// Written where the folder would stand: how high it is
pub fn pane(pen: &mut Pen, g: &mut Graph, doc: &Doc, w: f32, used: &mut Vec<(u32, bool)>) -> f32 {
    let all = all(g, doc, used);
    let back = pen.marks.len();
    let many = (((w - 17.0) / STEP) as usize).max(1);
    let mut y = 0.0;
    for level in 0..=all.iter().map(|s| s.level).max().unwrap_or(0) {
        let here: Vec<&Shown> = all.iter().filter(|s| s.level == level).collect();
        if here.is_empty() { continue }
        if y > 0.0 { pen.rect([8.0, y, w - 17.0, 1.0], ink(0.2)) }
        for (k, s) in here.iter().enumerate() {
            let (x, y) = (11.0 + STEP * (k % many) as f32, y + 9.0 + 28.0 * (k / many) as f32);
            let d = g.items[s.item].def.unwrap();
            let name = if let Some(name) = &s.name {
                pen.round([x, y, WIDE, WIDE], 4.0, WHITE);
                pen.rim([x, y, WIDE, WIDE], [4.0; 4], 1.0, crate::pen::grey(148));
                let (wide, _) = pen.measure(name, 18.4);
                pen.maths(name, 18.4, BLACK, x + (WIDE - wide) / 2.0, y);
                format!("Object {}", g.items[s.item].id)
            } else {
                let token = token_of(&g.names.list[d as usize]).unwrap_or(0);
                let (sign, name) = sign_of(g, token, used);
                sign.marks(x, y, 1.0, &mut |x, y, i, c| pen.mark(x, y, i, c));
                name
            };
            pen.hit([x, y, WIDE, WIDE], Act::Nothing, name);
        }
        y += 17.0 + 28.0 * here.len().div_ceil(many) as f32;
    }
    let y = (y - 1.0).max(1.0);
    // (what is behind comes first)
    let front = pen.marks.split_off(back);
    pen.rect([0.0, 0.0, w, y + 1.0], crate::pen::grey(238));
    pen.marks.extend(front);
    y
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::Desk;
    use serde_json::{json, Value as Json};

    fn page(made: &[&str], own: &[&str]) -> (Graph, Desk) {
        let item = |i: usize, l: &&str, folder: Json| json!({ "type": "expression", "id": i.to_string(), "color": "#2d70b3", "latex": l, "folderId": folder });
        let mut list = vec![json!({ "type": "folder", "id": FOLDER, "title": "geometry" })];
        list.extend(made.iter().enumerate().map(|(i, l)| item(i + 1, l, json!(FOLDER))));
        list.extend(own.iter().enumerate().map(|(i, l)| item(i + 100, l, Json::Null)));
        let state = json!({ "graph": { "product": "geometry-calculator", "viewport": { "xmin": -10, "xmax": 10, "ymin": -6, "ymax": 6 } }, "expressions": { "list": list } });
        let mut g = Graph::load(&state, (1000.0, 600.0)).unwrap();
        let mut d = Desk::new(&state, &mut g, true);
        d.resize(&mut g, (1400, 800), 1.0);
        d.update(&mut g);
        (g, d)
    }

    /// recorded on the real page: which row each object stands in
    #[test]
    fn rows_as_on_the_page() {
        let made = ["\\token{1}=\\left(0,0\\right)", "\\token{2}=\\left(3,1\\right)", "\\token{3}=\\operatorname{segment}\\left(\\token{1},\\token{2}\\right)", "\\token{4}=\\operatorname{midpoint}\\left(\\token{3}\\right)",
            "\\token{5}=\\operatorname{circle}\\left(\\token{4},2\\right)", "\\token{6}=\\left(0,3\\right)", "\\token{7}=\\left(1,-4\\right)", "\\token{8}=\\operatorname{line}\\left(\\token{6},\\token{7}\\right)",
            "\\token{9}=\\operatorname{intersection}\\left(\\token{5},\\token{8}\\right)", "\\token{10}=\\left(5,5\\right)"];
        let own = ["b=1", "P=\\left(1,1\\right)", "d=\\operatorname{distance}\\left(P,\\token{1}\\right)", "s=\\operatorname{segment}\\left(P,\\token{1}\\right)", "T=\\operatorname{triangle}", "f\\left(x\\right)=x"];
        let (mut g, d) = page(&made, &own);
        let levels: Vec<usize> = all(&mut g, &d.doc, &mut vec![]).iter().map(|s| s.level).collect();
        assert_eq!(levels, [0, 0, 1, 2, 3, 0, 0, 3, 4, 0, 0, 1, 0]);
        assert_eq!(d.panel.ui.counted, Some(13));
        // the list begins with what the tools didn't make
        assert_eq!((d.panel.rows[0], number(&d.doc, d.panel.rows[0])), (11, 1));
        assert_eq!(sign_of(&mut g, 9, &mut vec![]).1, "Intersection 9");
        assert_eq!(sign_of(&mut g, 77, &mut vec![]).0, lost());
    }
    #[test]
    fn the_button_shows_them() {
        let (mut g, mut d) = page(&["\\token{1}=\\left(0,0\\right)"], &["a=1"]);
        assert_eq!(d.panel.rows, [2, 3]);
        for rows in [&[0, 2, 3][..], &[2, 3]] {
            d.act(&mut g, Act::Objects);
            d.update(&mut g);
            assert_eq!(d.panel.rows, rows);
        }
    }
    /// typing beside one doesn't lose it
    #[test]
    fn formulas_keep_their_tokens() {
        for l in ["\\token{35}+1", "a=\\operatorname{distance}\\left(\\token{3},\\token{4}\\right)", "\\token{7}.x", "\\frac{\\token{1}}{2}"] {
            assert_eq!(crate::field::Field::new(l).latex(), l);
        }
        assert_eq!(tokens_in("\\token{3}+\\token{14}").collect::<Vec<_>>(), [3, 14]);
    }
}
